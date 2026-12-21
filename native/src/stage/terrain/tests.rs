use super::*;
use std::fs;

#[test]
fn crop_rejects_bad_frame_and_unsafe_origin_before_io() {
    assert!(Crop::new([0, 0, 20, 0], None, None, [0; 3]).is_err());
    assert!(Crop::new([i32::MIN, 0, i32::MAX, 0], None, None, [0; 3]).is_err());
    assert!(Crop::new([-1, 0, 0, 0], Some([-16, 0, 16, 15]), None, [0; 3]).is_err());
    assert!(Crop::new([0, 0, 0, 0], None, Some([4, -4]), [0; 3]).is_err());
    assert!(Crop::new([0, 0, 0, 0], None, None, [i32::MIN, 0, 0]).is_err());
    let cancel = AtomicBool::new(true);
    let message = build(
        Path::new("absent"),
        [0; 4],
        None,
        None,
        [0; 3],
        &MaterialColors::default(),
        &cancel,
    )
    .err()
    .unwrap();
    assert!(message.contains("annulé"));
}

#[test]
fn solid_voxels_share_hidden_chunk_interfaces_and_keep_signed_crop() {
    let region = RegionPair::new();
    let before = region.paths().map(|p| fs::read(p).unwrap());
    let crop = [-1, 0, 0, 0];
    let blocks = [-1, 0, 0, 0];
    let origin = [-17, -2, 11];
    let geometry = build(
        &region.0,
        crop,
        Some(blocks),
        Some([0, 0]),
        origin,
        &MaterialColors::default(),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(geometry.min, [16., 2., -11.]);
    assert_eq!(geometry.max, [18., 3., -10.]);
    assert_eq!(geometry.missing, 0);
    assert_eq!(before, region.paths().map(|p| fs::read(p).unwrap()));
    assert_eq!(geometry.vertices.len(), 40);
    assert_eq!(geometry.indices.len(), 60);
    assert!(
        geometry
            .vertices
            .as_chunks::<4>()
            .0
            .iter()
            .all(|face| face.iter().any(|v| v.position[0] != 17.))
    );
}

#[test]
#[ignore = "requires a closed Java terrain sample configured by GX_STAGE_WORLD"]
fn java_reference_crop_builds_bounded_mesh() {
    let region = std::env::var_os("GX_STAGE_WORLD").expect("reference terrain path");
    let region = Path::new(&region).join("region");
    let stamp = || {
        let mut files = fs::read_dir(&region)
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                let stat = entry.metadata().unwrap();
                (entry.file_name(), stat.len(), stat.modified().unwrap())
            })
            .collect::<Vec<_>>();
        files.sort();
        files
    };
    let before = stamp();
    let started = std::time::Instant::now();
    let mesh = build(
        &region,
        [175, -64, 187, -54],
        None,
        None,
        [2896, 85, -928],
        &MaterialColors::default(),
        &AtomicBool::new(false),
    )
    .unwrap();
    println!(
        "Stage 143 chunks / {} quads / {:?} to {:?} / {} missing / {:.2} s",
        mesh.vertices.len() / 4,
        mesh.min,
        mesh.max,
        mesh.missing,
        started.elapsed().as_secs_f64()
    );
    assert!(mesh.indices.len() >= 100_000);
    assert_eq!(mesh.missing, 0);
    assert_eq!(stamp(), before);
}

struct RegionPair(std::path::PathBuf);

impl RegionPair {
    fn new() -> Self {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let fixture =
            Self(std::env::temp_dir().join(format!("stage-crop-{}-{stamp}", std::process::id())));
        fs::create_dir(&fixture.0).unwrap();
        for (x, path) in [-1, 0].into_iter().zip(fixture.paths()) {
            fs::write(path, region_with_solid_chunk(x)).unwrap();
        }
        fixture
    }

    fn paths(&self) -> [std::path::PathBuf; 2] {
        [self.0.join("r.-1.0.mca"), self.0.join("r.0.0.mca")]
    }
}

impl Drop for RegionPair {
    fn drop(&mut self) {
        for p in self.paths() {
            let _ = fs::remove_file(p);
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn region_with_solid_chunk(x: i32) -> Vec<u8> {
    region_at(x, 0)
}

fn region_at(x: i32, z: i32) -> Vec<u8> {
    fn string(out: &mut Vec<u8>, text: &str) {
        out.extend_from_slice(&(text.len() as u16).to_be_bytes());
        out.extend_from_slice(text.as_bytes());
    }
    fn tag(out: &mut Vec<u8>, kind: u8, name: &str) {
        out.push(kind);
        string(out, name);
    }

    let mut nbt = Vec::new();
    tag(&mut nbt, 10, "");
    for (name, value) in [("xPos", x), ("zPos", z), ("DataVersion", 3953)] {
        tag(&mut nbt, 3, name);
        nbt.extend_from_slice(&value.to_be_bytes());
    }
    tag(&mut nbt, 9, "sections");
    nbt.extend_from_slice(&[10, 0, 0, 0, 1]);
    tag(&mut nbt, 1, "Y");
    nbt.push(0);
    tag(&mut nbt, 10, "block_states");
    tag(&mut nbt, 9, "palette");
    nbt.extend_from_slice(&[10, 0, 0, 0, 1]);
    tag(&mut nbt, 8, "Name");
    string(&mut nbt, "minecraft:stone");
    nbt.extend_from_slice(&[0, 0, 0, 0]);

    let mut bytes = vec![0; 3 * 4096];
    let index = 4 * (x.rem_euclid(32) + 32 * z.rem_euclid(32)) as usize;
    bytes[index..index + 4].copy_from_slice(&[0, 0, 2, 1]);
    bytes[8192..8196].copy_from_slice(&((nbt.len() + 1) as u32).to_be_bytes());
    bytes[8196] = 3;
    bytes[8197..8197 + nbt.len()].copy_from_slice(&nbt);
    bytes
}

#[test]
fn voxel_edits_rebuild_across_chunk_boundary_without_mutating_source() {
    let region = RegionPair::new();
    let before = region.paths().map(|p| fs::read(p).unwrap());
    let cancel = AtomicBool::new(false);
    let source = read(
        &region.0,
        [-1, 0, 0, 0],
        Some([-1, 0, 0, 0]),
        Some([15, 16]),
        [0, 15, 0],
        &MaterialColors::default(),
        &cancel,
    )
    .unwrap();
    let edits = [([-1, 15, 0], 0), ([0, 16, 0], 5)];
    assert!(super::super::brush::validate(&edits));
    assert!(!super::super::brush::validate(&[edits[0], edits[0]]));
    assert!(!super::super::brush::validate(&[([0, 1, 0], 255)]));
    assert!(source.inspect([-1, 15, 0], &[]).contains("minecraft:stone"));
    assert!(
        source
            .inspect([0, 16, 0], &edits)
            .contains("minecraft:oak_planks")
    );
    assert!(source.inspect([-1, 15, 0], &edits).contains("Air"));
    let patched = source.mesh(&edits, &cancel).unwrap();
    assert_eq!(patched.min, [0., 0., 0.]);
    assert_eq!(patched.max, [1., 2., 1.]);
    let restored = source.mesh(&[], &cancel).unwrap();
    assert_eq!(restored.min, [-1., 0., 0.]);
    assert_eq!(restored.max, [1., 1., 1.]);
    assert_eq!(before, region.paths().map(|p| fs::read(p).unwrap()));
}

#[test]
fn keep_states_without_splitting_equivalent_geometry() {
    let mut p = Palette::new(&MaterialColors::default());
    let a = p
        .state("minecraft:water", None, &[("level".into(), "1".into())])
        .unwrap();
    let b = p
        .state("minecraft:water", None, &[("level".into(), "2".into())])
        .unwrap();
    assert_ne!(a, b);
    assert!(p.block(a) == p.block(b));
    for (axis, prop) in ["x", "y", "z"].into_iter().enumerate() {
        let id = p
            .state(
                "minecraft:oak_log",
                Some("minecraft:forest"),
                &[("axis".into(), prop.into())],
            )
            .unwrap() as usize;
        assert!(p.descriptions[id].contains("minecraft:forest"));
        assert_eq!(p.axes[id], axis);
        for face in 0..3 {
            assert_eq!(
                tile_name(&p.names[id], face, false, p.axes[id]).ends_with("_top"),
                axis == face
            );
        }
    }
}

#[test]
#[ignore = "GX_CAST_DEMO must be a disposable local project with a client JAR"]
fn stage_texture_priority_matches_take() {
    use std::path::PathBuf;
    let dir = PathBuf::from(std::env::var_os("GX_CAST_DEMO").unwrap());
    let tools = crate::Tools::discover(
        None,
        None,
        None,
        std::env::var_os("GX_PIPELINE").map(PathBuf::from),
    )
    .unwrap();
    let mut project = Project::open(&dir, tools).unwrap();
    let temp = dir.join("pack-priority-fixture");
    fs::create_dir(&temp).unwrap();
    project.binding.packs.clear();
    for color in [11, 22] {
        let root = temp.join(color.to_string());
        let target = root.join("assets/minecraft/textures/block");
        fs::create_dir_all(&target).unwrap();
        let file = fs::File::create(target.join("stone.png")).unwrap();
        let mut png = png::Encoder::new(file, 1, 1);
        png.set_color(png::ColorType::Rgb);
        png.write_header()
            .unwrap()
            .write_image_data(&[color, 0, 0])
            .unwrap();
        fs::copy(
            target.join("stone.png"),
            target.join("red_stained_glass.png"),
        )
        .unwrap();
        project.binding.packs.push(root);
    }
    for color in [11, 22] {
        let atlas = Atlas::terrain(
            &project,
            &[],
            &[Some("minecraft:red_stained_glass_pane/0101".into())],
            &[],
        )
        .unwrap();
        assert_eq!(atlas.images["block/red_stained_glass"].rank, 1);
        assert_eq!(
            atlas.images["block/red_stained_glass"].rgba,
            [color, 0, 0, 255]
        );
        assert_eq!(atlas.images["block/red_stained_glass_pane_top"].rank, 0);
        assert_eq!(atlas.images["block/stone"].rank, 1);
        assert_eq!(atlas.images["block/stone"].rgba, [color, 0, 0, 255]);
        assert_eq!(atlas.images["block/dirt"].rank, 0);
        project.binding.packs.reverse();
    }
    // A cold read must see replacement at the same path, then fall through on removal.
    let path = project.binding.packs[0].join("assets/minecraft/textures/block/stone.png");
    {
        let mut png = png::Encoder::new(fs::File::create(&path).unwrap(), 1, 1);
        png.set_color(png::ColorType::Rgb);
        png.write_header()
            .unwrap()
            .write_image_data(&[33, 0, 0])
            .unwrap();
    }
    assert_eq!(
        Atlas::read(&project, &[]).unwrap().images["block/stone"].rgba,
        [33, 0, 0, 255]
    );
    fs::remove_file(project.binding.packs[0].join("assets/minecraft/textures/block/stone.png"))
        .unwrap();
    assert_eq!(
        Atlas::read(&project, &[]).unwrap().images["block/stone"].rank,
        2
    );
}

#[test]
#[ignore = "GX_CAST_DEMO must be a disposable local project with a client JAR"]
fn slab_faces_touch_and_clip_across_negative_chunks() {
    let dir = std::path::PathBuf::from(std::env::var_os("GX_CAST_DEMO").unwrap());
    let tools = crate::Tools::discover(
        None,
        None,
        None,
        std::env::var_os("GX_PIPELINE").map(Into::into),
    )
    .unwrap();
    let mut project = Project::open(&dir, tools).unwrap();
    project.binding.packs.clear();
    let region = RegionPair::new();
    let cancel = AtomicBool::new(false);
    let mut source = read(
        &region.0,
        [-1, 0, 0, 0],
        Some([-1, 0, 0, 0]),
        Some([0, 0]),
        [0; 3],
        &MaterialColors::default(),
        &cancel,
    )
    .unwrap();
    let [bottom, top, double] = ["bottom", "top", "double"].map(|kind| {
        source
            .palette
            .state("minecraft:oak_slab", None, &[("type".into(), kind.into())])
            .unwrap()
    });
    source.load(&project);
    assert_eq!(source.atlas.models.len(), 9);
    assert!((9..=18).all(|i| source.material_ready(i)));
    let a = [-1, 0, 0];
    let b = [0, 0, 0];
    source.volume.put(a, bottom);
    source.volume.put(b, bottom);
    let mesh = source.mesh(&[], &cancel).unwrap();
    assert_eq!(mesh.vertices.len(), 40);
    assert_eq!(mesh.max, [1., 0.5, 1.]);
    let floor = crate::stage::performance::Floor::new(&mesh, [0; 3]);
    assert_eq!(floor.ground(-0.2, 0.2), Some(0.5));
    let view = crate::stage::View {
        eye: [-0.5, 1., 0.01],
        pitch: 55.,
        ..Default::default()
    };
    assert_eq!(
        floor.hit(view, eframe::egui::Vec2::ZERO),
        Some([-0.5, 0.5, 0.5])
    );
    assert!(source.inspect(a, &[]).contains("oak_planks · client"));
    source.volume.put(b, top);
    for ortho in [false, true] {
        let aim = |y| crate::stage::View {
            eye: [-2., y, 0.5],
            yaw: -90.,
            pitch: 0.,
            ortho,
            ..Default::default()
        };
        let uv = eframe::egui::Vec2::ZERO;
        assert_eq!(source.pick(aim(0.75), uv, &[]).unwrap().cell, b);
        let hit = source.pick(aim(0.25), uv, &[]).unwrap();
        assert_eq!(hit.cell, a);
        assert!(hit.corners.iter().all(|p| p[0] == -1. && p[1] <= 0.5));
        assert!(source.pick(aim(0.25), uv, &[(a, 0)]).is_none());
    }
    let mesh = source.mesh(&[], &cancel).unwrap();
    assert_eq!(mesh.vertices.len(), 48);
    assert_eq!(mesh.max, [1., 1., 1.]);
    for (neighbor, lo, hi) in [(bottom, 0.5, 1.), (top, 0., 0.5)] {
        source.volume.put(a, neighbor);
        source.volume.put(b, double);
        let mesh = source.mesh(&[], &cancel).unwrap();
        let seam = mesh
            .vertices
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|f| f.iter().all(|v| v.position[0] == 0.))
            .collect::<Vec<_>>();
        assert_eq!(seam.len(), 1);
        for v in seam[0] {
            assert!([lo, hi].contains(&v.position[1]));
            assert_eq!(v.uv[1], 1. - v.position[1]);
        }
    }
    let overlay = dir.join("slab-overlay");
    let folder = overlay.join("assets/minecraft/textures/block");
    fs::create_dir_all(&folder).unwrap();
    let file = fs::File::create_new(folder.join("oak_planks.png")).unwrap();
    let mut png = png::Encoder::new(file, 1, 1);
    png.set_color(png::ColorType::Rgb);
    png.write_header()
        .unwrap()
        .write_image_data(&[77, 77, 77])
        .unwrap();
    project.binding.packs.push(overlay);
    source.load(&project);
    assert!(source.inspect(b, &[]).contains("oak_planks · pack n°1"));
    assert_eq!(
        source.atlas.images["block/oak_planks"].rgba,
        [77, 77, 77, 255]
    );
    assert_eq!(source.mesh(&[], &cancel).unwrap().vertices.len(), 44);
    // Resolve every dry oak stair orientation with the same override and verify contact at X=0.
    let mut stair = None;
    for half in ["bottom", "top"] {
        for facing in ["east", "west", "south", "north"] {
            for shape in [
                "straight",
                "inner_left",
                "inner_right",
                "outer_left",
                "outer_right",
            ] {
                let props = [
                    ("facing".into(), facing.into()),
                    ("shape".into(), shape.into()),
                    ("half".into(), half.into()),
                    ("waterlogged".into(), "false".into()),
                ];
                let id = source
                    .palette
                    .state("minecraft:oak_stairs", None, &props)
                    .unwrap();
                if (half, facing, shape) == ("bottom", "south", "straight") {
                    stair = Some(id);
                }
            }
        }
    }
    source.load(&project);
    assert_eq!(source.atlas.models.len(), 49);
    source.volume.put(a, stair.unwrap());
    source.volume.put(b, bottom);
    assert!(source.inspect(a, &[]).contains("oak_planks · pack n°1"));
    let mesh = source.mesh(&[], &cancel).unwrap();
    let seam = mesh
        .vertices
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|f| f.iter().all(|v| v.position[0] == 0.))
        .collect::<Vec<_>>();
    assert_eq!(seam.len(), 1);
    assert!(
        seam[0]
            .iter()
            .all(|v| v.position[2] >= 0.5 && v.position[1] >= 0.5)
    );
    let floor = crate::stage::performance::Floor::new(&mesh, [0; 3]);
    assert_eq!(floor.ground(-0.25, 0.25), Some(0.5));
    assert_eq!(floor.ground(-0.75, 0.75), Some(1.));
    let uv = eframe::egui::Vec2::ZERO;
    let down = crate::stage::View {
        eye: [-0.25, 2., 0.25],
        pitch: 90.,
        ..Default::default()
    };
    assert_eq!(floor.hit(down, uv), Some([-0.25, 0.5, 0.25]));
    let hit = source.pick(down, uv, &[]).unwrap();
    assert!(hit.corners.iter().all(|p| p[1] == 0.5));
    let across = crate::stage::View {
        eye: [-0.25, 0.75, -1.],
        ..Default::default()
    };
    let hit = source.pick(across, uv, &[]).unwrap();
    assert!(hit.corners.iter().all(|p| p[2] == 0.5 && p[1] >= 0.5));
    source.volume.put(b, double);
    let mesh = source.mesh(&[], &cancel).unwrap();
    let seam = mesh
        .vertices
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|f| f.iter().all(|v| v.position[0] == 0.))
        .collect::<Vec<_>>();
    assert_eq!(seam.len(), 1);
    assert!(
        seam[0]
            .iter()
            .all(|v| v.position[2] <= 0.5 && v.position[1] >= 0.5)
    );
    panel_faces_and_support(&project, &region.0, &cancel);
    fence_faces_and_picking(&project, &region.0, &cancel);
    wall_and_pane_seams(&project, &region.0, &cancel);
    detail_seams(&project, &region.0, &cancel);
}

fn panel_faces_and_support(project: &Project, region: &std::path::Path, cancel: &AtomicBool) {
    let mut source = read(
        region,
        [-1, 0, 0, 0],
        Some([-1, 0, 0, 0]),
        Some([0, 2]),
        [0; 3],
        &MaterialColors::default(),
        cancel,
    )
    .unwrap();
    let mut state = |name, facing, half, open, hinge, dry| {
        let mut props = vec![
            ("facing".into(), String::from(facing)),
            ("half".into(), String::from(half)),
            ("open".into(), String::from(open)),
            ("powered".into(), "false".into()),
        ];
        if name == "minecraft:oak_door" {
            props.push(("hinge".into(), String::from(hinge)));
        } else {
            props.push((
                "waterlogged".into(),
                String::from(if dry { "false" } else { "true" }),
            ));
        }
        source.palette.state(name, None, &props).unwrap()
    };
    let (door, trap) = ("minecraft:oak_door", "minecraft:oak_trapdoor");
    for facing in ["east", "west", "south", "north"] {
        for open in ["false", "true"] {
            for half in ["lower", "upper"] {
                for hinge in ["left", "right"] {
                    state(door, facing, half, open, hinge, true);
                }
            }
            for half in ["bottom", "top"] {
                state(trap, facing, half, open, "", true);
            }
        }
    }
    let open_lower = state(door, "north", "lower", "true", "left", true);
    let open_upper = state(door, "north", "upper", "true", "left", true);
    let closed = state(door, "north", "lower", "false", "right", true);
    let down_trap = state(trap, "east", "bottom", "false", "", true);
    let up_trap = state(trap, "west", "top", "true", "", true);
    let wet_trap = state(trap, "west", "top", "true", "", false);
    source.load(project);
    assert_eq!(source.atlas.models.len(), 52);
    assert!(
        source
            .atlas
            .models
            .iter()
            .filter(|(k, _)| !k.contains("_slab/"))
            .all(|(_, model)| model.panel)
    );
    assert!(source.palette.model_keys[wet_trap as usize].is_none());
    let a = [-1, 0, 0];
    let b = [0, 0, 0];
    for y in 0..=2 {
        source.volume.put([-1, y, 0], 0);
        source.volume.put([0, y, 0], 0);
    }
    source.volume.put(a, open_lower);
    source.volume.put([-1, 1, 0], open_upper);
    source.volume.put(b, closed);
    assert!(source.inspect(a, &[]).contains("oak_door_bottom · client"));
    assert!(
        source
            .inspect([-1, 1, 0], &[])
            .contains("oak_door_top · client")
    );
    let mesh = source.mesh(&[], cancel).unwrap();
    assert!(
        !mesh
            .vertices
            .as_chunks::<4>()
            .0
            .iter()
            .any(|f| f.iter().all(|v| v.position[1] == 1.))
    );
    let uv = eframe::egui::Vec2::ZERO;
    for ortho in [false, true] {
        let forward = |x| crate::stage::View {
            eye: [x, 0.5, -1.],
            ortho,
            ..Default::default()
        };
        assert!(source.pick(forward(-0.5), uv, &[]).is_none());
        assert!(
            source
                .pick(forward(-0.95), uv, &[])
                .is_some_and(|hit| hit.cell == a)
        );
        let hit = source.pick(forward(0.5), uv, &[]).unwrap();
        assert!(hit.corners.iter().all(|p| p[2] == 13. / 16.));
        assert!(source.pick(forward(0.5), uv, &[(b, 0)]).is_none());
    }
    let floor = crate::stage::performance::Floor::new(&mesh, [0; 3]);
    assert_eq!(floor.ground(-0.95, 0.5), Some(2.));
    assert_eq!(floor.ground(-0.5, 0.5), None);
    assert_eq!(floor.ground(0.5, 0.9), None);

    source.volume.put([-1, 1, 0], 0);
    source.volume.put(a, down_trap);
    source.volume.put(b, up_trap);
    let mesh = source.mesh(&[], cancel).unwrap();
    let floor = crate::stage::performance::Floor::new(&mesh, [0; 3]);
    assert_eq!(floor.ground(-0.5, 0.5), Some(3. / 16.));
    assert_eq!(floor.ground(0.5, 0.5), None);
    assert_eq!(floor.ground(0.9, 0.5), Some(1.));
    let down = crate::stage::View {
        eye: [0.9, 2., 0.5],
        pitch: 90.,
        ..Default::default()
    };
    assert_eq!(floor.hit(down, uv), Some([29. / 32., 1., 0.5]));
    let hit = source.pick(down, uv, &[]).unwrap();
    assert!(hit.corners.iter().all(|p| p[1] == 1. && p[0] >= 13. / 16.));
    source.volume.put(b, wet_trap);
    assert!(source.inspect(b, &[]).contains("trappe simplifiée"));
}

fn fence_faces_and_picking(project: &Project, region: &Path, cancel: &AtomicBool) {
    let mut source = read(
        region,
        [-1, 0, 0, 0],
        Some([-1, 0, 0, 0]),
        Some([0, 0]),
        [0; 3],
        &MaterialColors::default(),
        cancel,
    )
    .unwrap();
    let ids = (0..16)
        .map(|mask| {
            let props = ["north", "east", "south", "west"]
                .into_iter()
                .enumerate()
                .map(|(i, d)| (d.to_owned(), (mask & (8 >> i) != 0).to_string()))
                .collect::<Vec<_>>();
            source
                .palette
                .state("minecraft:oak_fence", None, &props)
                .unwrap()
        })
        .collect::<Vec<_>>();
    source.load(project);
    assert_eq!(source.atlas.models.len(), 24);
    let a = [-1, 0, 0];
    let b = [0, 0, 0];
    source.volume.put(a, ids[4]);
    source.volume.put(b, ids[1]);
    let mesh = source.mesh(&[], cancel).unwrap();
    // Two 16-face states, minus the two hidden rail caps on each side.
    assert_eq!(mesh.vertices.len(), 28 * 4);
    assert!(source.inspect(a, &[]).contains("oak_fence_side"));
    for ortho in [false, true] {
        let pick = |y| {
            source.pick(
                crate::stage::View {
                    eye: [-0.125, y, -1.],
                    ortho,
                    ..Default::default()
                },
                eframe::egui::Vec2::ZERO,
                &[],
            )
        };
        assert!(pick(0.65).is_none());
        assert_eq!(pick(0.8).unwrap().cell, a);
        assert_eq!(pick(0.45).unwrap().cell, a);
    }
    source.volume.put(b, ids[0]);
    assert_eq!(source.mesh(&[], cancel).unwrap().vertices.len(), 22 * 4);
}

fn wall_and_pane_seams(project: &Project, region: &Path, cancel: &AtomicBool) {
    let mut source = read(
        region,
        [-1, 0, 0, 0],
        Some([-1, 0, 0, 0]),
        Some([0, 0]),
        [0; 3],
        &MaterialColors::default(),
        cancel,
    )
    .unwrap();
    let mut wall = |height: &str, post: bool| {
        let props = [
            ("north", "none"),
            ("south", "none"),
            ("west", height),
            ("east", height),
            ("up", if post { "true" } else { "false" }),
            ("waterlogged", "false"),
        ]
        .map(|(name, value)| (name.to_owned(), value.to_owned()));
        source
            .palette
            .state("minecraft:cobblestone_wall", None, &props)
            .unwrap()
    };
    let low = wall("low", false);
    let tall = wall("tall", false);
    let post = wall("low", true);
    let mut connected = |name: &str| {
        (0..16)
            .map(|mask| {
                let props = ["north", "east", "south", "west"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, d)| (d.to_owned(), (mask & (8 >> i) != 0).to_string()))
                    .collect::<Vec<_>>();
                source.palette.state(name, None, &props).unwrap()
            })
            .collect::<Vec<_>>()
    };
    let panes = connected("minecraft:glass_pane");
    let stained = connected("minecraft:red_stained_glass_pane");
    let bars = connected("minecraft:iron_bars");
    for block in ["tall_grass", "large_fern", "lava"] {
        source
            .palette
            .index(&format!("minecraft:{block}"), None)
            .unwrap();
    }
    source.load(project);
    assert_eq!(source.atlas.models.len(), 59);
    for tile in [
        "block/tall_grass_bottom",
        "block/large_fern_bottom",
        "block/lava_still",
    ] {
        assert!(source.atlas.images.contains_key(tile), "{tile}");
    }
    let a = [-1, 0, 0];
    let b = [0, 0, 0];
    source.volume.put(a, low);
    source.volume.put(b, low);
    let mesh = source.mesh(&[], cancel).unwrap();
    assert_eq!(mesh.vertices.len(), 18 * 4);
    assert_eq!(mesh.max[1], 14. / 16.);
    let pick = |source: &Source, x: f64| {
        source.pick(
            crate::stage::View {
                eye: [x, 0.95, -1.],
                ..Default::default()
            },
            eframe::egui::Vec2::ZERO,
            &[],
        )
    };
    assert!(pick(&source, -0.5).is_none());
    source.volume.put(a, post);
    assert_eq!(pick(&source, -0.5).unwrap().cell, a);
    assert!(pick(&source, -0.1).is_none());
    source.volume.put(a, tall);
    assert_eq!(pick(&source, -0.1).unwrap().cell, a);
    source.volume.put(a, panes[5]);
    source.volume.put(b, panes[5]);
    let mesh = source.mesh(&[], cancel).unwrap();
    assert_eq!(mesh.vertices.len(), 26 * 4);
    assert_eq!((mesh.min[2], mesh.max[2]), (7. / 16., 9. / 16.));
    assert!(source.inspect(a, &[]).contains("block/glass_pane_top"));
    assert!(
        pick(&source, -0.25)
            .unwrap()
            .corners
            .iter()
            .all(|p| p[2] == 7. / 16.)
    );
    source.volume.put(a, stained[5]);
    assert_eq!(source.mesh(&[], cancel).unwrap().vertices.len(), 28 * 4);
    source.volume.put(b, stained[5]);
    let mesh = source.mesh(&[], cancel).unwrap();
    assert_eq!(mesh.vertices.len(), 26 * 4);
    assert!(
        mesh.vertices
            .iter()
            .all(|v| v.color[3] == slabs::STAINED_PANE)
    );
    assert!(source.inspect(a, &[]).contains("transparence tramée"));
    assert_eq!(pick(&source, -0.25).unwrap().cell, a);
    source.volume.put(a, bars[5]);
    source.volume.put(b, bars[5]);
    let mesh = source.mesh(&[], cancel).unwrap();
    assert_eq!(mesh.vertices.len(), 38 * 4);
    assert!(mesh.vertices.iter().all(|v| v.color[3] == 255));
    assert!(source.inspect(a, &[]).contains("Barreaux de fer"));
    assert!(
        pick(&source, -0.25)
            .unwrap()
            .corners
            .iter()
            .all(|p| p[2] == 0.5)
    );
}

fn detail_seams(project: &Project, region: &Path, cancel: &AtomicBool) {
    let mut source = read(
        region,
        [-1, 0, 0, 0],
        Some([-1, 0, 0, 0]),
        Some([0, 0]),
        [0; 3],
        &MaterialColors::default(),
        cancel,
    )
    .unwrap();
    let mut gates = Vec::new();
    for kind in ["oak", "bamboo"] {
        for facing in ["north", "east", "south", "west"] {
            for wall in ["false", "true"] {
                for open in ["false", "true"] {
                    let props = [
                        ("facing", facing),
                        ("open", open),
                        ("in_wall", wall),
                        ("powered", "false"),
                    ]
                    .map(|(k, v)| (k.into(), v.into()));
                    gates.push(
                        source
                            .palette
                            .state(&format!("minecraft:{kind}_fence_gate"), None, &props)
                            .unwrap(),
                    );
                }
            }
        }
    }
    let [young, mature] = ["0", "7"].map(|v| {
        source
            .palette
            .state("minecraft:wheat", None, &[("age".into(), v.into())])
            .unwrap()
    });
    let [lit, dark] = ["true", "false"].map(|v| {
        source
            .palette
            .state("minecraft:redstone_lamp", None, &[("lit".into(), v.into())])
            .unwrap()
    });
    let torch = source.palette.index("minecraft:torch", None).unwrap();
    let stair = source
        .palette
        .state(
            "minecraft:oak_stairs",
            None,
            &[
                ("half", "bottom"),
                ("shape", "straight"),
                ("facing", "east"),
                ("waterlogged", "true"),
            ]
            .map(|(k, v)| (k.into(), v.into())),
        )
        .unwrap();
    source.load(project);
    assert_eq!(source.atlas.models.len(), 44);
    let [a, b] = [[-1, 0, 0], [0, 0, 0]];
    let aim = |x| crate::stage::View {
        eye: [x, 0.5, -1.],
        ..Default::default()
    };
    source.volume.put(a, gates[0]);
    source.volume.put(b, gates[1]);
    assert!(
        source
            .pick(aim(-0.49), eframe::egui::Vec2::ZERO, &[])
            .is_some()
    );
    assert!(
        source
            .pick(aim(0.51), eframe::egui::Vec2::ZERO, &[])
            .is_none()
    );
    source.volume.put(a, young);
    source.volume.put(b, mature);
    assert_eq!(source.mesh(&[], cancel).unwrap().vertices.len(), 16 * 4);
    assert!(source.inspect(b, &[]).contains("wheat_stage7"));
    source.volume.put(a, lit);
    source.volume.put(b, dark);
    let mesh = source.mesh(&[], cancel).unwrap();
    assert!(mesh.vertices.iter().any(|v| v.color[3] == slabs::LIT_LAMP));
    assert!(mesh.vertices.iter().any(|v| v.color[3] == 255));
    source.volume.put(a, torch);
    source.volume.put(b, stair);
    let mesh = source.mesh(&[], cancel).unwrap();
    assert!(mesh.vertices.iter().any(|v| v.color[3] == slabs::LIT_TORCH));
    assert!(
        mesh.vertices
            .iter()
            .any(|v| v.color[3] == 193 && v.position[1] == 8. / 9.)
    );
}

#[test]
fn fluid_z_seam_distinguishes_a_missing_chunk_from_air() {
    let region = RegionPair::new();
    let cancel = AtomicBool::new(false);
    let load = || {
        read(
            &region.0,
            [0, -1, 0, 0],
            Some([0, -1, 0, 0]),
            Some([0, 0]),
            [0; 3],
            &MaterialColors::default(),
            &cancel,
        )
        .unwrap()
    };
    let missing = load();
    assert!(
        missing
            .inspect([0, 0, -1], &[])
            .contains("Chunk Java absent")
    );
    let path = region.0.join("r.0.-1.mca");
    fs::write(&path, region_at(0, -1)).unwrap();
    let mut source = load();
    fs::remove_file(path).unwrap();
    assert_eq!(source.data_versions(), "3953");
    let id = source
        .palette
        .state("minecraft:water", None, &[("level".into(), "0".into())])
        .unwrap();
    for z in [-1, 0] {
        source.volume.put([0, 0, z], id);
    }
    let seam = |mesh: &Mesh| {
        mesh.vertices
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|face| face.iter().all(|v| v.position[2] == 0.))
            .count()
    };
    assert_eq!(seam(&source.mesh(&[], &cancel).unwrap()), 0);
    assert_eq!(seam(&source.mesh(&[([0, 0, -1], 0)], &cancel).unwrap()), 1);
}

#[test]
fn fluid_strips_share_the_signed_seam_and_pick_the_actual_waterline() {
    let region = RegionPair::new();
    let cancel = AtomicBool::new(false);
    let mut source = read(
        &region.0,
        [-1, 0, 0, 0],
        Some([-1, 0, 0, 0]),
        Some([0, 0]),
        [0; 3],
        &MaterialColors::default(),
        &cancel,
    )
    .unwrap();
    let [a, b] = [[-1, 0, 0], [0, 0, 0]];
    for (p, level) in [(a, "1"), (b, "7")] {
        let id = source
            .palette
            .state("minecraft:water", None, &[("level".into(), level.into())])
            .unwrap();
        source.volume.put(p, id);
    }
    let mesh = source.mesh(&[], &cancel).unwrap();
    let seam = mesh
        .vertices
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|f| f.iter().all(|v| v.position[0] == 0.))
        .collect::<Vec<_>>();
    assert_eq!(seam.len(), 1);
    assert!(
        seam[0]
            .iter()
            .all(|v| [1. / 9., 7. / 9.].contains(&v.position[1]))
    );
    let aim = |x| crate::stage::View {
        eye: [x, 0.5, -1.],
        ..Default::default()
    };
    assert_eq!(
        source
            .pick(aim(-0.5), eframe::egui::Vec2::ZERO, &[])
            .unwrap()
            .cell,
        a
    );
    assert!(
        source
            .pick(aim(0.5), eframe::egui::Vec2::ZERO, &[])
            .is_none()
    );
    let edited = source.mesh(&[(a, 0)], &cancel).unwrap();
    assert_eq!(edited.max[1], 1. / 9.);
    assert_eq!(source.mesh(&[], &cancel).unwrap().max[1], 7. / 9.);
}

#[test]
#[ignore = "GX_CAST_DEMO must be a disposable Vallée project with a closed source and Java 26.3 assets"]
fn valley_river_door_and_east_extension_retain_the_source() {
    use crate::stage::{View, performance::tests::project};
    let (project, frame) = project();
    let region = project.region(&frame.dimension).unwrap();
    let origin = frame
        .preset
        .filters
        .as_ref()
        .and_then(|f| f.origin)
        .unwrap();
    let cancel = AtomicBool::new(false);
    let load = |bounds| {
        let mut source = read(
            region,
            bounds,
            None,
            None,
            origin,
            &MaterialColors::default(),
            &cancel,
        )
        .unwrap();
        source.load(&project);
        source
    };
    let a = [2958, 120, -983];
    let b = [2958, 121, -983];
    let mut changes = std::collections::BTreeMap::new();
    for x in 2948..2969 {
        for z in -989..=-987 {
            changes.insert([x, 119, z], 11);
            for y in 120..=122 {
                changes.insert([x, y, z], 0);
            }
        }
    }
    for z in -985..=-982 {
        for y in 120..=122 {
            changes.insert([2958, y, z], 0);
        }
    }
    changes.insert(a, 14);
    changes.insert(b, 15);
    changes.insert([2957, 120, -983], 16);
    changes.insert([2957, 121, -983], 17);
    let edits = changes.into_iter().collect::<Vec<_>>();
    let observe = |source: &Source| {
        assert_eq!(source.volume.missing, 0);
        for id in 9..=18 {
            assert!(
                source.material_ready(id),
                "Missing brush state {id}, {} models",
                source.atlas.models.len()
            );
        }
        assert!(source.inspect(a, &edits).contains("open=true"));
        let view = View {
            eye: [2958.5, 120.6, -984.5],
            ..View::default()
        };
        let aim = eframe::egui::Vec2::ZERO;
        assert!(source.pick(view, aim, &edits).is_none_or(|h| h.cell != a));
        let closed = edits
            .iter()
            .map(|&(p, i)| {
                (
                    p,
                    match i {
                        14 => 12,
                        15 => 13,
                        _ => i,
                    },
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(source.pick(view, aim, &closed).unwrap().cell, a);
        let mesh = source.mesh(&edits, &cancel).unwrap();
        let water = mesh
            .vertices
            .iter()
            .filter(|v| {
                v.color[3] == 193
                    && v.position[0] >= 2948. - origin[0] as f32
                    && v.position[0] <= 2969. - origin[0] as f32
                    && v.position[2] >= -989. - origin[2] as f32
                    && v.position[2] <= -986. - origin[2] as f32
            })
            .count();
        assert!(water > 0);
        assert!(mesh.vertices.iter().any(|v| v.color[3] == slabs::LIT_LAMP));
        println!(
            "Vallée {:?} · {} faces · {water} vertices at the bank · DataVersion {}",
            source.crop.chunks,
            mesh.vertices.len() / 4,
            source.data_versions()
        );
        edits
            .iter()
            .map(|(p, _)| source.original_cell(*p).unwrap().0)
            .collect::<Vec<_>>()
    };
    let first = observe(&load(frame.bounds()));
    let mut extended = frame.bounds();
    extended[2] += 1;
    assert_eq!(first, observe(&load(extended)));
}

#[test]
#[ignore = "Requires a GPU"]
fn delivery_rechecks_moving_crop_and_hidden_texels() {
    use crate::stage::{View, gpu, textures::Tile};
    let region = RegionPair::new();
    let cancel = AtomicBool::new(false);
    let mut source = read(
        &region.0,
        [-1, 0, 0, 0],
        Some([-1, 0, 0, 0]),
        Some([15, 16]),
        [0; 3],
        &MaterialColors::default(),
        &cancel,
    )
    .unwrap();
    let edits = [([0, 15, 0], 5)];
    let state = gpu::test_support::renderer();
    let ctx = eframe::egui::Context::default();
    for repaired in [false, true] {
        let atlas = Arc::get_mut(&mut source.atlas).unwrap();
        let name = if repaired {
            "block/oak_planks"
        } else {
            "block/stone"
        };
        atlas.images.insert(
            name.into(),
            Tile {
                rank: 0,
                rect: [u16::from(repaired), 0, 1, 1],
                rgba: vec![255; 4],
            },
        );
        let mesh = source.mesh(&edits, &cancel).unwrap();
        let mut scene = gpu::Scene::upload(state.clone(), &mesh, [0; 3]).unwrap();
        let mut check = |x, aspect| {
            let view = View {
                eye: [x, 20., 0.5],
                ortho: true,
                pitch: 90.,
                scale: 1.,
                aspect,
                ..Default::default()
            };
            let mut c = scene.checked(&ctx, view).unwrap();
            loop {
                match c.poll(&ctx, &scene) {
                    Ok(None) => std::thread::sleep(std::time::Duration::from_millis(2)),
                    Ok(Some(pixels)) => break Ok(pixels),
                    Err(e) => break Err(e),
                }
            }
        };
        assert!(check(-0.5, 0.5625).is_ok());
        let visible = check(-0.5, 16. / 9.);
        let first = (0..=10).find(|i| check(-0.5 + f64::from(*i) * 0.05, 0.5625).is_err());
        if repaired {
            assert!(visible.is_ok());
            assert_eq!(first, None)
        } else {
            assert!(visible.unwrap_err().contains("oak_planks"));
            assert_eq!(first, Some(5))
        }
    }
}

#[test]
#[ignore = "Requires a Java 26.3 client project, current Python reader and GPU"]
fn client_models_replace_bamboo_and_calcite_proxies() {
    let dir = std::env::var_os("GX_CAST_DEMO").unwrap();
    let tools = crate::Tools::discover(
        None,
        None,
        None,
        std::env::var_os("GX_PIPELINE").map(Into::into),
    )
    .unwrap();
    let p = Project::open(Path::new(&dir), tools).unwrap();
    let region = RegionPair::new();
    let cancel = AtomicBool::new(false);
    let mut source = read(
        &region.0,
        [-1, 0, 0, 0],
        Some([-3, 0, 3, 4]),
        Some([13, 19]),
        [0; 3],
        &Default::default(),
        &cancel,
    )
    .unwrap();
    let state = |p: &mut Palette, name, props: &[(&str, &str)]| {
        p.state(
            name,
            Some("minecraft:jungle"),
            &props
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect::<Vec<_>>(),
        )
        .unwrap()
    };
    let bamboo = state(
        &mut source.palette,
        "minecraft:bamboo",
        &[("age", "1"), ("leaves", "large"), ("stage", "0")],
    );
    let stone = state(&mut source.palette, "minecraft:calcite", &[]);
    let log = state(
        &mut source.palette,
        "minecraft:jungle_log",
        &[("axis", "y")],
    );
    let leaf = state(
        &mut source.palette,
        "minecraft:jungle_leaves",
        &[
            ("distance", "1"),
            ("persistent", "false"),
            ("waterlogged", "false"),
        ],
    );
    source.volume.put([-1, 16, 2], bamboo);
    source.volume.put([-1, 17, 2], bamboo);
    source.volume.put([0, 16, 2], stone);
    source.volume.put([2, 16, 2], log);
    source.volume.put([2, 17, 2], leaf);
    source.load(&p);
    for id in [bamboo, stone, log, leaf] {
        let key = source.palette.java[id as usize];
        assert!(
            source.atlas.java.contains_key(&key),
            "{}",
            source.palette.names[id as usize]
        );
    }
    let inspect = source.inspect([-1, 16, 2], &[]);
    assert!(
        inspect.contains("bamboo_stalk.png") && inspect.contains("bamboo_large_leaves.png"),
        "{inspect}"
    );
    assert!(
        source
            .inspect([0, 16, 2], &[])
            .contains("block/calcite.png")
    );
    assert!(
        source
            .inspect([2, 16, 2], &[])
            .contains("jungle_log_top.png")
    );
    let mesh = source.mesh(&[], &cancel).unwrap();
    let mut scene = crate::stage::gpu::Scene::upload(
        crate::stage::gpu::test_support::renderer(),
        &mesh,
        [0; 3],
    )
    .unwrap();
    let view = crate::stage::View {
        eye: [0., 19.5, -4.],
        yaw: 0.,
        pitch: 18.,
        fov: 51.,
        aspect: 16. / 9.,
        ..Default::default()
    };
    let (size, pixels) =
        crate::stage::gpu::test_support::capture_frame(&mut scene, &Default::default(), view);
    let png = crate::stage::gpu::Capture::encode(size, pixels).unwrap();
    fs::write(Path::new(&dir).join("java-models.png"), png).unwrap();
}
