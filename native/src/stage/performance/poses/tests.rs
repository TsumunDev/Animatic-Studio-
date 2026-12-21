use super::*;

fn actor() -> Item {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("benchmarks/fixtures/Chouette.bbmodel");
    let mut actor = Item::new(1, 0, [1., 2., 3.]);
    actor.asset = Some(blockbench::Asset::load(&path).unwrap());
    actor.keys[0].clip = 2;
    actor.keys[0].speed = 1.5;
    actor.keys[0].yaw = 23.;
    actor
}

fn scene() -> (Board, Saved) {
    let mut board = Board::default();
    let mut actor = actor();
    let mut source = actor.clone();
    source.keys[0].set_angle(1, [24., 12., -8.]);
    let pose = Saved::capture(&source, 0, "Regard").unwrap();
    let mut end = actor.sample(20);
    end.pos[0] += 10.;
    actor.insert(end, 20);
    let mut prop = Item::new(2, 3, [0.; 3]);
    prop.link = Some(Link {
        target: 1,
        bone: 1,
        offset: [0.5, 0., 0.],
    });
    board.doc.cut.cast.items = vec![actor, prop];
    board.doc.cut.cast.next = 3;
    board.doc.pos.head = 9;
    (board, pose)
}

#[test]
fn mirrored_mask_blends_one_wing_maintains_contact_and_undoes_in_one_edit() {
    let (mut board, mut saved) = scene();
    let before = board.doc.cut.cast.clone();
    let actor = &before.items[0];
    let rig = actor.rig(0, 0.);
    let left = rig.bones.iter().position(|b| b.name == "AileG").unwrap();
    let right = rig.bones.iter().position(|b| b.name == "AileD").unwrap();
    let current = visible_angles(actor, 9);
    saved.rotations[right] = [24., 30., -12.];
    let mut gesture = gesture::Gesture::default();
    gesture.selected.fill(false);
    gesture.selected[left] = true;
    gesture.mirror = true;
    gesture.blend = 50;
    gesture.frames = 5;
    let change = Comparison::direct(&saved, &board, 1, &gesture).unwrap();
    assert_eq!(change.held.len(), 4);
    change.commit(&mut board, Some(1)).unwrap();
    let changed = &board.doc.cut.cast.items[0];
    let result = visible_angles(changed, 9);
    for (j, expected) in [24., -30., 12.].into_iter().enumerate() {
        let delta = (expected - current[left][j] + 180.).rem_euclid(360.) - 180.;
        assert!((result[left][j] - current[left][j] - delta / 2.).abs() < 0.001);
    }
    for frame in 9..=13 {
        let original = actor.sample(frame);
        let modified = changed.sample(frame);
        assert_eq!(
            (original.pos, original.clip, original.start, original.speed),
            (modified.pos, modified.clip, modified.start, modified.speed)
        );
        for i in 0..rig.bones.len() {
            if i != left {
                assert_eq!(original.angle(i), modified.angle(i));
            }
        }
        for (x, y) in visible_angles(changed, frame)[left]
            .iter()
            .zip(result[left])
        {
            assert!((x - y).abs() < 0.001);
        }
    }
    board.undo(false);
    assert_eq!(before, board.doc.cut.cast);
    gesture.selected.fill(false);
    gesture.selected[0] = true;
    assert!(Comparison::direct(&saved, &board, 1, &gesture).is_err());
}

#[test]
fn preview_and_recall_match_with_attachment_clip_phase_and_one_undo() {
    let (mut board, pose) = scene();
    let before = board.doc.cut.cast.clone();
    let prior = before.items[0].sample(9);
    let plan = Comparison::prepare(&pose, &board, 1).unwrap();
    let preview = before
        .evaluate_preview(&before.items[1], 9, Some(plan.preview()))
        .1;
    assert_eq!(before, board.doc.cut.cast);
    plan.commit(&mut board, Some(1)).unwrap();
    let next = &board.doc.cut.cast;
    let key = next.items[0].sample(9);
    assert_eq!(
        (key.clip, key.speed, key.start, key.yaw, key.pos),
        (prior.clip, prior.speed, prior.start, prior.yaw, prior.pos)
    );
    assert_eq!(next.items[0].keys.len(), 3);
    assert_eq!(next.items[1], before.items[1]);
    assert_eq!(next.evaluate(&next.items[1], 9).1, preview);
    for (a, b) in visible_angles(&next.items[0], 9)
        .iter()
        .flatten()
        .zip(pose.rotations.iter().flatten())
    {
        assert!(((a - b + 180.).rem_euclid(360.) - 180.).abs() < 0.001);
    }
    board.undo(false);
    assert_eq!(board.doc.cut.cast, before);
}

#[test]
fn cancel_or_changed_target_frame_clip_lock_and_attachments_do_not_commit() {
    let (board, pose) = scene();
    let before = board.doc.cut.cast.clone();
    let mut shelf = Shelf {
        pending: Some(Comparison::prepare(&pose, &board, 1).unwrap()),
        ..Default::default()
    };
    shelf.cancel();
    assert!(!shelf.comparing());
    assert_eq!(before, board.doc.cut.cast);
    for variant in 0..6 {
        let (mut board, pose) = scene();
        let plan = Comparison::prepare(&pose, &board, 1).unwrap();
        let mut selected = Some(1);
        match variant {
            0 => selected = Some(2),
            1 => board.doc.pos.head += 1,
            2 => board.doc.cut.cast.items[0].keys[0].speed = 2.,
            3 => board.doc.cut.cast.items[0].locked = true,
            4 => board.doc.cut.cast.items[1].locked = true,
            _ => board.doc.cut.cast.items[1].link = None,
        }
        let current = board.doc.cut.cast.clone();
        assert!(plan.commit(&mut board, selected).is_err());
        assert_eq!(current, board.doc.cut.cast);
    }
}

#[test]
fn invalid_or_incompatible_pose_and_hidden_target_are_rejected() {
    let (mut board, mut pose) = scene();
    pose.skeleton[0] ^= 1;
    assert!(Comparison::prepare(&pose, &board, 1).is_err());
    pose.skeleton[0] ^= 1;
    board.doc.cut.cast.items[0].visible = false;
    assert!(Comparison::prepare(&pose, &board, 1).is_err());
    board.doc.cut.cast.items[0].visible = true;
    pose.rotations[0][0] = f32::NAN;
    assert!(Comparison::prepare(&pose, &board, 1).is_err());
    pose.rotations.clear();
    assert!(Comparison::prepare(&pose, &board, 1).is_err());
}

#[test]
#[ignore = "set GEONEXIS_BBMODEL_DIR to the local player model directory"]
fn studio_saved_pose_preserves_the_clip_at_another_frame() {
    let root = std::path::PathBuf::from(
        std::env::var_os("GEONEXIS_BBMODEL_DIR").expect("GEONEXIS_BBMODEL_DIR"),
    );
    for (name, clip) in [("Tsumun", "P09_chercher"), ("Lye", "P06_quiche")] {
        let catalog = blockbench::Catalog::open(&root.join(format!("{name}.bbmodel"))).unwrap();
        let mut player = Item::new(1, 0, [0.; 3]);
        player.asset = Some(catalog.import(Some(catalog.find(clip).unwrap())).unwrap());
        let pose = Saved::capture(&player, 12, "À douze").unwrap();
        let mut board = Board::default();
        board.doc.cut.cast.items.push(player);
        board.doc.cut.cast.next = 2;
        board.doc.pos.head = 4;
        let old = board.doc.cut.cast.clone();
        Comparison::prepare(&pose, &board, 1)
            .unwrap()
            .commit(&mut board, Some(1))
            .unwrap();
        let actor = &board.doc.cut.cast.items[0];
        let key = actor.sample(4);
        assert_eq!(actor.label(&key), clip);
        assert_eq!(key.start, 0);
        for (a, b) in visible_angles(actor, 4)
            .iter()
            .flatten()
            .zip(pose.rotations.iter().flatten())
        {
            assert!(((a - b + 180.).rem_euclid(360.) - 180.).abs() < 0.001);
        }
        board.undo(false);
        assert_eq!(board.doc.cut.cast, old);
    }
}
