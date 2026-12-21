//! Coarse top-down terrain tiles. Header-only selection ranks four candidates
//! per texel and uses the first one with sampled terrain. At low zoom, bound payload sampling independently
//! from world dimensions; only the region filenames are traversed at high LOD.
use crate::{
    inventory::{read_locations, region_coords},
    preview::{top, LayerKind, NamedLayer, Sample},
    world::{self, Chunk},
};
mod atlas;
pub use atlas::{Atlas, Cell, Grid, Names};
use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::Path;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const SIDE: i32 = 16;
const CELLS: usize = SIDE as usize * SIDE as usize;
const MAX_LEVEL: u32 = 18;
const HEADER_PROBES_PER_CELL: usize = 3;
const CHUNK_PROBES_PER_CELL: usize = 4;
const HELP: &str = "Usage: animatic-studio-engine map-tile <world-or-region-dir> <tile-x> <tile-z> <level:0..18> [--detail=4|2, level 0 only] [--biomes] [--blocks]";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Tile {
    tx: i32,
    tz: i32,
    level: u32,
    min_x: i32,
    max_x: i32,
    min_z: i32,
    max_z: i32,
    step: i32,
}
impl Tile {
    fn new(tx: i32, tz: i32, level: u32) -> Result<Self> {
        if level > MAX_LEVEL {
            return Err("terrain tile level outside 0..=18".into());
        }
        let step = 1 << level;
        let size = i64::from(step) * i64::from(SIDE);
        let min_x = i64::from(tx) * size;
        let min_z = i64::from(tz) * size;
        let max_x = min_x + size - 1;
        let max_z = min_z + size - 1;
        Ok(Self {
            tx,
            tz,
            level,
            step,
            min_x: min_x
                .try_into()
                .map_err(|_| "terrain tile x outside signed chunk range")?,
            max_x: max_x
                .try_into()
                .map_err(|_| "terrain tile x outside signed chunk range")?,
            min_z: min_z
                .try_into()
                .map_err(|_| "terrain tile z outside signed chunk range")?,
            max_z: max_z
                .try_into()
                .map_err(|_| "terrain tile z outside signed chunk range")?,
        })
    }

    fn contains(self, cx: i32, cz: i32) -> bool {
        (self.min_x..=self.max_x).contains(&cx) && (self.min_z..=self.max_z).contains(&cz)
    }

    fn cell_at(self, cx: i32, cz: i32) -> Option<usize> {
        self.contains(cx, cz).then(|| {
            let x = (cx - self.min_x) / self.step;
            let z = (cz - self.min_z) / self.step;
            (z * SIDE + x) as usize
        })
    }

    fn center2(self, index: usize) -> [i64; 2] {
        let x = i64::from(self.min_x) + (index as i64 % i64::from(SIDE)) * i64::from(self.step);
        let z = i64::from(self.min_z) + (index as i64 / i64::from(SIDE)) * i64::from(self.step);
        [
            2 * x + i64::from(self.step) - 1,
            2 * z + i64::from(self.step) - 1,
        ]
    }
}

// Order by center distance, and then globally signed X and Z for stable ties.
type Choice = (i64, i32, i32);
fn rank(tile: Tile, i: usize, cx: i32, cz: i32) -> Choice {
    let [x, z] = tile.center2(i);
    (
        (i64::from(cx) * 2 - x).abs() + (i64::from(cz) * 2 - z).abs(),
        cx,
        cz,
    )
}

fn region_rank(tile: Tile, i: usize, rx: i32, rz: i32) -> Choice {
    let [x, z] = tile.center2(i);
    fn axis(center: i64, region: i32) -> i64 {
        let a = i64::from(region) * 64;
        let b = a + 62;
        (a - center).max(center - b).max(0)
    }
    (axis(x, rx) + axis(z, rz), rx, rz)
}

#[derive(Default)]
struct Diagnostics {
    invalid_regions: usize,
    invalid_slots: u64,
    unreadable_chunks: usize,
    chunk_attempts: usize,
    empty_chunks: usize,
    missing_chunks: usize,
    fallback_cells: usize,
    sampling_limited_cells: usize,
}

#[derive(Clone, Copy, Debug, Default)]
struct Candidates {
    ranked: [Option<Choice>; CHUNK_PROBES_PER_CELL],
    limited: bool,
}
impl Candidates {
    fn insert(&mut self, choice: Choice) {
        if self.ranked.contains(&Some(choice)) {
            return;
        }
        let count = self.ranked.len();
        self.limited |= self.ranked[count - 1].is_some();
        if let Some(i) = self
            .ranked
            .iter()
            .position(|old| old.is_none_or(|v| choice < v))
        {
            self.ranked.copy_within(i..count - 1, i + 1);
            self.ranked[i] = Some(choice);
        }
    }
}

type Picks = [Candidates; CELLS];

fn sample_header(
    tile: Tile,
    region: &Path,
    rx: i32,
    rz: i32,
    best: &mut Picks,
    diagnostics: &mut Diagnostics,
) {
    let path = region.join(format!("r.{rx}.{rz}.mca"));
    let table = match read_locations(&path) {
        Ok(Some(occupied)) => occupied,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return,
        Ok(None) | Err(_) => {
            diagnostics.invalid_regions += 1;
            return;
        }
    };
    diagnostics.invalid_slots += table.invalid_slots;
    for slot in table.slots {
        let cx = rx * 32 + slot % 32;
        let cz = rz * 32 + slot / 32;
        if let Some(i) = tile.cell_at(cx, cz) {
            best[i].insert(rank(tile, i, cx, cz));
        }
    }
}

fn choose(
    tile: Tile,
    region: &Path,
    diagnostics: &mut Diagnostics,
    check: &dyn Fn() -> Result<()>,
) -> Result<Picks> {
    let mut picks = [Candidates::default(); CELLS];
    check()?;
    if tile.step <= 32 {
        // A 16x16 tile at this scale intersects at most 256 MCA rectangles.
        for rz in tile.min_z.div_euclid(32)..=tile.max_z.div_euclid(32) {
            for rx in tile.min_x.div_euclid(32)..=tile.max_x.div_euclid(32) {
                check()?;
                sample_header(tile, region, rx, rz, &mut picks, diagnostics);
            }
        }
    } else {
        // The huge mostly-empty coordinate plane is never traversed. Stream
        // actual filenames and retain only the nearest few candidates per texel.
        let mut roots = [[None; HEADER_PROBES_PER_CELL]; CELLS];
        let mut skipped = [false; CELLS];
        for entry in fs::read_dir(region)? {
            check()?;
            let entry = entry?;
            let Some((rx, rz)) = region_coords(&entry.path()) else {
                continue;
            };
            let Some(i) = tile.cell_at(rx * 32, rz * 32) else {
                continue;
            };
            if !entry.file_type()?.is_file() {
                continue;
            }
            let probe = region_rank(tile, i, rx, rz);
            if roots[i][HEADER_PROBES_PER_CELL - 1].is_some() {
                skipped[i] = true;
            }
            if let Some(j) = roots[i]
                .iter()
                .position(|old| old.is_none_or(|c| probe < c))
            {
                roots[i].copy_within(j..HEADER_PROBES_PER_CELL - 1, j + 1);
                roots[i][j] = Some(probe);
            }
        }
        for i in 0..CELLS {
            for (_, rx, rz) in roots[i].into_iter().flatten() {
                check()?;
                sample_header(tile, region, rx, rz, &mut picks, diagnostics);
            }
            picks[i].limited |= skipped[i];
        }
    }
    Ok(picks)
}

fn sample_surface(chunk: &Chunk) -> Option<(Sample, [u8; 2])> {
    representative(|x, z| top(chunk, x, z))
}
fn representative(sample: impl Fn(u8, u8) -> Option<Sample>) -> Option<(Sample, [u8; 2])> {
    // Center wins ties; the other samples reduce single-tree/column noise.
    const POINTS: [[u8; 2]; 5] = [[8, 8], [3, 3], [12, 3], [3, 12], [12, 12]];
    let samples = POINTS.map(|[x, z]| sample(x, z));
    let mut best = None;
    let mut votes = 0;
    for (sample, point) in samples.into_iter().zip(POINTS) {
        let Some(sample) = sample else {
            continue;
        };
        let count = samples
            .iter()
            .flatten()
            .filter(|s| s.kind == sample.kind)
            .count();
        if count > votes {
            best = Some((sample, point));
            votes = count;
        }
    }
    best
}

struct Raster {
    water: Vec<u8>,
    detail: Option<u8>,
    width: usize,
    cells: Vec<Option<Sample>>,
    biomes: Option<NamedLayer>,
    blocks: Option<NamedLayer>,
}

impl Raster {
    fn new(detail: Option<u8>, biomes: bool, blocks: bool) -> Self {
        let width = SIDE as usize * detail.map_or(1, |blocks| 16 / usize::from(blocks));
        Self {
            detail,
            width,
            cells: vec![None; width * width],
            water: Vec::new(),
            biomes: biomes.then(|| NamedLayer::new(width * width)),
            blocks: blocks.then(|| NamedLayer::new(width * width)),
        }
    }

    fn set_chunk(&mut self, i: usize, chunk: &Chunk) -> bool {
        let Some(step) = self.detail else {
            let Some((sample, [x, z])) = sample_surface(chunk) else {
                return false;
            };
            self.set(i, chunk, x, z, Some(sample));
            return true;
        };
        let stride = 16 / usize::from(step);
        let x0 = (i % SIDE as usize) * stride;
        let z0 = (i / SIDE as usize) * stride;
        let sample_at = |i| step / 2 + i as u8 * step;
        let mut some_surface = false;
        for z in 0..stride {
            let row = (z0 + z) * self.width + x0;
            for x in 0..stride {
                let (sx, sz) = (sample_at(x), sample_at(z));
                let surface = top(chunk, sx, sz);
                some_surface |= surface.is_some();
                self.set(row + x, chunk, sx, sz, surface);
            }
        }
        some_surface
    }

    fn set(&mut self, i: usize, chunk: &Chunk, x: u8, z: u8, surface: Option<Sample>) {
        self.cells[i] = surface;
        if let Some(layer) = self.biomes.as_mut() {
            layer.set(i, surface.and_then(|s| chunk.biome_at(x, s.y, z)));
        }
        if let Some(layer) = self.blocks.as_mut() {
            layer.set(i, surface.map(|s| chunk.block_name(x, s.y, z)));
        }
    }
}

fn render(
    tile: Tile,
    region: &Path,
    detail: Option<u8>,
    biomes: bool,
    blocks: bool,
) -> Result<(Raster, Diagnostics)> {
    let load = if biomes {
        world::read_chunk_with_biomes
    } else {
        world::read_chunk
    };
    render_with(
        tile,
        region,
        detail,
        biomes,
        blocks,
        &|| Ok(()),
        |r, i, cx, cz| Ok(load(region, cx, cz)?.map(|chunk| r.set_chunk(i, &chunk))),
    )
}

fn render_with(
    tile: Tile,
    region: &Path,
    detail: Option<u8>,
    biomes: bool,
    blocks: bool,
    check: &dyn Fn() -> Result<()>,
    mut draw: impl FnMut(&mut Raster, usize, i32, i32) -> Result<Option<bool>>,
) -> Result<(Raster, Diagnostics)> {
    let mut diagnostics = Diagnostics::default();
    let locations = choose(tile, region, &mut diagnostics, check)?;
    let mut raster = Raster::new(detail, biomes, blocks);
    for (i, candidates) in locations.into_iter().enumerate() {
        let mut occupied = false;
        for (attempt, (_, cx, cz)) in candidates.ranked.into_iter().flatten().enumerate() {
            // Cancellation is not a corrupt chunk and must abort the whole tile.
            check()?;
            diagnostics.chunk_attempts += 1;
            match draw(&mut raster, i, cx, cz) {
                Ok(Some(drawn)) => {
                    if drawn {
                        occupied = true;
                        diagnostics.fallback_cells += usize::from(attempt != 0);
                        break;
                    }
                    diagnostics.empty_chunks += 1;
                }
                Ok(None) => diagnostics.missing_chunks += 1,
                Err(_) => diagnostics.unreadable_chunks += 1,
            }
        }
        if candidates.limited && !occupied {
            diagnostics.sampling_limited_cells += 1;
        }
    }
    Ok((raster, diagnostics))
}

fn write_tile(
    tile: Tile,
    region: &Path,
    detail: Option<u8>,
    biomes: bool,
    blocks: bool,
    mut out: impl Write,
) -> Result<()> {
    let (raster, diagnostics) = render(tile, region, detail, biomes, blocks)?;
    write!(
        out,
        r#"{{"tile_x":{},"tile_z":{},"level":{},"step_chunks":{},"min_cx":{},"min_cz":{},"invalid_regions":{},"invalid_slots":{},"unreadable_chunks":{},"chunk_attempts":{},"empty_chunks":{},"missing_chunks":{},"fallback_cells":{},"sampling_limited_cells":{}"#,
        tile.tx,
        tile.tz,
        tile.level,
        tile.step,
        tile.min_x,
        tile.min_z,
        diagnostics.invalid_regions,
        diagnostics.invalid_slots,
        diagnostics.unreadable_chunks,
        diagnostics.chunk_attempts,
        diagnostics.empty_chunks,
        diagnostics.missing_chunks,
        diagnostics.fallback_cells,
        diagnostics.sampling_limited_cells
    )?;
    if let Some(detail) = detail {
        write!(out, r#","detail_blocks":{detail}"#)?;
    }
    out.write_all(br#","cells":["#)?;
    for (j, row) in raster.cells.chunks(raster.width).enumerate() {
        if j != 0 {
            out.write_all(b",")?;
        }
        out.write_all(b"[")?;
        for (i, sample) in row.iter().enumerate() {
            if i != 0 {
                out.write_all(b",")?;
            }
            if let Some(Sample { y, kind }) = sample {
                // Both parts originate from fixed terrain classes and integer heights.
                write!(out, r#"[{y},"{kind}"]"#)?;
            } else {
                out.write_all(b"null")?;
            }
        }
        out.write_all(b"]")?;
    }
    out.write_all(b"]")?;
    if let Some(layer) = raster.biomes {
        layer.write(&mut out, raster.width, LayerKind::Biome)?;
    }
    if let Some(layer) = raster.blocks {
        layer.write(&mut out, raster.width, LayerKind::Block)?;
    }
    out.write_all(b"}\n")?;
    out.flush()?;
    Ok(())
}

pub fn run(args: &[OsString]) -> Result<()> {
    if !(5..=8).contains(&args.len()) || args[0] != "map-tile" {
        return Err(HELP.into());
    }
    let tx: i32 = args[2].to_str().ok_or(HELP)?.parse().map_err(|_| HELP)?;
    let tz: i32 = args[3].to_str().ok_or(HELP)?.parse().map_err(|_| HELP)?;
    let level: u32 = args[4].to_str().ok_or(HELP)?.parse().map_err(|_| HELP)?;
    let tile = Tile::new(tx, tz, level)?;
    let mut detail = None;
    let mut biomes = false;
    let mut blocks = false;
    for arg in &args[5..] {
        let flag = arg.to_str().ok_or(HELP)?;
        match flag {
            "--biomes" if !biomes => biomes=true,
            "--blocks" if !blocks => blocks=true,
            "--detail=4" | "--detail=2" if detail.is_none() && level==0 => {
                detail=Some(if flag=="--detail=4" {4}else{2});
            }
            _ => return Err(format!("invalid or repeated map-tile flag {flag} (detail must be 4 or 2 and is only supported at level 0)").into()),
        }
    }
    let region = world::region_dir(Path::new(&args[1]))?;
    write_tile(
        tile,
        &region,
        detail,
        biomes,
        blocks,
        BufWriter::new(io::stdout().lock()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };
    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "geonexis-terrain-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn header(path: &Path, rx: i32, rz: i32, slot: Option<usize>) {
        let mut bytes = vec![0u8; 3 * 4096];
        if let Some(i) = slot {
            bytes[i * 4..i * 4 + 4].copy_from_slice(&0x201u32.to_be_bytes());
        }
        fs::write(path.join(format!("r.{rx}.{rz}.mca")), bytes).unwrap();
    }

    #[test]
    fn tile_coords_are_floor_aligned_and_do_not_wrap() {
        let t = Tile::new(-1, 2, 2).unwrap();
        assert_eq!((t.min_x, t.max_x, t.min_z, t.max_z), (-64, -1, 128, 191));
        assert_eq!(t.cell_at(-1, 191), Some(255));
        assert_eq!(t.cell_at(-64, 128), Some(0));
        assert_eq!(t.cell_at(0, 128), None);
        assert!(Tile::new(0, 0, 18).is_ok());
        assert!(Tile::new(0, 0, 19).is_err());
        assert!(Tile::new(i32::MAX, 0, 2).is_err());
    }

    #[test]
    fn cancelled_requests_are_isolated_and_never_look_like_missing_terrain() {
        let dir = Temp::new();
        let atlas = Atlas::new(dir.0.clone());
        let old = atlas.request();
        let latest = atlas.request();
        old.cancel();
        for result in [
            old.preview([-1, 0, 0, 0], 1),
            old.tile((-1, 0, 0, 1)),
            old.tile((0, 0, 8, 16)),
        ] {
            let err = result.err().unwrap();
            assert_eq!(
                err.downcast_ref::<io::Error>().unwrap().kind(),
                io::ErrorKind::Interrupted
            );
        }
        assert_eq!(atlas.stats(), (0, 0, 0));
        assert!(latest.preview([-1, 0, 0, 0], 1).is_ok());
        assert_eq!(atlas.stats().1, 2);
        assert!(!latest.cancelled());
    }

    #[test]
    fn cancellation_during_draw_skips_remaining_chunks() {
        let dir = Temp::new();
        header(&dir.0, 0, 0, Some(0));
        header(&dir.0, 1, 0, Some(0));
        let reads = std::cell::Cell::new(0);
        let result = render_with(
            Tile::new(0, 0, 2).unwrap(),
            &dir.0,
            None,
            true,
            true,
            &|| {
                if reads.get() == 0 {
                    Ok(())
                } else {
                    Err("stop".into())
                }
            },
            |_, _, _, _| {
                reads.set(reads.get() + 1);
                Ok(Some(true))
            },
        );
        assert_eq!(result.err().unwrap().to_string(), "stop");
        assert_eq!(reads.get(), 1);
    }

    #[test]
    fn sparse_candidates_fill_only_their_cells_at_both_paths() {
        let dir = Temp::new();
        // Slot (31,31) in region (-1,-1) is the world chunk (-1,-1).
        header(&dir.0, -1, -1, Some(1023));
        for level in [0, 5, 6, 16] {
            let t = Tile::new(-1, -1, level).unwrap();
            let mut diag = Diagnostics::default();
            let occupied = choose(t, &dir.0, &mut diag, &|| Ok(())).unwrap();
            assert_eq!(occupied.iter().flat_map(|c| c.ranked).flatten().count(), 1);
            assert_eq!(
                occupied[255].ranked[0].map(|(_, x, z)| (x, z)),
                Some((-1, -1))
            );
            assert_eq!(diag.invalid_regions, 0);
        }
    }

    #[test]
    fn three_empty_near_regions_do_not_look_like_verified_emptiness() {
        let dir = Temp::new();
        // Texel 0 covers chunks [0,255] along both axes. Put a real (but
        // unsampled) file in the fourth-closest region, and farther placeholders.
        for (x, z, slot) in [
            (3, 3, None),
            (3, 4, None),
            (4, 3, None),
            (4, 4, Some(0)),
            (0, 0, None),
        ] {
            header(&dir.0, x, z, slot);
        }
        let mut diag = Diagnostics::default();
        let occupied = choose(Tile::new(0, 0, 8).unwrap(), &dir.0, &mut diag, &|| Ok(())).unwrap();
        assert!(occupied[0].ranked[0].is_none());
        assert!(occupied[0].limited);
    }

    #[test]
    fn tile_tries_real_terrain_after_allocated_proto_chunk() {
        fn string(v: &mut Vec<u8>, s: &[u8]) {
            v.extend((s.len() as u16).to_be_bytes());
            v.extend(s);
        }
        fn key(v: &mut Vec<u8>, ty: u8, name: &[u8]) {
            v.push(ty);
            string(v, name);
        }
        fn nbt(terrain: bool) -> Vec<u8> {
            let mut v = vec![];
            key(&mut v, 10, b"");
            key(&mut v, 9, b"sections");
            v.push(10);
            v.extend(i32::from(terrain).to_be_bytes());
            if terrain {
                key(&mut v, 1, b"Y");
                v.push(4);
                key(&mut v, 10, b"block_states");
                key(&mut v, 9, b"palette");
                v.push(8);
                v.extend(2_i32.to_be_bytes());
                string(&mut v, b"stone");
                string(&mut v, b"granite");
                key(&mut v, 12, b"data");
                v.extend(256_i32.to_be_bytes());
                for _ in 0..256 {
                    v.extend(0x1111_1111_0000_0000u64.to_be_bytes());
                }
                v.push(0);
                key(&mut v, 10, b"biomes");
                key(&mut v, 9, b"palette");
                v.push(8);
                v.extend(2_i32.to_be_bytes());
                string(&mut v, b"minecraft:plains");
                string(&mut v, b"minecraft:forest");
                key(&mut v, 12, b"data");
                v.extend(1_i32.to_be_bytes());
                v.extend(0xAAAA_AAAA_AAAA_AAAAu64.to_be_bytes());

                v.extend([0, 0]);
            }
            v.push(0);
            v
        }
        let dir = Temp::new();
        let mut bytes = vec![0u8; 4 * 4096];
        // The closest chunk (1,1) is an allocated proto. The next closest
        // offered by this header (2,1) has a real, uniform stone section.
        for (slot, pr, terrain) in [(33usize, 2usize, false), (34, 3, true)] {
            bytes[4 * slot..4 * slot + 4].copy_from_slice(&((pr as u32) << 8 | 1).to_be_bytes());
            let payload = nbt(terrain);
            let start = pr * 4096;
            bytes[start..start + 4].copy_from_slice(&((1 + payload.len()) as u32).to_be_bytes());
            bytes[start + 4] = 3;
            bytes[start + 5..start + 5 + payload.len()].copy_from_slice(&payload);
        }
        fs::write(dir.0.join("r.0.0.mca"), bytes).unwrap();
        let mut json = Vec::new();
        write_tile(
            Tile::new(0, 0, 2).unwrap(),
            &dir.0,
            None,
            false,
            false,
            &mut json,
        )
        .unwrap();
        let json = String::from_utf8(json).unwrap();
        assert!(json.contains(
            r#""chunk_attempts":2,"empty_chunks":1,"missing_chunks":0,"fallback_cells":1,"#
        ));
        assert!(json.contains(r#""cells":[[[79,"stone"],null"#));
        assert!(!json.contains("biome_palette"));
        let (coarse, _) = render(Tile::new(0, 0, 2).unwrap(), &dir.0, None, true, true).unwrap();
        let exact = coarse.blocks.as_ref().unwrap();
        assert_eq!(exact.ids["minecraft:granite"], 0);
        assert_eq!(exact.cells[0], Some(0));
        let coarse = coarse.biomes.unwrap();
        assert_eq!(coarse.ids.len(), 1);
        assert_eq!(coarse.ids.get("minecraft:plains"), Some(&0));
        assert_eq!(coarse.cells[0], Some(0));
        assert!(coarse.cells[1..].iter().all(Option::is_none));

        // At detail L0, only the true stone chunk (2,1) fills its own 4x4/8x8
        // samples, while its allocated proto neighbor and missing chunks stay null.
        let tile = Tile::new(0, 0, 0).unwrap();
        for detail in [4, 2] {
            let (raster, diag) = render(tile, &dir.0, Some(detail), true, true).unwrap();
            let biomes = raster.biomes.as_ref().unwrap();
            assert_eq!(biomes.ids.len(), 2);
            assert_eq!(biomes.ids["minecraft:plains"], 0);
            assert_eq!(biomes.ids["minecraft:forest"], 1);
            let exact = raster.blocks.as_ref().unwrap();
            assert_eq!(exact.ids["minecraft:stone"], 0);
            assert_eq!(exact.ids["minecraft:granite"], 1);
            let stride = 16 / usize::from(detail);
            assert_eq!(raster.width, 16 * stride);
            assert_eq!(diag.chunk_attempts, 2);
            assert_eq!(diag.empty_chunks, 1);
            assert_eq!(raster.cells.iter().flatten().count(), stride * stride);
            for (i, sample) in raster.cells.iter().enumerate() {
                let (x, z) = (i % raster.width, i / raster.width);
                let covered =
                    (2 * stride..3 * stride).contains(&x) && (stride..2 * stride).contains(&z);
                let bx = usize::from(detail) / 2 + (x % stride) * usize::from(detail);
                assert_eq!(biomes.cells[i], covered.then_some((bx / 4 % 2) as u16));
                assert_eq!(exact.cells[i], covered.then_some(u16::from(bx >= 8)));
                assert_eq!(
                    *sample,
                    covered.then_some(Sample {
                        y: 79,
                        kind: "stone"
                    })
                );
            }
        }
    }
}
