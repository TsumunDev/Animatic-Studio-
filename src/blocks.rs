//! Streaming Blender fidelity input: one record per stored non-air block state.
//! X/Z are local to the selected minimum chunk; Y remains the world's elevation.
use crate::world::{self, BlockState, Chunk};
use crate::{
    caves::{Cell, Mask},
    rules::Rules,
};
use std::collections::{btree_map::Entry, BTreeMap};
use std::error::Error;
use std::ffi::OsString;
use std::io::{self, BufWriter, Write};
use std::path::Path;

pub mod compact;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const HELP: &str =
    "Usage: animatic-studio-engine blocks <world-or-region-dir> <min-cx> <min-cz> <max-cx> <max-cz> [--vanilla-cull] [--y-range=MIN,MAX] [--xz-range=X0,Z0,X1,Z1] (max 64 chunks)";
const MAX_CHUNKS: i64 = 64;
const MIN_Y: i32 = -2048;
const MAX_Y: i32 = 2047;
const NO_CULL: u8 = 0b111111;
// This order is part of the interchange format.
const DIRECTIONS: [[i32; 3]; 6] = [
    [-1, 0, 0],
    [1, 0, 0],
    [0, -1, 0],
    [0, 1, 0],
    [0, 0, -1],
    [0, 0, 1],
];
const CROSS: [(i32, i32); 5] = [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)];
const AIR: &str = "minecraft:air";

struct Selection {
    rules: Rules,
    x0: i32,
    z0: i32,
    x1: i32,
    z1: i32,
    y0: i32,
    y1: i32,
    vanilla_cull: bool,
    protected: Option<std::collections::BTreeSet<String>>,
    block_bounds: [i32; 4],
}
impl Selection {
    fn parse(args: &[OsString]) -> Result<Self> {
        if !(6..=11).contains(&args.len()) || (args[0] != "blocks" && args[0] != "compact") {
            return Err(HELP.into());
        }
        let mut vanilla_cull = false;
        let mut protected = None;
        let mut y_range = None;
        let mut crop = None;
        let mut rules = None;
        for arg in &args[6..] {
            let flag = arg.to_str().ok_or("blocks option is not text")?;
            if flag == "--vanilla-cull" && !vanilla_cull {
                vanilla_cull = true;
            } else if let Some(raw) = flag.strip_prefix("--protected-states=") {
                if protected.is_some() || raw.len() > 4096 || raw.split(',').count() > 128 {
                    return Err(HELP.into());
                }
                let mut ids = std::collections::BTreeSet::new();
                for name in raw.split(',') {
                    if name.is_empty()
                        || !name
                            .bytes()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
                    {
                        return Err(HELP.into());
                    }
                    ids.insert(format!("minecraft:{name}"));
                }
                protected = Some(ids);
                vanilla_cull = true;
            } else if let Some(raw) = flag.strip_prefix("--rules=") {
                if rules.is_some() {
                    return Err(HELP.into());
                }
                rules = Some(Rules::parse(raw)?);
            } else if let Some(raw) = flag.strip_prefix("--xz-range=") {
                if crop.is_some() {
                    return Err(HELP.into());
                }
                let mut values = raw.split(',');
                let mut coords = [0i32; 4];
                for v in &mut coords {
                    *v = values
                        .next()
                        .and_then(|n| n.parse::<i32>().ok())
                        .filter(|n| (-30_000_000..30_000_000).contains(n))
                        .ok_or(HELP)?;
                }
                if values.next().is_some() || coords[0] > coords[2] || coords[1] > coords[3] {
                    return Err(HELP.into());
                }
                crop = Some(coords);
            } else if let Some(pair) = flag.strip_prefix("--y-range=") {
                if y_range.is_some() {
                    return Err("blocks --y-range may only be set once".into());
                }
                let (low, high) = pair
                    .split_once(',')
                    .ok_or("blocks --y-range expects MIN,MAX")?;
                let (low, high): (i32, i32) = (
                    low.parse()
                        .map_err(|_| "blocks --y-range expects signed block elevations")?,
                    high.parse()
                        .map_err(|_| "blocks --y-range expects signed block elevations")?,
                );
                if low < MIN_Y || high > MAX_Y || low > high {
                    return Err("blocks --y-range requires -2048 <= MIN <= MAX <= 2047".into());
                }
                y_range = Some((low, high));
            } else {
                return Err(format!("unknown or repeated blocks option: {flag}").into());
            }
        }
        let (y0, y1) = y_range.unwrap_or((MIN_Y, MAX_Y));
        let mut coords = [0; 4];
        for (i, arg) in args[2..6].iter().enumerate() {
            coords[i] = arg
                .to_str()
                .and_then(|s| s.parse::<i32>().ok())
                .ok_or("blocks coordinates must be signed integer chunk indices")?;
            if !(-1_875_000..1_875_000).contains(&coords[i]) {
                return Err("blocks chunk coordinate outside Java world bounds".into());
            }
        }
        let [x0, z0, x1, z1] = coords;
        if x1 < x0 || z1 < z0 {
            return Err("blocks selection inverted: min must not exceed max".into());
        }
        let area = i64::from(x1 - x0 + 1) * i64::from(z1 - z0 + 1);
        if args[0] == "compact" {
            if area > compact::MAX_CHUNKS as i64 {
                return Err("Maximum de 6 144 chunks par scène compacte. Utilise les secteurs pour une sélection plus grande.".into());
            }
        } else if area > MAX_CHUNKS {
            return Err("blocks selection exceeds 64 chunks".into());
        }
        let block_bounds = crop.unwrap_or([x0 * 16, z0 * 16, x1 * 16 + 15, z1 * 16 + 15]);
        let [a, b, c, d] = block_bounds.map(|v| v.div_euclid(16));
        if x0 < a || z0 < b || x1 > c || z1 > d {
            return Err("blocks selection contains chunks outside the requested X/Z range".into());
        }
        let rules = rules.unwrap_or_default();
        vanilla_cull &= !rules.keep_faces;
        Ok(Self {
            rules,
            protected,
            block_bounds,
            x0,
            z0,
            x1,
            z1,
            y0,
            y1,
            vanilla_cull,
        })
    }
    fn opaque(&self, id: &str) -> bool {
        vanilla_full_opaque(id) && self.protected.as_ref().is_none_or(|set| !set.contains(id))
    }
    fn inside(&self, x: i32, z: i32) -> bool {
        let [lx, lz, hx, hz] = self.block_bounds;
        (lx..=hx).contains(&x) && (lz..=hz).contains(&z)
    }
    fn contains(&self, cx: i32, cz: i32) -> bool {
        (self.x0..=self.x1).contains(&cx) && (self.z0..=self.z1).contains(&cz)
    }
}

fn is_air(id: &str) -> bool {
    matches!(id, AIR | "minecraft:cave_air" | "minecraft:void_air")
}

// Deliberately small allowlist. No suffix guesses, transparency, non-cubes, or
// custom blocks. Only use when the downstream renderer selects vanilla models.
fn vanilla_full_opaque(id: &str) -> bool {
    matches!(
        id,
        "minecraft:stone"
            | "minecraft:cobblestone"
            | "minecraft:mossy_cobblestone"
            | "minecraft:dirt"
            | "minecraft:coarse_dirt"
            | "minecraft:rooted_dirt"
            | "minecraft:grass_block"
            | "minecraft:podzol"
            | "minecraft:mycelium"
            | "minecraft:andesite"
            | "minecraft:granite"
            | "minecraft:diorite"
            | "minecraft:polished_andesite"
            | "minecraft:polished_granite"
            | "minecraft:polished_diorite"
            | "minecraft:deepslate"
            | "minecraft:cobbled_deepslate"
            | "minecraft:polished_deepslate"
            | "minecraft:obsidian"
            | "minecraft:crying_obsidian"
            | "minecraft:bedrock"
            | "minecraft:sand"
            | "minecraft:red_sand"
            | "minecraft:gravel"
            | "minecraft:tuff"
            | "minecraft:calcite"
            | "minecraft:netherrack"
            | "minecraft:end_stone"
            | "minecraft:stone_bricks"
    )
}

fn faces(mut neighbor_is_opaque: impl FnMut([i32; 3]) -> bool) -> u8 {
    DIRECTIONS
        .into_iter()
        .enumerate()
        .fold(0, |mask, (i, offset)| {
            mask | (u8::from(!neighbor_is_opaque(offset)) << i)
        })
}

type Window = BTreeMap<(i32, i32), Option<Chunk>>;
fn refresh(window: &mut Window, region: &Path, b: &Selection, cx: i32, cz: i32) -> Result<()> {
    window.retain(|&(x, z), _| {
        let distance = (x - cx).abs() + (z - cz).abs();
        distance <= i32::from(b.vanilla_cull)
    });
    let count = if b.vanilla_cull { CROSS.len() } else { 1 };
    for (dx, dz) in CROSS.into_iter().take(count) {
        let (x, z) = (cx + dx, cz + dz);
        if !b.contains(x, z) {
            continue;
        }
        if let Entry::Vacant(slot) = window.entry((x, z)) {
            slot.insert(world::read_chunk(region, x, z)?);
        }
    }
    Ok(())
}

fn neighbor_id(window: &Window, cx: i32, cz: i32, x: i32, y: i32, z: i32) -> &str {
    window
        .get(&(cx + x.div_euclid(16), cz + z.div_euclid(16)))
        .and_then(Option::as_ref)
        .map_or(AIR, |chunk| {
            chunk.block_name(x.rem_euclid(16) as u8, y, z.rem_euclid(16) as u8)
        })
}

// Write UTF-8 bytes directly except for escapes mandated by JSON.
fn json_string(out: &mut impl Write, value: &str) -> io::Result<()> {
    out.write_all(b"\"")?;
    let mut start = 0;
    for (i, byte) in value.bytes().enumerate() {
        if byte == b'"' || byte == b'\\' || byte <= 0x1F {
            out.write_all(&value.as_bytes()[start..i])?;
            match byte {
                b'"' => out.write_all(b"\\\"")?,
                b'\\' => out.write_all(b"\\\\")?,
                control => write!(out, "\\u{control:04x}")?,
            }
            start = i + 1;
        }
    }
    out.write_all(&value.as_bytes()[start..])?;
    out.write_all(b"\"")
}

fn record(
    out: &mut impl Write,
    state: &BlockState,
    x: i32,
    y: i32,
    z: i32,
    faces: u8,
    separate: bool,
) -> io::Result<()> {
    write!(out, r#"{{"type":"block","x":{x},"y":{y},"z":{z},"id":"#)?;
    json_string(out, &state.id)?;
    out.write_all(br#","p":{"#)?;
    for (i, (key, value)) in state.properties.iter().enumerate() {
        if i != 0 {
            out.write_all(b",")?;
        }
        json_string(out, key)?;
        out.write_all(b":")?;
        json_string(out, value)?;
    }
    out.write_all(b"}")?;
    crate::special::append(out, state)?;
    if separate {
        out.write_all(br#","individual":true"#)?;
    }
    writeln!(out, r#","faces":{faces}}}"#)
}

fn stream(path: &Path, b: Selection, mut out: impl Write) -> Result<()> {
    let region = world::region_dir(path)?;
    writeln!(
        out,
        r#"{{"type":"header","origin_xz":[{},{}]}}"#,
        b.x0 * 16,
        b.z0 * 16
    )?;
    let rules = &b.rules;
    let caves = if rules.hide || rules.fill {
        Some(Mask::filtered(&region, [b.x0, b.z0, b.x1, b.z1], rules)?)
    } else {
        None
    };
    let closed = |p| {
        caves
            .as_ref()
            .is_some_and(|mask| mask.at(p) == Cell::ClosedAir)
    };
    let stone = BlockState {
        id: "minecraft:stone".to_string(),
        properties: Vec::new(),
    };
    let mut win = Window::new();
    let mut blocks = 0u64;
    for cz in b.z0..=b.z1 {
        for cx in b.x0..=b.x1 {
            refresh(&mut win, &region, &b, cx, cz)?;
            let Some(ch) = win.get(&(cx, cz)).and_then(Option::as_ref) else {
                continue;
            };
            for section in ch.export_sections(rules.fill) {
                for y in (section * 16).max(b.y0)..=(section * 16 + 15).min(b.y1) {
                    for z in 0i32..16 {
                        for x in 0i32..16 {
                            let (wx, wz) = (cx * 16 + x, cz * 16 + z);
                            if !b.inside(wx, wz) {
                                continue;
                            }
                            let p = [wx, y, wz];
                            if rules.excluded(p) {
                                continue;
                            }
                            let state = if rules.fill && closed(p) {
                                &stone
                            } else if let Some(state) = ch.block_state(x as u8, y, z as u8) {
                                state
                            } else {
                                continue;
                            };
                            if is_air(&state.id) || !rules.keeps(&state.id) {
                                continue;
                            }
                            let individual = rules.separates(&state.id);
                            // With overlays, optimise only between two proven unchanged cubes.
                            let cull =
                                b.vanilla_cull && (b.protected.is_none() || b.opaque(&state.id));
                            let mask = if !individual && (cull || rules.hide) {
                                faces(|[dx, dy, dz]| {
                                    let pos = [wx + dx, y + dy, wz + dz];
                                    if !(b.y0..=b.y1).contains(&pos[1])
                                        || !b.inside(pos[0], pos[2])
                                        || (rules.air && rules.excluded(pos))
                                    {
                                        return false;
                                    }
                                    if closed(pos) {
                                        return rules.hide
                                            || cull
                                                && b.opaque("minecraft:stone")
                                                && !rules.separates("minecraft:stone");
                                    }
                                    if !cull {
                                        return false;
                                    }
                                    let id = neighbor_id(&win, cx, cz, x + dx, y + dy, z + dz);
                                    b.opaque(id) && rules.keeps(id) && !rules.separates(id)
                                })
                            } else {
                                NO_CULL
                            };
                            if mask == 0 && cull && b.opaque(&state.id) {
                                continue;
                            }
                            record(
                                &mut out,
                                state,
                                (cx - b.x0) * 16 + x,
                                y,
                                (cz - b.z0) * 16 + z,
                                mask,
                                individual,
                            )?;
                            blocks += 1;
                        }
                    }
                }
            }
        }
    }
    writeln!(out, r#"{{"type":"end","blocks":{blocks}}}"#)?;
    out.flush()?;
    Ok(())
}

pub fn run(args: &[OsString]) -> Result<()> {
    let b = Selection::parse(args)?;
    stream(
        Path::new(&args[1]),
        b,
        BufWriter::with_capacity(64 * 1024, io::stdout().lock()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        sync::atomic::{AtomicU64, Ordering},
    };
    static NEXT: AtomicU64 = AtomicU64::new(0);

    fn parse(parts: &[&str]) -> Result<Selection> {
        Selection::parse(&parts.iter().map(OsString::from).collect::<Vec<_>>())
    }

    #[test]
    fn overlays_never_occlude_with_changed_states() {
        let b = parse(&[
            "blocks",
            "world",
            "0",
            "0",
            "1",
            "1",
            "--protected-states=stone,grass_block",
        ])
        .unwrap();
        assert!(b.vanilla_cull && b.opaque("minecraft:dirt"));
        assert!(!b.opaque("minecraft:stone") && !b.opaque("minecraft:grass_block"));
        assert!(
            !parse(&[
                "blocks",
                "world",
                "0",
                "0",
                "1",
                "1",
                "--vanilla-cull",
                "--rules=keep_faces"
            ])
            .unwrap()
            .vanilla_cull
        );
        assert!(parse(&[
            "blocks",
            "world",
            "0",
            "0",
            "1",
            "1",
            "--protected-states=;"
        ])
        .is_err());
    }

    #[test]
    fn restricts_chunk_area_but_accepts_inclusive_negative_bounds() {
        let b = parse(&["blocks", "world", "-4", "-4", "3", "3"]).unwrap();
        assert!(b.contains(-4, -4));
        assert!(b.contains(3, 3));
        assert!(!b.vanilla_cull);
        assert!(parse(&["blocks", "world", "-4", "-4", "4", "3"]).is_err());
        assert!(parse(&["blocks", "world", "3", "-4", "-4", "3"]).is_err());
        assert!(parse(&["blocks", "world", "-1875001", "-4", "-1875001", "-4"]).is_err());
        assert!(parse(&["blocks", "world", "0", "0", "0", "0", "--custom"]).is_err());
        assert!(
            parse(&["blocks", "world", "0", "0", "0", "0", "--vanilla-cull"])
                .unwrap()
                .vanilla_cull
        );
    }

    #[test]
    fn accepts_y_crop_in_either_flag_order_and_rejects_bad_bounds() {
        for options in [
            ["--y-range=-64,80", "--vanilla-cull"],
            ["--vanilla-cull", "--y-range=-64,80"],
        ] {
            let b = parse(&[
                "blocks", "world", "0", "0", "0", "0", options[0], options[1],
            ])
            .unwrap();
            assert_eq!((b.y0, b.y1, b.vanilla_cull), (-64, 80, true));
        }
        for invalid in [
            "--y-range=3,2",
            "--y-range=-2049,10",
            "--y-range=0,2048",
            "--y-range=0",
            "--y-range=0,1,2",
        ] {
            assert!(parse(&["blocks", "world", "0", "0", "0", "0", invalid]).is_err());
        }
        assert!(parse(&[
            "blocks",
            "world",
            "0",
            "0",
            "0",
            "0",
            "--y-range=0,0",
            "--y-range=0,1"
        ])
        .is_err());
    }

    #[test]
    fn exact_xz_cut_preserves_negative_edges_and_subtiles() {
        let b = parse(&[
            "blocks",
            "world",
            "-2",
            "-1",
            "0",
            "0",
            "--vanilla-cull",
            "--xz-range=-17,-1,1,1",
            "--y-range=-4,2",
        ])
        .unwrap();
        assert!(b.inside(-17, -1) && b.inside(1, 1));
        assert!(!b.inside(-18, 0) && !b.inside(1, -2) && !b.inside(2, 1));
        assert_eq!(faces(|[dx, _, dz]| b.inside(-17 + dx, -1 + dz)), 17);
        assert!(parse(&[
            "blocks",
            "world",
            "-1",
            "-1",
            "-1",
            "-1",
            "--xz-range=-17,-1,1,1"
        ])
        .is_ok());
        for arg in [
            "--xz-range=0,0,-1,3",
            "--xz-range=0,0,1,1",
            "--xz-range=-1,-1,30000000,3",
            "--xz-range=-1,-1,3",
        ] {
            assert!(parse(&["blocks", "world", "-1", "-1", "0", "0", arg]).is_err());
        }
    }
    #[test]
    fn verifies_mask_bit_order_and_conservative_list() {
        assert_eq!(faces(|_| false), 63);
        assert_eq!(faces(|_| true), 0);
        for (i, d) in DIRECTIONS.into_iter().enumerate() {
            assert_eq!(faces(|offset| offset != d), 1 << i);
        }
        assert!(vanilla_full_opaque("minecraft:stone"));
        for id in [
            "mod:stone",
            "minecraft:glass",
            "minecraft:oak_stairs",
            "minecraft:water",
            "minecraft:oak_leaves",
            "minecraft:snow",
        ] {
            assert!(!vanilla_full_opaque(id));
            assert!(!is_air(id));
        }
        assert!(is_air("minecraft:cave_air"));
        assert!(!is_air("mod:air"));
    }

    #[test]
    fn ndjson_escapes_properties_without_altering_state_values() {
        let mut out = vec![];
        let state = BlockState {
            id: "mod:test".to_string(),
            properties: vec![("k\"\\a".to_string(), "é\n\0".to_string())],
        };
        record(&mut out, &state, 0, -12, 2, 63, false).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            concat!(
                r#"{"type":"block","x":0,"y":-12,"z":2,"id":"mod:test","p":{"k\"\\a":"é\u000a\u0000"},"faces":63}"#,
                "\n"
            )
        );
    }

    #[test]
    fn negative_origin_and_empty_footer_in_readonly_stream() {
        let folder = std::env::temp_dir().join(format!(
            "geonexis-stream-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&folder).unwrap();
        fs::create_dir(folder.join("region")).unwrap();
        let b = parse(&["blocks", "world", "-2", "-3", "-2", "-3"]).unwrap();
        let mut out = vec![];
        let result = stream(&folder, b, &mut out);
        fs::remove_dir_all(&folder).unwrap();
        result.unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            concat!(
                r#"{"type":"header","origin_xz":[-32,-48]}"#,
                "\n",
                r#"{"type":"end","blocks":0}"#,
                "\n"
            )
        );
    }
}
