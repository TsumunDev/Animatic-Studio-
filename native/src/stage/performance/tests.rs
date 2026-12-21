use super::super::{Rig, story::Board, transfer};
use super::*;
use crate::project::Project;
use std::path::PathBuf;

pub(in crate::stage) fn valley() -> Cast {
    let mut cast = Cast::default();
    let mut add = |model, name: &str, x, z, yaw, scale| {
        let mut item = Item::new(cast.next, model, [x, 120., z]);
        cast.next += 1;
        item.name = name.to_owned();
        item.keys[0].yaw = yaw;
        item.scale = scale;
        cast.items.push(item);
    };
    add(0, "Maëlle", 2958.9, -980.8, 180., 1.);
    add(1, "Orso", 2957., -983.5, 145., 1.);
    add(2, "Sureau", 2955.8, -985., 90., 1.);
    add(3, "Colis", 2956., -983., 0., 0.38);
    add(3, "Réserves", 2955.45, -983., 22., 1.);
    add(5, "Balise", 2960.6, -982.8, 0., 1.);
    add(4, "Frêne", 2956.0, -980.5, 0., 1.);
    add(3, "Marchandises", 2956., -982.2, 0., 0.82);
    for &(i, at, clip, x, z, yaw) in &[
        (0, 72, 2, 2958.9, -980.8, 180.),
        (0, 156, 1, 2958.9, -984.35, 180.),
        (0, 168, 4, 2958.9, -984.35, 170.),
        (0, 216, 1, 2958.9, -984.35, 155.),
        (0, 288, 5, 2958.9, -984.35, 165.),
        (0, 312, 1, 2958.9, -984.35, 165.),
        (1, 216, 4, 2957., -983.5, 145.),
        (1, 264, 1, 2957., -983.5, 145.),
        (2, 120, 3, 2955.8, -985., 90.),
        (2, 161, 1, 2958., -985., 150.),
        (2, 240, 5, 2958., -985., 165.),
        (2, 264, 1, 2958., -985., 165.),
    ] {
        let s = &mut cast.items[i];
        let mut k = s.sample(at);
        k.start = at as i32;
        k.clip = clip;
        k.pos = [x, 120., z];
        k.yaw = yaw;
        s.insert(k, at);
    }
    cast.items[3].link = Some(Link {
        target: 2,
        bone: 6,
        offset: [0., -0.18, 0.22],
    });
    cast
}

#[test]
fn same_frame_same_pose_after_recut_or_roundtrip() {
    let cast = valley();
    cast.validate().unwrap();
    let poses = |c: &Cast, t| c.evaluate(&c.items[0], t).1;
    let a = poses(&cast, 109);
    assert_ne!(a, poses(&cast, 118));
    let decoded: Cast = serde_json::from_slice(&serde_json::to_vec(&cast).unwrap()).unwrap();
    decoded.validate().unwrap();
    assert_eq!(a, poses(&decoded, 109));
    assert_ne!(poses(&cast, 168), poses(&cast, 184));
    assert_eq!(cast.items[0].sample(114).pos[2], (-980.8 - 984.35) * 0.5);
    let mut b = Board::default();
    b.doc.cut.cast = cast;
    assert_eq!(b.doc.cut.duration(), 240);
    b.seek(109);
    b.edit(false, |cut, _| {
        cut.cast.items[0].scale = 2.;
        Ok(())
    });
    assert_ne!(a, poses(&b.doc.cut.cast, 109));
    b.undo(false);
    assert_eq!(a, poses(&b.doc.cut.cast, b.doc.pos.head));
}
#[test]
fn attachments_follow_joint_and_invalid_references_fail_closed() {
    let mut c = valley();
    for frame in [0, 38, 217, 236, 255, 431] {
        let hand = c.evaluate(&c.items[1], frame).1[6];
        let prop = c.evaluate(&c.items[3], frame).1[0];
        let distance = (0..3)
            .map(|i| (hand.p[i] - prop.p[i]).powi(2))
            .sum::<f64>()
            .sqrt();
        assert!((distance - 0.28425).abs() < 0.001);
    }
    c.items[3].link.as_mut().unwrap().target = 4;
    assert!(c.validate().is_err());
    c.items[3].link = None;
    c.items[0].keys[1].at = 0;
    assert!(c.validate().is_err());
    c.items[0].keys[1].at = 72;
    c.items[0].keys[1].pos[2] = f64::NAN;
    assert!(c.validate().is_err());
}
#[test]
fn aim_and_placement_share_the_camera_projection() {
    let mut mesh = Mesh {
        quality: Default::default(),
        atlas: Default::default(),
        vertices: vec![],
        indices: vec![],
        min: [0.; 3],
        max: [0.; 3],
        missing: 0,
    };
    for position in [[0., 1., 0.], [0., 1., 10.], [10., 1., 10.], [10., 1., 0.]] {
        mesh.vertices.push(Vertex {
            position,
            color: [0, 0, 0, 255],
            uv: [0.; 2],
            rect: [0; 4],
        });
    }
    let floor = Floor::new(&mesh, [-20, 51, 100]);
    for ortho in [false, true] {
        let view = View {
            eye: [-15.5, 56., 100.5],
            pitch: 45.,
            ortho,
            ..Default::default()
        };
        let p = floor.hit(view, egui::Vec2::ZERO).unwrap();
        assert_eq!(p, [-15.5, 52., 104.5]);
    }
}
pub(in crate::stage) fn project() -> (Project, crate::project::Frame) {
    let dir = PathBuf::from(std::env::var_os("GX_CAST_DEMO").unwrap());
    let tools = crate::Tools::discover(
        None,
        None,
        None,
        std::env::var_os("GX_PIPELINE").map(PathBuf::from),
    )
    .unwrap();
    let p = Project::open(&dir, tools).unwrap();
    let f = p.state().unwrap().draft.unwrap();
    assert_eq!(f.bounds(), [175, -64, 187, -54]);
    (p, f)
}
#[test]
#[ignore = "GX_CAST_DEMO requires a disposable copy of the Studio 1.3 six-camera Vallée project"]
fn create_valley() {
    let (p, f) = project();
    let mut rig = Rig::open(&p, &f, View::default()).unwrap();
    let mut b = Board::open(&p, &rig, None).unwrap();
    assert_eq!(rig.cameras.len(), 6);
    assert_eq!(b.doc.cut.total(), 432);
    assert!(b.doc.cut.cast.items.is_empty());
    let view = |eye, yaw, pitch, fov| View {
        eye,
        yaw,
        pitch,
        fov,
        ..Default::default()
    };
    for (name, v) in [
        ("Entrée", view([2958., 124., -993.], 0., 17., 50.)),
        ("Travelling", view([2956., 122.7, -990.], -20., 11., 44.)),
        ("Le salut", view([2958.32, 121.57, -987.92], 0., 7.8, 38.)),
        ("Le colis", view([2959.15, 121.5, -986.35], 35., 10., 39.)),
        (
            "Le bond",
            View {
                aspect: 9. / 16.,
                ..view([2958.9, 121.55, -988.65], 0., 3., 46.)
            },
        ),
        ("Départ", view([2961., 122.8, -990.4], 23., 14., 46.)),
    ] {
        let id = rig.add(v).unwrap();
        rig.edit(id, name.into(), v).unwrap();
    }
    rig.free = view([2960.45, 122.25, -989.4], 17., 13., 42.);
    rig.selected = Some(9);
    rig.save().unwrap();
    for (i, s) in b.doc.cut.shots.iter_mut().enumerate() {
        s.camera = rig.cameras[6 + i].clone();
        s.action = [
            "Arrivée au camp",
            "Rejoindre Orso",
            "Maëlle salue",
            "Tendre le colis",
            "Le bond",
            "Le départ",
        ][i]
            .into();
        s.framing = [
            "Ensemble",
            "Travelling",
            "Plan moyen",
            "Rapproché",
            "Portrait",
            "Plan large",
        ][i]
            .into();
        s.notes.clear();
        s.clear_motion();
    }
    b.doc.cut.shots[1].end = Some(rig.cameras[11].clone());
    b.doc.cut.shots[2].cues[0].label = "Salut".into();
    b.doc.cut.marks[0].name = "Geste de Maëlle".into();
    b.doc.cut.cast = valley();
    b.doc.pos.mode = super::super::Mode::Stage;
    b.doc.pos.follow = true;
    b.seek(184);
    b.save(&p).unwrap();
    let saved = Board::open(&p, &rig, None).unwrap();
    assert_eq!(saved.doc.cut.cast, b.doc.cut.cast);
    assert_eq!(saved.doc.pos.head, 184);
}
#[test]
#[ignore = "Fresh GX_CAST_DEMO with a Vallée take and no storyboard, GEONEXIS_BBMODEL_DIR, Blender"]
fn bake_director_rehearsal() {
    let (p, f) = project();
    let rig = Rig::open(&p, &f, View::default()).unwrap();
    let mut board = Board::open(&p, &rig, None).unwrap();
    assert_eq!(
        board.doc.revision, 0,
        "use a fresh copy without a storyboard"
    );
    let models = PathBuf::from(std::env::var_os("GEONEXIS_BBMODEL_DIR").unwrap());
    let mut cast = Cast::default();
    for (name, clip, x, yaw) in [
        ("Tsumun", "P09_chercher", 2958.95, -14.),
        ("Lye", "P06_quiche", 2957.65, 18.),
    ] {
        let catalog = blockbench::Catalog::open(&models.join(format!("{name}.bbmodel"))).unwrap();
        let asset = catalog.import(Some(catalog.find(clip).unwrap())).unwrap();
        let mut item = Item::new(cast.next, 0, [x, 120., -984.35]);
        item.name = name.to_string();
        item.asset = Some(asset);
        item.keys[0].clip = 1;
        item.keys[0].yaw = yaw;
        item.skin = 0;
        cast.next += 1;
        cast.items.push(item);
    }
    let camera = rig.cameras.iter().find(|c| c.id == 9).unwrap();
    board
        .edit_saved(&p, |cut, pos| {
            cut.cast = cast;
            cut.push(camera.clone());
            cut.shots[0].action = "Essai de jeu".into();
            pos.head = 12;
            pos.follow = true;
            Ok(())
        })
        .unwrap();
    let reopened = Board::open(&p, &rig, None).unwrap();
    assert_eq!(board.doc.cut.cast, reopened.doc.cut.cast);
    assert_eq!(reopened.doc.pos.head, 12);
    let origin = f.preset.filters.as_ref().unwrap().origin.unwrap();
    let bake = Bake::snapshot(&reopened, origin);
    let path = transfer::export(p, f, rig, bake).unwrap();
    println!("Verified {}", path.display());
}

#[test]
#[ignore = "GX_CAST_DEMO with a staged Vallée take and local Blender"]
fn bake_valley() {
    let (p, f) = project();
    let rig = Rig::open(&p, &f, View::default()).unwrap();
    let b = Board::open(&p, &rig, None).unwrap();
    assert!(!b.doc.cut.cast.items.is_empty());
    let origin = f.preset.filters.as_ref().unwrap().origin.unwrap();
    let mut bake = Bake::snapshot(&b, origin);
    bake.link_terrain = true;
    if !b.doc.cut.cast.changes.is_empty() {
        let mut src = super::super::terrain::read(
            p.region(&f.dimension).unwrap(),
            f.bounds(),
            f.preset.block_bounds,
            f.preset.y_bounds.filter(|_| f.preset.crop_y == Some(true)),
            origin,
            &crate::map::MaterialColors::default(),
            &std::sync::atomic::AtomicBool::new(false),
        )
        .unwrap();
        src.load(&p);
        bake.terrain = Some(std::sync::Arc::new(src));
    }
    bake.resume = std::env::var_os("GX_RESUME_DEMO").map(PathBuf::from);
    let path = transfer::export(p, f, rig, bake).unwrap();
    println!("Verified {}", path.display());
}

#[test]
fn feet_stay_on_floor_and_jump_leaves_it() {
    let mut cast = valley();
    for index in 0..3 {
        for clip in [1, 2, 3, 4, 5] {
            cast.items[index].keys.truncate(1);
            cast.items[index].keys[0].clip = clip;
            for frame in 0..48 {
                let (model, joints) = cast.evaluate(&cast.items[index], frame);
                let lowest = pose::lowest(&model, &joints);
                assert!((lowest - 120. - f64::from(model.lift)).abs() < 0.0001);
            }
        }
    }
}
#[test]
fn shifting_an_action_preserves_its_following_pose_phase() {
    let mut cast = valley();
    let actor = &mut cast.items[0];
    actor.insert(actor.sample(181), 181);
    let at_180 = cast.evaluate(&cast.items[0], 180).1;
    cast.items[0].retime(3, 170);
    cast.validate().unwrap();
    let moved = cast.evaluate(&cast.items[0], 182).1;
    assert!((at_180[6].p[1] - moved[6].p[1]).abs() < 0.0001);
    assert_eq!(cast.items[0].keys[4].start, 170);
}

#[test]
#[ignore = "GX_CAST_DEMO disposable copy, GX_MODEL_DEMO points to a local textured owl"]
fn populate_model_shelf() {
    let (p, f) = project();
    let path = PathBuf::from(std::env::var_os("GX_MODEL_DEMO").unwrap());
    let asset = blockbench::Asset::load(&path).unwrap();
    assert!(!asset.images().is_empty());
    assert_eq!(
        library::save(&p, &asset).unwrap(),
        library::save(&p, &asset).unwrap()
    );
    if std::env::var_os("GX_PLACE_OWL").is_some() {
        let rig = Rig::open(&p, &f, View::default()).unwrap();
        let mut b = Board::open(&p, &rig, None).unwrap();
        assert_eq!(b.doc.cut.cast.items.len(), 8);
        b.edit(false, |cut, pos| {
            let mut item = Item::new(cut.cast.next, 0, [2958.32, 120.4, -985.]);
            item.name = "Chouette".into();
            item.asset = Some(asset);
            item.skin = 0;
            item.scale = 1.18;
            let mut wing = item.sample(168);
            wing.start = 168;
            wing.clip = 2;
            item.insert(wing, 168);
            cut.cast.items.retain(|i| i.id == 6);
            cut.cast.items.insert(0, item);
            cut.cast.next += 1;
            cut.shots[2].action = "Les ailes se déploient".into();
            cut.shots[2].cues.clear();
            cut.marks[0].name = "Battement".into();
            pos.head = 180;
            Ok(())
        });
        b.save(&p).unwrap();
        let reloaded = Board::open(&p, &rig, None).unwrap();
        assert_eq!(reloaded.doc.cut.cast, b.doc.cut.cast);
        assert_eq!(reloaded.doc.cut.cast.items.len(), 2);
    }
}
#[test]
fn java_uv_layers_and_limb_ranges() {
    let rig = appearance::player();
    assert_eq!(rig.len(), 168);
    for f in rig {
        assert!(f.uv.iter().flatten().all(|n| (0.0..=1.0).contains(n)));
    }
    assert!(
        appearance::fox()
            .iter()
            .all(|f| f.uv.iter().flatten().all(|n| (0.0..=1.0).contains(n)))
    );
}
