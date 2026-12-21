use super::*;
use crate::welt::paths;
use std::time::UNIX_EPOCH;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let parent = fs::canonicalize(std::env::temp_dir()).unwrap();
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = parent.join(format!("geonexis-welt-test-{}-{time}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if fs::canonicalize(&self.0).is_ok_and(|actual| actual == self.0) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
}

const LEVEL_26_1: &[u8] = &[
    31, 139, 8, 0, 0, 0, 0, 0, 0, 10, 227, 98, 96, 224, 98, 96, 113, 73, 44, 73, 100, 102, 224, 6,
    81, 97, 169, 69, 197, 153, 249, 121, 12, 12, 66, 155, 24, 24, 0, 13, 196, 107, 246, 30, 0, 0,
    0,
];

fn write_region(path: &Path, slots: &[(i32, i32, i32)]) {
    let mut bytes = vec![0_u8; 8192];
    for (i, &(x, z, version)) in slots.iter().enumerate() {
        let sector = 2 + i;
        let slot = (x.rem_euclid(32) + 32 * z.rem_euclid(32)) as usize;
        bytes[slot * 4..slot * 4 + 4].copy_from_slice(&((sector as u32) << 8 | 1).to_be_bytes());
        let mut chunk = vec![10, 0, 0];
        for (field, value) in [("DataVersion", version), ("xPos", x), ("zPos", z)] {
            chunk.push(3);
            chunk.extend((field.len() as u16).to_be_bytes());
            chunk.extend(field.bytes());
            chunk.extend(value.to_be_bytes());
        }
        chunk.extend(b"\x09\x00\x08sections\x0a\x00\x00\x00\x00\x00");
        bytes.extend(((chunk.len() + 1) as u32).to_be_bytes());
        bytes.push(3);
        bytes.extend(chunk);
        bytes.resize((sector + 1) * 4096, 0);
    }
    fs::write(path, bytes).unwrap();
}

#[test]
fn welt_selection_aligns_negative_chunks_and_bounds_work() {
    let selection = Selection::new([-3, 0, 2, 1], false).unwrap();
    assert_eq!(selection.tiles, [-1, 0, 0, 0]);
    assert_eq!(selection.chunks, [-8, 0, 7, 7]);
    assert_eq!(selection.crop, [-3, 0, 2, 1]);
    assert_eq!(
        Selection::new(selection.crop, true).unwrap().tiles,
        [-2, -1, 1, 1]
    );
    assert!(Selection::new([2, 0, -3, 1], false).is_err());
    assert!(Selection::new([0, 0, 511, 2], false).is_err());
    assert!(Selection::new([CHUNK_MIN, 0, CHUNK_MIN, 0], true).is_err());
}

#[test]
fn welt_snapshot_accepts_complete_cross_zero_tiles_only() {
    let temp = Scratch::new();
    let stage = &temp.0;
    let world = stage.join("snapshot");
    let region = world.join("dimensions/minecraft/overworld/region");
    fs::create_dir_all(&region).unwrap();
    fs::write(world.join("level.dat"), LEVEL_26_1).unwrap();
    let left = region.join("r.-1.0.mca");
    let right = region.join("r.0.0.mca");
    let left_chunks: Vec<_> = (0..8)
        .flat_map(|z| (-8..0).map(move |x| (x, z, 4786)))
        .collect();
    let mut right_chunks: Vec<_> = (0..8)
        .flat_map(|z| (0..8).map(move |x| (x, z, 4786)))
        .collect();
    write_region(&left, &left_chunks);
    write_region(&right, &right_chunks);
    let selection = Selection::new([-8, 0, 7, 7], false).unwrap();
    let cancel = AtomicBool::new(false);
    let stamped = inspect_files(&region, &world.join("level.dat"), selection.chunks).unwrap();
    assert_eq!(
        validate(stage, selection, &cancel).unwrap(),
        (
            world.clone(),
            Versions {
                level: 4786,
                chunks: 4786
            }
        )
    );
    assert_eq!(
        inspect_files(&region, &world.join("level.dat"), selection.chunks).unwrap(),
        stamped
    );
    cancel.store(true, Ordering::Relaxed);
    assert!(
        validate(stage, selection, &cancel)
            .unwrap_err()
            .contains("annulée")
    );
    cancel.store(false, Ordering::Relaxed);
    fs::create_dir(stage.join("unrelated")).unwrap();
    assert!(
        validate(stage, selection, &cancel)
            .unwrap_err()
            .contains("exactement un")
    );
    fs::remove_dir(stage.join("unrelated")).unwrap();
    assert!(validate(stage, selection, &cancel).is_ok());
    write_region(&right, &right_chunks[..63]);
    assert!(
        validate(stage, selection, &cancel)
            .unwrap_err()
            .contains("(7, 7) manquant")
    );
    right_chunks[63].2 = 5023;
    write_region(&right, &right_chunks);
    assert!(
        validate(stage, selection, &cancel)
            .unwrap_err()
            .contains("incohérente")
    );
    right_chunks[63].2 = 4786;
    right_chunks.push((8, 7, 4786));
    write_region(&right, &right_chunks);
    assert!(
        validate(stage, selection, &cancel)
            .unwrap_err()
            .contains("hors tuiles")
    );
}

#[test]
fn welt_association_and_staging_do_not_touch_sources() {
    let temp = Scratch::new();
    let project = temp.0.join("project");
    fs::create_dir(&project).unwrap();
    let world = temp.0.join("edit.world");
    fs::write(&world, b"editable").unwrap();
    assert_eq!(paths::association(&project, "cliff").unwrap(), None);
    assert_eq!(paths::associate(&project, "cliff", &world).unwrap(), world);
    let other_world = temp.0.join("other.world");
    fs::write(&other_world, b"editable sequel").unwrap();
    assert_eq!(
        paths::associate(&project, "lake", &other_world).unwrap(),
        other_world
    );
    assert_eq!(
        paths::association(&project, "cliff").unwrap(),
        Some(world.clone())
    );
    assert_eq!(
        paths::association(&project, "lake").unwrap(),
        Some(other_world.clone())
    );
    let first = paths::prepare(&project, &other_world).unwrap();
    fs::write(first.join("existing"), b"keep").unwrap();
    let second = paths::prepare(&project, &other_world).unwrap();
    assert_ne!(first, second);
    assert_eq!(second.parent(), Some(project.as_path()));
    assert!(second.read_dir().unwrap().next().is_none());
    assert_eq!(fs::read(first.join("existing")).unwrap(), b"keep");
    fs::write(project.join("level.dat"), b"save marker").unwrap();
    assert!(paths::prepare(&project, &world).is_err());
    assert_eq!(fs::read(world).unwrap(), b"editable");
    assert_eq!(fs::read(other_world).unwrap(), b"editable sequel");
}

#[test]
#[ignore = "requires a trusted local WorldPainter .world exported as two adjacent tile selections"]
fn real_welt_tiles_validate_together_and_separately() {
    let source = PathBuf::from(std::env::var_os("GX_WELT_EXPORT").unwrap());
    let root = fs::canonicalize(source).unwrap();
    let coords: Vec<i32> = fs::read_to_string(root.join("tiles.txt"))
        .unwrap()
        .split_whitespace()
        .skip(1)
        .map(|s| s.parse().unwrap())
        .collect();
    let [x, z, right, same_z]: [i32; 4] = coords.as_slice().try_into().unwrap();
    assert_eq!(x + 1, right);
    assert_eq!(z, same_z);
    let whole = Selection::new([x * 8, z * 8, right * 8 + 7, z * 8 + 7], false).unwrap();
    let token = AtomicBool::new(false);
    let (joint, version) = validate(&root.join("joint"), whole, &token).unwrap();
    let mut cases = 0;
    for (name, tx, sx) in [("ouest", x, right * 128 - 1), ("est", right, right * 128)] {
        let sel = Selection::new([tx * 8, z * 8, tx * 8 + 7, z * 8 + 7], false).unwrap();
        let (apart, separate_version) = validate(&root.join(name), sel, &token).unwrap();
        assert_eq!(separate_version, version);
        for sz in [z * 128 + 7, z * 128 + 63, z * 128 + 114] {
            let measures = |path: &Path| {
                let c = animatic_studio_engine::world::read_chunk_with_biomes(
                    path,
                    sx.div_euclid(16),
                    sz.div_euclid(16),
                )
                .unwrap()
                .unwrap();
                let lx = sx.rem_euclid(16) as u8;
                let lz = sz.rem_euclid(16) as u8;
                (-64..320)
                    .map(|y| {
                        (
                            c.block_name(lx, y, lz).to_owned(),
                            c.biome_at(lx, y, lz).map(str::to_owned),
                        )
                    })
                    .collect::<Vec<_>>()
            };
            assert_eq!(measures(&joint), measures(&apart), "Seam X{sx} Z{sz}");
            cases += 1;
        }
    }
    token.store(true, Ordering::Relaxed);
    assert!(validate(&root.join("joint"), whole, &token).is_err());
    println!("GX_WELT_TILE_PASS {coords:?} {version:?} {cases}");
}
