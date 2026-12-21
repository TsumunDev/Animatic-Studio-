//! Small top-down raster of stored blocks for the Studio picker.
//! One decoded chunk at a time, with an explicit cap on the output raster.
use crate::world::{self, Chunk};
use std::collections::HashMap;
use std::error::Error;
use std::ffi::OsString;
use std::io::{self, BufWriter, Write};
use std::path::Path;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const DEFAULT_STEP: usize = 4;
const MAX_CELLS: usize = 32_768;
const MAX_AXIS: i32 = 20;
const HELP: &str =
    "Usage: animatic-studio-engine preview <world-or-region-dir> <min-cx> <min-cz> <max-cx> <max-cz> [--step=1|2|4] [--blocks] (inclusive chunk indices, max 20x20 and 32768 samples)";

#[derive(Clone, Copy, Debug)]
struct Bounds {
    min_cx: i32,
    min_cz: i32,
    max_cx: i32,
    max_cz: i32,
    step: usize,
    blocks: bool,
}
impl Bounds {
    fn parse(args: &[OsString]) -> Result<Self> {
        if !(6..=8).contains(&args.len()) || args[0] != "preview" {
            return Err(HELP.into());
        }
        let mut values = [0; 4];
        for (i, arg) in args[2..6].iter().enumerate() {
            values[i] = arg
                .to_str()
                .and_then(|s| s.parse::<i32>().ok())
                .ok_or("preview coordinates must be signed integer chunk indices")?;
            if !(-1_875_000..1_875_000).contains(&values[i]) {
                return Err("preview chunk coordinate outside Java world bounds".into());
            }
        }
        let [min_cx, min_cz, max_cx, max_cz] = values;
        if max_cx < min_cx || max_cz < min_cz {
            return Err("preview selection inverted: min must not exceed max".into());
        }
        if max_cx - min_cx >= MAX_AXIS || max_cz - min_cz >= MAX_AXIS {
            return Err("preview selection exceeds 20x20 chunks".into());
        }
        let mut step = None;
        let mut blocks = false;
        for arg in &args[6..] {
            let flag = arg.to_str().ok_or(HELP)?;
            match flag {
                "--blocks" if !blocks => blocks = true,
                "--step=1" | "--step=2" | "--step=4" if step.is_none() => {
                    step = Some(match flag {
                        "--step=1" => 1,
                        "--step=2" => 2,
                        _ => 4,
                    });
                }
                _ => {
                    return Err(format!(
                        "invalid or repeated preview option: {flag} (steps: 1, 2 or 4)"
                    )
                    .into())
                }
            }
        }
        let bounds = Self {
            min_cx,
            min_cz,
            max_cx,
            max_cz,
            step: step.unwrap_or(DEFAULT_STEP),
            blocks,
        };
        if bounds.width() * bounds.height() > MAX_CELLS {
            return Err("preview selection exceeds 32768 samples for this step".into());
        }
        Ok(bounds)
    }

    fn per_chunk(self) -> usize {
        16 / self.step
    }
    fn width(self) -> usize {
        (self.max_cx - self.min_cx + 1) as usize * self.per_chunk()
    }
    fn height(self) -> usize {
        (self.max_cz - self.min_cz + 1) as usize * self.per_chunk()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sample {
    pub(crate) y: i32,
    pub(crate) kind: &'static str,
}

pub(crate) fn surface_kind(id: &str) -> Option<&'static str> {
    let path = id.split_once(':').map_or(id, |(_, path)| path);
    let kind = match path {
        "air" | "cave_air" | "void_air" | "structure_void" | "light" | "barrier" => return None,
        "snow" | "snow_block" | "powder_snow" | "ice" | "packed_ice" | "blue_ice"
        | "frosted_ice" => "snow",
        "grass_block" | "grass" | "short_grass" | "tall_grass" | "moss_block" | "moss_carpet"
        | "fern" | "large_fern" | "podzol" | "mycelium" => "grass",
        "sand" | "red_sand" | "gravel" | "sandstone" | "red_sandstone" => "sand",
        "dirt" | "coarse_dirt" | "rooted_dirt" | "dirt_path" | "farmland" | "mud"
        | "packed_mud" => "dirt",
        "lava" | "flowing_lava" => "lava",
        "glass" | "glass_pane" => "glass",
        "pumpkin_stem" | "melon_stem" | "attached_pumpkin_stem" | "attached_melon_stem" => "grass",
        p if p.ends_with("_glass") || p.ends_with("_glass_pane") => "glass",
        "water" | "flowing_water" | "bubble_column" | "kelp" | "kelp_plant" | "seagrass"
        | "tall_seagrass" => "water",
        "stone" | "cobblestone" | "deepslate" | "cobbled_deepslate" | "andesite" | "diorite"
        | "granite" | "tuff" | "calcite" | "bedrock" | "basalt" | "blackstone" | "end_stone" => {
            "stone"
        }
        p if p.ends_with("_leaves") || p.ends_with("_wart_block") => "leaves",
        p if ["_log", "_wood", "_planks", "_stem", "_hyphae"]
            .iter()
            .any(|suffix| p.ends_with(suffix)) =>
        {
            "wood"
        }
        p if p.ends_with("_stone") || p.ends_with("_ore") => "stone",
        _ => "other",
    };
    Some(kind)
}

pub(crate) fn top(chunk: &Chunk, x: u8, z: u8) -> Option<Sample> {
    chunk
        .pick_column_top(x, z, surface_kind)
        .map(|(y, kind)| Sample { y, kind })
}

#[derive(Clone, Copy)]
pub(crate) enum LayerKind {
    Biome,
    Block,
}

const MAX_SURFACE_NAMES: usize = 1024;
const MAX_SURFACE_NAME_BYTES: usize = 512;
const MAX_SURFACE_PALETTE_BYTES: usize = 64 * 1024;

pub(crate) struct NamedLayer {
    pub(crate) ids: HashMap<String, u16>,
    pub(crate) cells: Vec<Option<u16>>,
    name_bytes: usize,
    omitted: usize,
}

impl NamedLayer {
    pub(crate) fn new(cells: usize) -> Self {
        Self {
            ids: HashMap::new(),
            cells: vec![None; cells],
            name_bytes: 0,
            omitted: 0,
        }
    }

    pub(crate) fn set(&mut self, i: usize, name: Option<&str>) {
        self.cells[i] = name.and_then(|name| {
            if let Some(&known) = self.ids.get(name) {
                return Some(known);
            }
            if self.ids.len() >= MAX_SURFACE_NAMES
                || name.len() > MAX_SURFACE_NAME_BYTES
                || self.name_bytes + name.len() > MAX_SURFACE_PALETTE_BYTES
            {
                self.omitted += 1;
                return None;
            }
            let id = self.ids.len() as u16;
            self.ids.insert(name.to_owned(), id);
            self.name_bytes += name.len();
            Some(id)
        });
    }

    pub(crate) fn write(
        &self,
        out: &mut impl Write,
        width: usize,
        prefix: LayerKind,
    ) -> io::Result<()> {
        let prefix = match prefix {
            LayerKind::Biome => "biome",
            LayerKind::Block => "block",
        };
        let mut palette = vec![""; self.ids.len()];
        for (name, &id) in &self.ids {
            palette[usize::from(id)] = name;
        }
        write!(out, r#","{prefix}_palette":["#)?;
        for (i, name) in palette.into_iter().enumerate() {
            if i != 0 {
                out.write_all(b",")?;
            }
            quote(out, name)?;
        }
        write!(out, r#"],"{prefix}_cells":["#)?;
        for (j, row) in self.cells.chunks(width).enumerate() {
            if j != 0 {
                out.write_all(b",")?;
            }
            out.write_all(b"[")?;
            for (i, cell) in row.iter().enumerate() {
                if i != 0 {
                    out.write_all(b",")?;
                }
                if let Some(index) = cell {
                    write!(out, "{index}")?;
                } else {
                    out.write_all(b"null")?;
                }
            }
            out.write_all(b"]")?;
        }
        write!(out, r#"],"{prefix}_omitted_cells":{}"#, self.omitted)
    }
}

fn quote(out: &mut impl Write, text: &str) -> io::Result<()> {
    out.write_all(b"\"")?;
    for c in text.chars() {
        match c {
            '"' => out.write_all(b"\\\"")?,
            '\\' => out.write_all(b"\\\\")?,
            control if control <= '\u{001f}' => write!(out, "\\u{:04x}", control as u32)?,
            _ => write!(out, "{c}")?,
        }
    }
    out.write_all(b"\"")
}

struct Preview {
    bounds: Bounds,
    cells: Vec<Option<Sample>>,
    blocks: Option<NamedLayer>,
}
impl Preview {
    fn read(path: &Path, bounds: Bounds) -> Result<Self> {
        let region = world::region_dir(path)?;
        let width = bounds.width();
        let stride = bounds.per_chunk();
        let samples = (0..stride).map(|n| (bounds.step / 2 + n * bounds.step) as u8);
        let mut cells = vec![None; width * bounds.height()];
        let mut blocks = bounds.blocks.then(|| NamedLayer::new(cells.len()));
        for (dz, cz) in (bounds.min_cz..=bounds.max_cz).enumerate() {
            for (dx, cx) in (bounds.min_cx..=bounds.max_cx).enumerate() {
                let Some(chunk) = world::read_chunk(&region, cx, cz)? else {
                    continue;
                };
                for (j, z) in samples.clone().enumerate() {
                    let row = dz * stride + j;
                    for (i, x) in samples.clone().enumerate() {
                        let col = dx * stride + i;
                        let i = row * width + col;
                        let surface = top(&chunk, x, z);
                        cells[i] = surface;
                        if let Some(ids) = blocks.as_mut() {
                            ids.set(i, surface.map(|s| chunk.block_name(x, s.y, z)));
                        }
                    }
                }
            }
        }
        Ok(Self {
            bounds,
            cells,
            blocks,
        })
    }

    fn write(&self, mut out: impl Write) -> io::Result<()> {
        let Bounds {
            min_cx,
            min_cz,
            max_cx,
            max_cz,
            step,
            ..
        } = self.bounds;
        write!(
            out,
            r#"{{"min_cx":{min_cx},"min_cz":{min_cz},"max_cx":{max_cx},"max_cz":{max_cz},"step":{step},"cells":["#
        )?;
        for (j, row) in self.cells.chunks(self.bounds.width()).enumerate() {
            if j != 0 {
                out.write_all(b",")?;
            }
            out.write_all(b"[")?;
            for (i, cell) in row.iter().enumerate() {
                if i != 0 {
                    out.write_all(b",")?;
                }
                if let Some(Sample { y, kind }) = cell {
                    // `kind` is one of the static ASCII literals above, not NBT content.
                    write!(out, r#"[{y},"{kind}"]"#)?;
                } else {
                    out.write_all(b"null")?;
                }
            }
            out.write_all(b"]")?;
        }
        out.write_all(b"]")?;
        if let Some(layer) = self.blocks.as_ref() {
            layer.write(&mut out, self.bounds.width(), LayerKind::Block)?;
        }
        out.write_all(b"}\n")?;
        out.flush()
    }
}

pub fn run(args: &[OsString]) -> Result<()> {
    let bounds = Bounds::parse(args)?;
    let preview = Preview::read(Path::new(&args[1]), bounds)?;
    // Parse all selected chunks before producing output so a damaged record is
    // an error, never a partial JSON map interpreted as a valid empty selection.
    preview.write(BufWriter::new(io::stdout().lock()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };
    static NEXT: AtomicU64 = AtomicU64::new(0);

    fn parse(args: &[&str]) -> Result<Bounds> {
        Bounds::parse(&args.iter().map(OsString::from).collect::<Vec<_>>())
    }
    fn selection(values: [&str; 4]) -> Result<Bounds> {
        parse(&[
            "preview", "world", values[0], values[1], values[2], values[3],
        ])
    }
    #[test]
    fn bounds_validate_inclusive_axes_and_world_limit() {
        let b = selection(["-19", "-5", "0", "14"]).unwrap();
        assert_eq!((b.width(), b.height()), (80, 80));
        assert!(selection(["-20", "0", "0", "0"]).is_err());
        assert!(selection(["0", "-20", "0", "0"]).is_err());
        assert!(selection(["1", "0", "0", "0"]).is_err());
        assert!(selection(["1x", "0", "2", "0"]).is_err());
        assert!(selection(["0", "0", "1875000", "0"]).is_err());
        assert!(parse(&["preview", "world", "1", "0", "0"]).is_err());
    }

    #[test]
    fn step_accepts_exact_grid_and_caps_total_independently_of_axis() {
        for (flag, size) in [("--step=1", 16), ("--step=2", 8), ("--step=4", 4)] {
            let b = parse(&["preview", "world", "0", "0", "0", "0", flag]).unwrap();
            assert_eq!((b.width(), b.height()), (size, size));
        }
        assert!(parse(&["preview", "world", "0", "0", "7", "15", "--step=1"]).is_ok());
        assert!(parse(&["preview", "world", "0", "0", "7", "16", "--step=1"]).is_err());
        assert!(parse(&["preview", "world", "0", "0", "20", "0", "--step=2"]).is_err());
        assert!(parse(&["preview", "world", "0", "0", "0", "0", "--step=3"]).is_err());
    }

    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "geonexis-preview-rust-test-{}-{}",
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

    /// One uncompressed chunk in the last slot of negative region (-1, -1).
    /// Section -1 has grass at y=-1/local (2,6) above stone, water at
    /// y=-15/local (6,2), and an unsampled leaf at local (7,2).
    fn case_region() -> Vec<u8> {
        fn string(v: &mut Vec<u8>, s: &[u8]) {
            v.extend((s.len() as u16).to_be_bytes());
            v.extend(s);
        }
        fn key(v: &mut Vec<u8>, id: u8, s: &[u8]) {
            v.push(id);
            string(v, s);
        }
        let mut nbt = vec![];
        key(&mut nbt, 10, b"");
        key(&mut nbt, 9, b"sections");
        nbt.push(10);
        nbt.extend(1_i32.to_be_bytes());
        key(&mut nbt, 1, b"Y");
        nbt.push(255);
        key(&mut nbt, 10, b"block_states");
        key(&mut nbt, 9, b"palette");
        nbt.push(8);
        nbt.extend(5_i32.to_be_bytes());
        for block in [
            b"air".as_slice(),
            b"grass_block",
            b"water",
            b"stone",
            b"oak_leaves",
        ] {
            string(&mut nbt, block);
        }
        let mut packed = [0u64; 256];
        let mut set = |x: usize, y: usize, z: usize, id: u64| {
            let i = y * 256 + z * 16 + x;
            packed[i / 16] |= id << (i % 16 * 4);
        };
        set(2, 15, 6, 1);
        set(2, 14, 6, 3);
        set(6, 1, 2, 2);
        set(7, 15, 2, 4);
        key(&mut nbt, 12, b"data");
        nbt.extend(256_i32.to_be_bytes());
        for word in packed {
            nbt.extend(word.to_be_bytes());
        }
        nbt.extend([0, 0, 0]);
        let mut region = vec![0; 3 * 4096];
        region[4092..4096].copy_from_slice(&[0, 0, 2, 1]);
        region[8192..8196].copy_from_slice(&((1 + nbt.len()) as u32).to_be_bytes());
        region[8196] = 3;
        region[8197..8197 + nbt.len()].copy_from_slice(&nbt);
        region
    }

    #[test]
    fn raster_has_world_negative_xz_axis_order_heights_and_nulls() {
        let tmp = Temp::new();
        let region = tmp.0.join("dimensions/minecraft/overworld/region");
        fs::create_dir_all(&region).unwrap();
        fs::write(region.join("r.-1.-1.mca"), case_region()).unwrap();
        let preview = Preview::read(&tmp.0, selection(["-1", "-1", "0", "-1"]).unwrap()).unwrap();
        let mut json = Vec::new();
        preview.write(&mut json).unwrap();
        assert_eq!(
            String::from_utf8(json).unwrap(),
            concat!(
                r#"{"min_cx":-1,"min_cz":-1,"max_cx":0,"max_cz":-1,"step":4,"cells":["#,
                r#"[null,[-15,"water"],null,null,null,null,null,null],"#,
                r#"[[-1,"grass"],null,null,null,null,null,null,null],"#,
                r#"[null,null,null,null,null,null,null,null],"#,
                r#"[null,null,null,null,null,null,null,null]]}"#,
                "\n"
            )
        );
    }

    #[test]
    fn native_resolution_retains_a_block_skipped_by_coarse_grid() {
        let tmp = Temp::new();
        let region = tmp.0.join("region");
        fs::create_dir(&region).unwrap();
        fs::write(region.join("r.-1.-1.mca"), case_region()).unwrap();
        let args = ["preview", "world", "-1", "-1", "-1", "-1", "--step=1"];
        let raster = Preview::read(&tmp.0, parse(&args).unwrap()).unwrap();
        assert_eq!(raster.cells.len(), 16 * 16);
        assert_eq!(
            raster.cells[2 * 16 + 7],
            Some(Sample {
                y: -1,
                kind: "leaves"
            })
        );
        assert_eq!(
            raster.cells[6 * 16 + 2],
            Some(Sample {
                y: -1,
                kind: "grass"
            })
        );
        let out = Preview::read(&tmp.0, selection(["-1", "-1", "-1", "-1"]).unwrap()).unwrap();
        assert_eq!(out.cells.len(), 4 * 4);
        assert!(!out.cells.iter().flatten().any(|s| s.kind == "leaves"));
    }

    #[test]
    fn existing_damaged_region_is_not_treated_as_missing() {
        let tmp = Temp::new();
        let region = tmp.0.join("region");
        fs::create_dir(&region).unwrap();
        let bounds = selection(["-1", "-1", "-1", "-1"]).unwrap();
        assert!(Preview::read(&tmp.0, bounds)
            .unwrap()
            .cells
            .iter()
            .all(Option::is_none));
        fs::write(region.join("r.-1.-1.mca"), [0; 16]).unwrap();
        assert!(Preview::read(&tmp.0, bounds)
            .err()
            .unwrap()
            .to_string()
            .contains("short region header"));
    }

    #[test]
    fn semantic_colors_are_not_asset_or_namespace_dependent() {
        for (id, kind) in [
            ("minecraft:snow_block", "snow"),
            ("geonexis:golden_leaves", "leaves"),
            ("minecraft:red_sand", "sand"),
            ("geonexis:cedar_log", "wood"),
            ("minecraft:iron_ore", "stone"),
            ("minecraft:glass", "glass"),
            ("minecraft:black_stained_glass_pane", "glass"),
            ("minecraft:coarse_dirt", "dirt"),
            ("minecraft:lava", "lava"),
            ("minecraft:unknown", "other"),
        ] {
            assert_eq!(surface_kind(id), Some(kind));
        }
        assert_eq!(surface_kind("minecraft:cave_air"), None);
    }
    #[test]
    fn biome_palette_is_bounded_and_stable() {
        let mut layer = NamedLayer::new(MAX_SURFACE_NAMES + 3);
        for i in 0..MAX_SURFACE_NAMES {
            layer.set(i, Some(&format!("fixture:biome_{i}")));
        }
        layer.set(MAX_SURFACE_NAMES, Some("fixture:excluded"));
        layer.set(MAX_SURFACE_NAMES + 1, Some("fixture:biome_10"));
        layer.set(MAX_SURFACE_NAMES + 2, None);
        assert_eq!(layer.ids.len(), MAX_SURFACE_NAMES);
        assert_eq!(layer.omitted, 1);
        assert_eq!(layer.cells[MAX_SURFACE_NAMES], None);
        assert_eq!(layer.cells[MAX_SURFACE_NAMES + 1], Some(10));
        let mut json = Vec::new();
        layer
            .write(&mut json, layer.cells.len(), LayerKind::Biome)
            .unwrap();
        let json = String::from_utf8(json).unwrap();
        assert!(json.starts_with(
            r#","biome_palette":["fixture:biome_0","fixture:biome_1","fixture:biome_2""#
        ));
        assert!(json.ends_with(r#",null,10,null]],"biome_omitted_cells":1"#));
    }
}
