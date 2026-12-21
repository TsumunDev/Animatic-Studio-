use super::*;
use inbox::load;

fn subject(id: u64, parent: Option<u64>) -> Subject {
    Subject {
        id,
        name: format!("Item {id}"),
        model: "test".into(),
        asset: None,
        position: [-4., 25., 3.],
        yaw: 16.,
        clip: "idle".into(),
        parent,
        visible: true,
        locked: false,
    }
}

fn sample() -> (Value, Request) {
    let d = story::Board::default();
    let span = KeySpan {
        at_cursor: false,
        previous: Some(0),
        next: Some(48),
    };
    let share_id = 4;
    let scope = "a".repeat(64);
    let scene = Scene {
        actor_details: Some(SharedCast {
            share_id,
            ready: true,
            selected: Some(1),
            keys: vec![(1, span)],
            selected_rig: Some(
                serde_json::from_value(json!({
                    "id": "b".repeat(64), "actor_id": 1,
                    "bones": [
                        {"id": 0, "name": "root", "parent": null, "rotation": [0., 0., 0.]},
                        {"id": 1, "name": "arm", "parent": 0, "rotation": [10., 0., 0.]}
                    ]
                }))
                .unwrap(),
            ),
        }),
        shots: None,
        cameras: None,
        resources: None,
        scope: scope.clone(),
        slate: Default::default(),
        dimension: "test".into(),
        chunks: [0; 4],
        blocks: None,
        cut_revision: 23,
        rig_revision: 17,
        head: 24,
        range: [0, 60],
        duration: 60,
        mode: d.mode(),
        shot: None,
        free: None,
        selected_camera: None,
        monitor: None,
        preview_light: gpu::Light::Day,
        cast_shadow: gpu::DEFAULT_CAST_SHADOW,
        proposal_preview: false,
        follows_cut: false,
        selected_item: Some(1),
        items: vec![subject(1, None), subject(2, Some(1))],
        edited_cells: 0,
        playing: false,
        monitor_visible: None,
        monitor_solo: None,
        cut_pending: false,
        camera_pending: false,
        view_pending: false,
    };
    let r = Request {
        session: "test-stage".into(),
        share_id,
        scope,
        cut_revision: 23,
        head: 24,
        actor_id: 1,
        pose: Some(Pose {
            position: [-5., 25., 3.],
            yaw: 90.,
        }),
        articulation: None,
    };
    (json!({"session":r.session,"age_ms":25,"scene":scene}), r)
}

#[test]
fn selected_actor_pose_requires_current_share_revision_and_playhead() {
    let (mut live, r) = sample();
    let report = report(&live, r.share_id).unwrap();
    assert_eq!(report["selected"], r.actor_id);
    assert_eq!(report["actors"].as_array().unwrap().len(), 1);
    assert_eq!(report["actors"][0]["attached_items"], json!([2]));
    assert_eq!(report["actors"][0]["key_span"]["next"], 48);
    let propose = |scene: &Value, request: Request| prepare(scene, 4, None, request);
    let offer = propose(&live, r.clone()).unwrap();
    assert_eq!(offer.before.yaw, 16.);
    assert_eq!(offer.after().yaw, 90.);
    for (field, invalid) in [
        ("session", json!("old-stage")),
        ("share_id", json!(5)),
        ("scope", json!("other")),
        ("cut_revision", json!(22)),
        ("head", json!(25)),
        ("actor_id", json!(2)),
        ("pose", json!({"position":[-4.,25.,3.],"yaw":16.})),
        ("pose", json!({"position":[-5.,4097.,3.],"yaw":90.})),
    ] {
        let mut bad = json!(r);
        bad[field] = invalid;
        assert!(propose(&live, serde_json::from_value(bad).unwrap()).is_err());
    }
    live["scene"]["items"][0]["locked"] = json!(true);
    assert!(propose(&live, r.clone()).is_err());
    live["scene"]["items"][0]["locked"] = json!(false);
    live["scene"]["items"][0]["visible"] = json!(false);
    assert!(propose(&live, r.clone()).is_err());
    live["scene"]["items"][0]["visible"] = json!(true);
    live["scene"]["actor_details"]["ready"] = json!(false);
    assert!(propose(&live, r.clone()).is_err());
    live["scene"]["actor_details"]["share_id"] = json!(5);
    assert!(parse(&live, r.share_id).is_err());
}

#[test]
fn pose_inbox_bounds_and_deduplicates_without_touching_project_state() {
    let dir = std::env::temp_dir().join(format!("gx-pose-{}-{}", std::process::id(), now()));
    fs::create_dir(&dir).unwrap();
    let root = canonical(&dir).unwrap();
    let (live, mut r) = sample();
    assert_eq!(
        queue(&root, None, &live, r.share_id, json!(r)).unwrap_err(),
        "Partage périmé."
    );
    assert!(load::<Offer>(&root).unwrap().is_empty());
    let insert = |request: Request| {
        let proposal = prepare(&live, request.share_id, None, request)?;
        update::<Offer>(&root, |offers| enqueue(offers, proposal))
    };
    insert(r.clone()).unwrap();
    insert(r.clone()).unwrap();
    assert_eq!(load::<Offer>(&root).unwrap().len(), 1);
    for n in 1..=4 {
        r.pose.as_mut().unwrap().yaw += 1.;
        assert_eq!(insert(r.clone()).is_ok(), n < 4);
    }
    assert_eq!(load::<Offer>(&root).unwrap().len(), 4);
    assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn articulated_pose_checks_the_selected_rig_and_returns_ordered_deltas() {
    let (mut live, mut request) = sample();
    let actors = report(&live, request.share_id).unwrap();
    assert_eq!(actors["selected_rig"]["actor_id"], 1);
    assert_eq!(actors["selected_rig"]["bones"][1]["parent"], 0);
    let root = request.pose.take();
    let edit = joints::Edit {
        rig_id: actors["selected_rig"]["id"].as_str().unwrap().to_owned(),
        rotations: vec![(1, [25., 0., 0.]), (0, [0., 0., -5.])],
    };
    request.articulation = Some(edit.clone());
    let offer = |scene: &Value, request: &Request| prepare(scene, 4, None, request.clone());
    let articulated = offer(&live, &request).unwrap();
    assert!(articulated.before.same(articulated.after()));
    assert_eq!(
        json!(articulated.joint_changes),
        json!([
            {"bone_id": 0, "name": "root", "before": [0., 0., 0.], "after": [0., 0., -5.]},
            {"bone_id": 1, "name": "arm", "before": [10., 0., 0.], "after": [25., 0., 0.]}
        ])
    );
    request.articulation.as_mut().unwrap().rotations.reverse();
    assert_eq!(offer(&live, &request).unwrap().id, articulated.id);
    for bad in [
        vec![],
        vec![(1, [10., 0., 0.])],
        vec![(2, [25., 0., 0.])],
        vec![(1, [721., 0., 0.])],
        vec![(1, [f32::NAN, 0., 0.])],
        vec![(1, [25., 0., 0.]), (1, [40., 0., 0.])],
        vec![(0, [1., 0., 0.]); 25],
    ] {
        request.articulation.as_mut().unwrap().rotations = bad;
        assert!(offer(&live, &request).is_err());
    }
    request.articulation = Some(edit);
    request.pose = root;
    let combined = offer(&live, &request).unwrap();
    assert_eq!(combined.after().yaw, 90.);
    assert_eq!(combined.joint_changes.len(), 2);
    live["scene"]["actor_details"]["selected_rig"]["id"] = json!("c".repeat(64));
    assert!(offer(&live, &request).is_err());
    live["scene"]["actor_details"]["selected_rig"] = Value::Null;
    assert!(offer(&live, &request).is_err());
    request.articulation = None;
    assert!(offer(&live, &request).is_ok());
    request.pose = None;
    assert!(offer(&live, &request).is_err());
}

#[test]
#[ignore = "GX_CAST_DEMO disposable Vallée copy with an unlocked actor"]
fn saved_pose_uses_board_history_and_refuses_a_stale_peer() {
    let (project, frame) = performance::tests::project();
    let rig = Rig::open(&project, &frame, View::default()).unwrap();
    let open = || story::Board::open(&project, &rig, None).unwrap();
    let mut board = open();
    let mut peer = open();
    let id = board
        .doc
        .cut
        .cast
        .items
        .iter()
        .find(|i| {
            let context = i.context(board.doc.pos.head);
            i.actor() && context.visible && !context.locked
        })
        .unwrap()
        .id;
    let head = board.doc.pos.head;
    let read = |b: &story::Board| {
        let s = b
            .doc
            .cut
            .cast
            .items
            .iter()
            .find(|i| i.id == id)
            .unwrap()
            .context(head);
        (s.position, s.yaw, s.clip)
    };
    let before = read(&board);
    let yaw = if before.1 == 80. { 25. } else { 80. };
    let previous_revision = board.doc.revision;
    assert!(
        board
            .edit_saved(&project, |cut, _| {
                cut.cast
                    .items
                    .iter_mut()
                    .find(|i| i.id == id)
                    .unwrap()
                    .set_root_pose_at(head, before.0, yaw)
            })
            .is_ok()
    );
    assert_eq!(board.doc.revision, previous_revision + 1);
    assert_eq!(read(&open()), (before.0, yaw, before.2.clone()));
    assert!(
        peer.edit_saved(&project, |cut, _| {
            cut.cast
                .items
                .iter_mut()
                .find(|i| i.id == id)
                .unwrap()
                .set_root_pose_at(head, before.0, -70.)
        })
        .is_err()
    );
    assert!(!peer.pending);
    assert_eq!(read(&peer), before);
    board.undo(false);
    board.save(&project).unwrap();
    assert_eq!(read(&open()), before);
    assert_eq!(board.doc.pos.head, head);
}
