#![forbid(unsafe_code)]
use animatic_studio_engine::{
    caves::{Cell, Mask},
    export::ObjWriter,
    mesh::{mesh_section, Block, Mode},
    rules::Rules,
    world::{self, Chunk},
};
use std::{
    collections::{BTreeMap, HashMap},
    env,
    error::Error,
    ffi::{OsStr, OsString},
    fs::{self, File, OpenOptions},
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const HELP: &str = "Animatic Studio 0.3.1 | Minecraft Java scene exporter
Usage: animatic-studio-engine export <world-or-region-dir> <new.obj> <min-cx> <min-cz> <max-cx> <max-cz> [--greedy|--cull] [--memory-mib=N] [--local-origin] [--y-range=MIN,MAX] [--hide-enclosed-caves]
Inventory: animatic-studio-engine world-info <world-or-dimension-or-region-dir>
Saved anchors: animatic-studio-engine entities <world> <min-x> <min-y> <min-z> <max-x> <max-y> <max-z> <comma-separated-types> [--models] (inclusive blocks)
Terrain overview: animatic-studio-engine map-tile <world-or-region-dir> <tile-x> <tile-z> <level> [--detail=4|2, level 0 only]
Preview: animatic-studio-engine preview <world-or-region-dir> <min-cx> <min-cz> <max-cx> <max-cz> [--step=1|2|4]
Blender protocol (binary stdin/stdout): animatic-studio-engine compact <world> <min-cx> <min-cz> <max-cx> <max-cz> <side> [block flags] [--work <folder> <context>] [--expanded | --no-instances | --dense]
Model stream: animatic-studio-engine blocks <world-or-region-dir> <min-cx> <min-cz> <max-cx> <max-cz> [--vanilla-cull] [--y-range=MIN,MAX] [--xz-range=X0,Z0,X1,Z1]
--rules=drop:stone,mod:name;groups:leaves,grass;box:X0,Y0,Z0,X1,Y1,Z1;air
Optional rules: only:IDs, except:IDs (family exceptions), inside, hide or fill. Textured only: individual, split:IDs or keep_faces.
Coordinates are inclusive CHUNK indices (16 blocks per side), not block coordinates.
Example: animatic-studio-engine export ./World ./take-01.obj -1 -1 1 1 --greedy
Missing chunks and the outside of the selection are air; the cut is capped.
A completed export never replaces an existing file. Target must support hard links.
--memory-mib=N: decoded-chunk retention estimate only (default: 128); not an RSS cap.
--local-origin: subtract minimum selected X/Z in blocks; original anchor is saved in the OBJ.
No Minecraft textures or partial block models in this foundation.";
const MAT_LIMIT: usize = 32768;
const CAVE_OCCLUDER: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct Bounds {
    xmin: i32,
    zmin: i32,
    xmax: i32,
    zmax: i32,
}
impl Bounds {
    fn contains(self, x: i32, z: i32) -> bool {
        (self.xmin..=self.xmax).contains(&x) && (self.zmin..=self.zmax).contains(&z)
    }
}

struct Config {
    input: PathBuf,
    out: PathBuf,
    bounds: Bounds,
    mode: Mode,
    local_origin: bool,
    rules: Rules,
    y_range: Option<(i32, i32)>,
    budget: usize,
}
fn parse(args: &[OsString]) -> Result<Config> {
    if args.len() < 7 || args[0] != "export" {
        return Err(HELP.into());
    }
    let mut c = [0i32; 4];
    for (n, v) in c.iter_mut().zip(&args[3..7]) {
        *n = v
            .to_str()
            .ok_or("coordinate is not text")?
            .parse::<i32>()
            .map_err(|_| "coordinates must be signed integer chunk indices")?;
        if !(-1_875_000..1_875_000).contains(n) {
            return Err("chunk coordinate outside Java world bounds".into());
        }
    }
    let [xmin, zmin, xmax, zmax] = c;
    if xmin > xmax || zmin > zmax {
        return Err("selection inverted: min must not exceed max".into());
    }
    let out = PathBuf::from(&args[2]);
    if !out
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|s| s.eq_ignore_ascii_case("obj"))
    {
        return Err("output must end in .obj".into());
    }
    let mut mode = None;
    let mut budget = None;
    let mut local_origin = false;
    let mut hide_enclosed_caves = false;
    let mut rules = None;
    let mut y_range = None;
    for arg in &args[7..] {
        let s = arg.to_str().ok_or("invalid flag")?;
        match s {
            "--local-origin" if !local_origin => local_origin = true,
            "--hide-enclosed-caves" if !hide_enclosed_caves => hide_enclosed_caves = true,
            _ if s.starts_with("--rules=") && rules.is_none() => {
                rules = Some(Rules::parse(&s[8..])?)
            }
            "--greedy" | "--cull" if mode.is_none() => {
                mode = Some(if s == "--cull" {
                    Mode::Cull
                } else {
                    Mode::Greedy
                })
            }
            _ if s.starts_with("--y-range=") && y_range.is_none() => {
                let (low, high) = s["--y-range=".len()..]
                    .split_once(',')
                    .ok_or("y-range must be MIN,MAX inclusive block Y")?;
                let (low, high) = (low.parse::<i32>()?, high.parse::<i32>()?);
                if low < -2048 || high > 2047 || low > high {
                    return Err("y-range must be ordered within -2048..=2047".into());
                }
                y_range = Some((low, high));
            }
            _ if s.starts_with("--memory-mib=") && budget.is_none() => {
                let mib = s["--memory-mib=".len()..].parse::<usize>()?;
                if mib == 0 {
                    return Err("memory budget must be positive".into());
                }
                budget = Some(
                    mib.checked_mul(1024 * 1024)
                        .ok_or("memory budget overflow")?,
                );
            }
            _ => return Err(format!("unknown or repeated flag: {s}").into()),
        }
    }
    let mut rules = rules.unwrap_or_default();
    if hide_enclosed_caves && (rules.hide || rules.fill) {
        return Err("duplicate cave option".into());
    }
    rules.hide |= hide_enclosed_caves;
    rules.validate_target(false)?;
    Ok(Config {
        input: args[1].clone().into(),
        out,
        bounds: Bounds {
            xmin,
            zmin,
            xmax,
            zmax,
        },
        mode: mode.unwrap_or(Mode::Greedy),
        local_origin,
        rules,
        y_range,
        budget: budget.unwrap_or(128 * 1024 * 1024),
    })
}

// Keep at most five decoded chunks (target and four face neighbours). Reuse survivors
// when moving one chunk east. The halo never reads a chunk outside the crop.
type Window = BTreeMap<(i32, i32), Option<Chunk>>;
const CROSS: [(i32, i32); 5] = [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)];
struct Stats {
    chunks: u64,
    sections: u64,
    loads: u64,
    peak_decoded_bytes: usize,
    read: Duration,
}
fn refresh(
    win: &mut Window,
    region: &Path,
    b: Bounds,
    cx: i32,
    cz: i32,
    budget: usize,
    stats: &mut Stats,
) -> Result<()> {
    win.retain(|&(x, z), _| (x - cx).abs() + (z - cz).abs() <= 1);
    let mut bytes = win
        .values()
        .flatten()
        .map(Chunk::retained_bytes)
        .sum::<usize>();
    for (dx, dz) in CROSS {
        let (x, z) = (cx + dx, cz + dz);
        if !b.contains(x, z) || win.contains_key(&(x, z)) {
            continue;
        }
        let start = Instant::now();
        let chunk = world::read_chunk(region, x, z)
            .map_err(|e| format!("reading chunk ({x}, {z}): {e}"))?;
        stats.read += start.elapsed();
        stats.loads += 1;
        if let Some(ch) = &chunk {
            bytes = bytes
                .checked_add(ch.retained_bytes())
                .ok_or("decoded memory estimate overflow")?;
        }
        if bytes > budget {
            return Err(format!("decoded chunk window needs at least {bytes} bytes, above retention budget {budget}; reduce selection width or increase --memory-mib").into());
        }
        stats.peak_decoded_bytes = stats.peak_decoded_bytes.max(bytes);
        win.insert((x, z), chunk);
    }
    Ok(())
}

#[derive(Default)]
struct Materials {
    names: HashMap<String, Block>,
    name_bytes: usize,
    by_id: BTreeMap<u32, String>,
}
impl Materials {
    fn block(&mut self, name: &str) -> Result<Block> {
        if matches!(
            name,
            "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
        ) {
            return Ok(Block::Air);
        }
        if let Some(b) = self.names.get(name) {
            return Ok(*b);
        }
        if self.names.len() >= MAT_LIMIT
            || self.name_bytes.saturating_add(name.len()) > 4 * 1024 * 1024
        {
            return Err("material table limit reached".into());
        }
        // Stable key across scans and export modes. An actual collision is an error,
        // never a silent material merge. This is a label, not a security primitive.
        let id = name.bytes().fold(2_166_136_261u32, |h, b| {
            (h ^ u32::from(b)).wrapping_mul(16_777_619)
        });
        if id == CAVE_OCCLUDER {
            return Err("material id reserved by the cave classifier".into());
        }
        if let Some(old) = self.by_id.get(&id) {
            return Err(format!("material ID collision: {old:?} and {name:?}").into());
        }
        let b = if non_occluding(name) {
            Block::Transparent(id)
        } else {
            Block::Opaque(id)
        };
        self.name_bytes += name.len();
        self.by_id.insert(id, name.to_owned());
        self.names.insert(name.to_owned(), b);
        Ok(b)
    }
}
fn non_occluding(id: &str) -> bool {
    let Some(s) = id.strip_prefix("minecraft:") else {
        return true;
    };
    matches!(
        s,
        "glass"
            | "glass_pane"
            | "tinted_glass"
            | "water"
            | "lava"
            | "ice"
            | "slime_block"
            | "honey_block"
            | "torch"
            | "rail"
    ) || [
        "_glass",
        "_glass_pane",
        "_leaves",
        "_stairs",
        "_slab",
        "_fence",
        "_door",
        "_trapdoor",
        "_torch",
        "_rail",
        "_pane",
    ]
    .iter()
    .any(|e| s.ends_with(e))
}

const PAD: usize = 18;
fn pad_idx(x: i32, y: i32, z: i32) -> usize {
    (((z + 1) as usize * PAD + (y + 1) as usize) * PAD) + (x + 1) as usize
}
fn padded(
    blocks: &mut [Block],
    mat: &mut Materials,
    win: &Window,
    cx: i32,
    by: i32,
    cz: i32,
    filters: (&Config, Option<&Mask>),
) -> Result<()> {
    let (cfg, caves) = filters;
    let y_range = cfg.y_range;
    let rules = &cfg.rules;
    blocks.fill(Block::Air);
    for z in -1i32..=16 {
        for x in -1i32..=16 {
            let k = (cx + x.div_euclid(16), cz + z.div_euclid(16));
            let Some(chunk) = win.get(&k).and_then(Option::as_ref) else {
                continue;
            };
            let (lx, lz) = (x.rem_euclid(16) as u8, z.rem_euclid(16) as u8);
            for y in -1..=16 {
                if y_range.is_some_and(|(lo, hi)| !(lo..=hi).contains(&(by + y))) {
                    continue;
                }
                let point = [cx * 16 + x, by + y, cz * 16 + z];
                let excluded = rules.excluded(point);
                if excluded && rules.air {
                    continue;
                }
                let name = chunk.block_name(lx, by + y, lz);
                let closed = caves.is_some_and(|mask| mask.at(point) == Cell::ClosedAir);
                let b = if closed && rules.fill {
                    mat.block("minecraft:stone")?
                } else if closed && rules.hide {
                    Block::Opaque(CAVE_OCCLUDER)
                } else if !rules.keeps(name) {
                    continue;
                } else {
                    mat.block(name)?
                };
                blocks[pad_idx(x, y, z)] = if excluded {
                    match b {
                        Block::Opaque(_) => Block::Opaque(CAVE_OCCLUDER),
                        _ => Block::Air,
                    }
                } else {
                    b
                };
            }
        }
    }
    Ok(())
}

// The temporary OBJ is a newly-created sibling. Publish by hard link so an
// existing target cannot be overwritten even if another exporter wins a race.
struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn stage(out: &Path) -> Result<(Temp, File)> {
    if fs::symlink_metadata(out).is_ok() {
        return Err(format!("output already exists: {}", out.display()).into());
    }
    let parent = out.parent().unwrap_or_else(|| Path::new("."));
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    for suffix in 0..32 {
        let p = parent.join(format!(
            ".geonexis-{}-{stamp}-{suffix}.part",
            std::process::id()
        ));
        match OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(f) => return Ok((Temp(p), f)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err("could not create a unique temporary output".into())
}

// Linux VmHWM describes this executable, unlike a launcher's lifetime high-water mark.
// Unavailable on other platforms or without procfs; absence must not prevent export.
fn process_high_water_bytes() -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        let status = fs::read_to_string("/proc/self/status").ok()?;
        let mut fields = status
            .lines()
            .find_map(|s| s.strip_prefix("VmHWM:"))?
            .split_whitespace();
        let kib = fields.next()?.parse::<u64>().ok()?;
        if fields.next()? != "kB" {
            return None;
        }
        kib.checked_mul(1024)
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

fn run(cfg: Config) -> Result<()> {
    let started = Instant::now();
    let region = world::region_dir(&cfg.input)?;
    let cave_mask = if cfg.rules.hide || cfg.rules.fill {
        Some(Mask::filtered(
            &region,
            [
                cfg.bounds.xmin,
                cfg.bounds.zmin,
                cfg.bounds.xmax,
                cfg.bounds.zmax,
            ],
            &cfg.rules,
        )?)
    } else {
        None
    };
    let (temp, file) = stage(&cfg.out)?;
    let mut writer = ObjWriter::new(BufWriter::new(file))?;
    let (anchor_x, anchor_z) = if cfg.local_origin {
        (cfg.bounds.xmin * 16, cfg.bounds.zmin * 16)
    } else {
        (0, 0)
    };
    let mut win = Window::new();
    let mut materials = Materials::default();
    let mut blocks = vec![Block::Air; PAD * PAD * PAD];
    let mut s = Stats {
        chunks: 0,
        sections: 0,
        loads: 0,
        peak_decoded_bytes: 0,
        read: Duration::ZERO,
    };
    for cz in cfg.bounds.zmin..=cfg.bounds.zmax {
        for cx in cfg.bounds.xmin..=cfg.bounds.xmax {
            refresh(&mut win, &region, cfg.bounds, cx, cz, cfg.budget, &mut s)?;
            let Some(ch) = win.get(&(cx, cz)).and_then(Option::as_ref) else {
                continue;
            };
            s.chunks += 1;
            for sy in ch.export_sections(cfg.rules.fill) {
                let by = sy.checked_mul(16).ok_or("section Y out of range")?;
                if cfg.y_range.is_some_and(|(lo, hi)| by + 15 < lo || by > hi) {
                    continue;
                }
                padded(
                    &mut blocks,
                    &mut materials,
                    &win,
                    cx,
                    by,
                    cz,
                    (&cfg, cave_mask.as_ref()),
                )?;
                let mut result = Ok(());
                mesh_section(
                    cfg.mode,
                    |x, y, z| blocks[pad_idx(x, y, z)],
                    |q| {
                        if result.is_ok() && q.material != CAVE_OCCLUDER {
                            result = writer.quad(&q, [cx * 16 - anchor_x, by, cz * 16 - anchor_z]);
                        }
                    },
                );
                result?;
                s.sections += 1;
            }
        }
    }
    if s.chunks == 0 {
        return Err("selection contains no stored chunks; no OBJ published".into());
    }
    let quads = writer.quad_count();
    let mut buffer = writer.finish()?;
    if cfg.rules.fill {
        writeln!(buffer, "# geonexis:fill-enclosed-caves stone")?;
    }
    if cfg.rules.hide {
        writeln!(buffer, "# geonexis:hide-enclosed-caves")?;
    }
    if let Some((lo, hi)) = cfg.y_range {
        writeln!(buffer, "# geonexis:vertical-range {lo} {hi}")?;
    }
    if cfg.local_origin {
        writeln!(buffer, "# geonexis:world-origin {anchor_x} 0 {anchor_z}")?;
    }
    for (id, name) in &materials.by_id {
        writeln!(buffer, "# geonexis:material-map {id} {name:?}")?;
    }
    buffer.flush()?;
    buffer.get_ref().sync_all()?;
    let bytes = buffer.get_ref().metadata()?.len();
    drop(buffer);
    fs::hard_link(&temp.0, &cfg.out).map_err(|e| {
        format!(
            "could not publish {} without overwriting (hard links required): {e}",
            cfg.out.display()
        )
    })?;
    println!(
        r#"{{"chunks":{},"sections":{},"chunk_reads":{},"quads":{},"triangles":{},"materials":{},"bytes":{},"retained_chunk_peak_estimate_bytes":{},"process_vm_hwm_bytes":{},"read_us":{},"total_us":{}}}"#,
        s.chunks,
        s.sections,
        s.loads,
        quads,
        quads * 2,
        materials.by_id.len(),
        bytes,
        s.peak_decoded_bytes,
        process_high_water_bytes().map_or_else(|| "null".to_owned(), |n| n.to_string()),
        s.read.as_micros(),
        started.elapsed().as_micros()
    );
    Ok(())
}
fn main() {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.is_empty() || (args.len() == 1 && (args[0] == "--help" || args[0] == "-h")) {
        println!("{HELP}");
        return;
    }
    let result = if args[0] == "world-info" {
        animatic_studio_engine::inventory::run(&args)
    } else if args[0] == "entities" {
        world::entities::run(&args)
    } else if args[0] == "map-tile" {
        animatic_studio_engine::terrain::run(&args)
    } else if args[0] == "preview" {
        animatic_studio_engine::preview::run(&args)
    } else if args[0] == "compact" {
        animatic_studio_engine::blocks::compact::run(&args)
    } else if args[0] == "blocks" {
        animatic_studio_engine::blocks::run(&args)
    } else {
        parse(&args).and_then(run)
    };
    if let Err(e) = result {
        if args[0] == "compact"
            && e.downcast_ref::<io::Error>()
                .is_some_and(|err| err.kind() == io::ErrorKind::StorageFull)
        {
            eprintln!("GX_STORAGE_FULL");
        }
        eprintln!("animatic-studio-engine: {e}");
        std::process::exit(1);
    }
}
