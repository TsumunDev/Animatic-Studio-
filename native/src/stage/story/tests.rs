use super::*;
use std::fs;
mod animatic;

fn camera(id: u64, view: View) -> Camera {
    Camera {
        id,
        name: format!("Caméra {id}"),
        view,
        revision: 1,
        locked: false,
    }
}
pub(super) fn example(cameras: &[Camera]) -> Board {
    let mut b = Board::default();
    let mut cut = Cut::default();
    for (index, n, action, framing) in [
        (2, 72, "Découvrir les hauteurs", "Plan général"),
        (3, 96, "Descendre vers le village", "Travelling avant"),
        (0, 48, "Les étals du marché", "Plan rapproché"),
        (4, 72, "Traverser la prairie", "Ensemble"),
        (1, 72, "Découper la crête", "Portrait"),
        (5, 72, "Retrouver la vallée", "Plan large"),
    ] {
        cut.push(cameras[index].clone());
        let s = cut.shots.last_mut().unwrap();
        s.frames = n;
        s.action = action.into();
        s.framing = framing.into();
    }
    cut.shots[1].end = Some(cameras[5].clone());
    cut.shots[1].arrow = 2;
    cut.shots[1].notes = "Garder le marché au centre du mouvement.".into();
    cut.shots[2].cues.push(Cue {
        track: 1,
        label: "Grincement".into(),
        at: 168,
        locked: true,
        file: String::new(),
    });
    cut.shots[3].arrow = 1;
    cut.marks.push(Mark {
        at: 168,
        name: "Entrée du marché".into(),
    });
    b.doc.cut = cut;
    b.doc.version = 1;
    b.doc.scope = "test".into();
    b.doc.pos.mode = Mode::Board;
    b.doc.pos.head = 168;
    b.doc.pos.follow = true;
    b.tracks = true;
    b
}
fn bridge() -> Board {
    example(
        &(1..=6)
            .map(|id| camera(id, View::default()))
            .collect::<Vec<_>>(),
    )
}

#[test]
fn six_shots_exact_cut_roll_undo_reopen_and_conflict() {
    let root = std::env::temp_dir().join(format!(
        "geonexis-edit-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let root = crate::project::canonical(&root).unwrap();
    let mut b = bridge();
    b.doc.publish(&root).unwrap();
    let mut stale = Document::load(&root, "test").unwrap();
    assert_eq!(b.doc.cut.total(), 432);
    b.seek(167);
    assert_eq!(b.current(), Some((1, 95)));
    assert_eq!(tc(b.doc.pos.head), "00:00:06:23");
    b.switch(Mode::Film);
    assert_eq!(b.current(), Some((1, 95)));
    b.switch(Mode::Stage);
    assert_eq!(
        b.monitor().unwrap().view,
        b.doc.cut.shots[1].end.as_ref().unwrap().view
    );
    b.seek(168);
    assert_eq!(b.current(), Some((2, 0)));
    assert_eq!(tc(168), "00:00:07:00");
    assert_eq!(b.monitor().unwrap().id, 1);
    b.roll(2, -1);
    assert_eq!(b.doc.cut.start(2), 167);
    assert_eq!(b.doc.cut.start(3), 216);
    assert_eq!(b.doc.cut.shots[2].cues[0].absolute(167), 168);
    assert_eq!(b.doc.cut.marks[0].at, 168);
    b.doc.publish(&root).unwrap();
    assert!(stale.publish(&root).is_err());
    let reopened = Document::load(&root, "test").unwrap();
    assert_eq!(reopened.cut, b.doc.cut);
    assert_eq!(reopened.pos, b.doc.pos);
    b.undo(false);
    assert_eq!(b.doc.cut.start(2), 168);
    b.undo(true);
    assert_eq!(b.doc.cut.start(2), 167);
    b.roll(2, 5);
    assert_eq!(b.doc.cut.start(2), 172);
    assert_eq!(b.doc.cut.total(), 432);
    let file = root.join("storyboard-test.json");
    fs::write(&file, b"{").unwrap();
    assert!(b.doc.publish(&root).is_err());
    assert_eq!(fs::read(&file).unwrap(), b"{");
    fs::remove_file(file).unwrap();
    fs::remove_dir(root).unwrap();
}
#[test]
fn action_moves_with_its_camera_and_keeps_absolute_marks() {
    let mut board = bridge();
    board.doc.cut.cast = super::super::performance::tests::valley();
    board.doc.cut.shots[2].tracking = Some(Tracking {
        actor: 1,
        mode: Follow::Aim,
        height: 1.55,
        lead: 2,
    });
    board.doc.cut.shots[2].cues.push(Cue {
        at: 4,
        locked: false,
        track: 0,
        file: String::new(),
        label: "Pas".into(),
    });
    let before = board.doc.cut.clone();
    for target in [0, 4] {
        board.move_shot(2, target, true);
        let cut = &board.doc.cut;
        let s = &cut.shots[target];
        assert_eq!(s.id, 3);
        assert_eq!(s.cues, before.shots[2].cues);
        assert_eq!(cut.marks, before.marks);
        assert_eq!(cut.total(), 432);
        assert_eq!(board.current(), Some((target, 0)));
        for f in 0..48 {
            assert_eq!(cut.shot_view(target, f), before.shot_view(2, f));
        }
        let stored: Cut = serde_json::from_slice(&serde_json::to_vec(cut).unwrap()).unwrap();
        stored.validate().unwrap();
        assert_eq!(stored.shots, cut.shots);
        assert_eq!(
            stored.cast.items[0].keys.len(),
            cut.cast.items[0].keys.len()
        );
        board.undo(false);
        assert_eq!(board.doc.cut, before);
    }
}

#[test]
fn reorder_refresh_keeps_attachments_and_does_not_reuse_ids() {
    let mut b = bridge();
    let original = b.doc.cut.shots[2].clone();
    b.reorder(2, 4);
    assert_eq!(b.doc.cut.shots[4], original);
    assert_eq!(b.current(), Some((4, 0)));
    b.edit(false, |cut, _| {
        cut.shots[4].camera.revision += 1;
        Ok(())
    });
    assert_eq!(b.doc.cut.shots[4].frames, 48);
    assert_eq!(b.doc.cut.shots[4].cues, original.cues);
    b.append(original.camera.clone());
    b.undo(false);
    b.append(original.camera);
    assert_eq!(b.doc.cut.shots.last().unwrap().id, 8);
}
#[test]
fn rolling_rejects_missing_handles_and_timing_overflow() {
    let mut b = bridge();
    let s = &mut b.doc.cut.shots[2];
    s.source = Some(serde_json::from_str(r#"{"path":"frames/take0001.png","frames":48}"#).unwrap());
    b.doc.cut.validate().unwrap();
    let before = b.doc.cut.clone();
    b.roll(2, -1);
    assert_eq!(b.doc.cut, before);
    b.roll(2, 1);
    assert_eq!(b.doc.cut.shots[2].trim, 1);
    b.roll(2, -1);
    assert_eq!(b.doc.cut, before);
    b.doc.cut.shots[1].frames = u32::MAX;
    assert!(b.doc.cut.validate().is_err());
}
#[test]
fn shortest_pan_has_exact_endpoints() {
    let mut s = Shot::new(
        1,
        camera(
            1,
            View {
                yaw: 179.,
                ..Default::default()
            },
        ),
    );
    s.frames = 3;
    let end = View {
        yaw: -179.,
        eye: [10., 0., 0.],
        ..Default::default()
    };
    s.end = Some(camera(2, end));
    assert_eq!(s.view(0), s.camera.view);
    assert_eq!(s.view(2), end);
    assert_eq!(s.view(1).eye[0], 5.);
    assert_eq!(s.view(1).yaw.abs(), 180.);
}

#[test]
#[ignore = "GX_BOARD_DEMO must be a fresh disposable copy of the Studio 1.2 Vallée project"]
fn six_camera_valley() {
    let dir = PathBuf::from(std::env::var_os("GX_BOARD_DEMO").unwrap());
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
    let mut rig = Rig::open(&p, &f, View::default()).unwrap();
    assert_eq!(rig.cameras.len(), 2);
    let empty = Board::open(&p, &rig, None).unwrap();
    assert_eq!(empty.doc.revision, 0);
    for (name, eye, yaw, pitch, fov) in [
        ("Panorama", [2908., 215., -1034.], 1., 34., 55.),
        ("Approche", [2865., 193., -1020.], -38., 27., 54.),
        ("Prairie", [2928., 184., -982.], 27., 26., 52.),
        ("Belvédère", [3000., 151., -1006.], 27., 17., 59.),
    ] {
        let view = View {
            eye,
            yaw,
            pitch,
            fov,
            ..Default::default()
        };
        let id = rig.add(view).unwrap();
        rig.edit(id, name.into(), view).unwrap();
    }
    rig.free = rig.cameras[5].view;
    rig.selected = Some(1);
    rig.save().unwrap();
    let mut b = example(&rig.cameras);
    b.doc.scope = empty.doc.scope;
    b.pending = true;
    b.save(&p).unwrap();
    let saved = Board::open(&p, &rig, Some(Mode::Film)).unwrap();
    assert_eq!(saved.doc.cut, b.doc.cut);
    assert_eq!(saved.doc.pos.head, 168);
    assert!(saved.playing.is_none());
}

#[test]
fn keyboard_moves_one_shared_playhead_and_held_space_does_not_toggle() {
    let mut board = bridge();
    board.muted = [true; 3];
    let ctx = egui::Context::default();
    let send = |board: &mut Board, key, repeat| {
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        let _ = ctx.run_ui(input, |ui| board.keys(ui.ctx(), Path::new("."), true));
    };
    send(&mut board, Key::ArrowLeft, false);
    assert_eq!(board.current(), Some((1, 95)));
    board.switch(Mode::Film);
    send(&mut board, Key::ArrowRight, false);
    assert_eq!(board.current(), Some((2, 0)));
    send(&mut board, Key::Space, false);
    assert!(board.playing.is_some());
    board.switch(Mode::Stage);
    send(&mut board, Key::Space, true);
    assert!(board.playing.is_some());
    assert_eq!(board.monitor().unwrap().id, 1);
    board.seek(216);
    assert_eq!(board.monitor().unwrap().id, 5);
    assert!(board.playing.is_none());
}

#[test]
fn loop_on_cut_tracks_roll_and_ends_on_exact_inclusive_frame() {
    let mut b = bridge();
    b.muted = [true; 3];
    b.inspect(2);
    b.loop_cut(2, Path::new("."));
    assert_eq!(b.doc.pos.bounds(432), [144, 192]);
    assert_eq!(b.current(), Some((1, 72)));
    b.roll(2, -1);
    assert_eq!(b.doc.pos.bounds(432), [143, 191]);
    assert_eq!(b.current(), Some((2, 0)));
    assert!(b.playing.is_none());
    assert_eq!(b.doc.cut.shots[2].cues[0].absolute(167), 168);
    b.undo(false);
    assert_eq!(b.doc.pos.bounds(432), [144, 192]);
}

#[test]
fn timeline_drag_changes_height_with_full_tracks_and_keeps_playhead() {
    let mut board = bridge();
    board.doc.cut.cast = crate::stage::performance::tests::valley();
    let head = board.doc.pos.head;
    let ctx = egui::Context::default();
    let mut draw = |events| {
        let mut panel = Rect::NOTHING;
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280., 720.))),
                events,
                focused: true,
                ..Default::default()
            },
            |ui| {
                panel = board.timeline_panel(ui, Path::new("."), 180);
            },
        )
        .drop_without_applying_deltas();
        panel
    };
    let before = draw(vec![]);
    let start = before.center_top();
    let end = start - vec2(0., 92.);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    draw(vec![egui::Event::PointerMoved(start), button(start, true)]);
    draw(vec![egui::Event::PointerMoved(end)]);
    draw(vec![button(end, false)]);
    let after = draw(vec![]);
    assert!(
        (after.height() - before.height() - 92.).abs() < 4.,
        "{before:?} -> {after:?}"
    );
    assert_eq!(board.doc.pos.head, head);
}

#[test]
fn targeted_removal_preserves_absolute_keys_cancel_and_undo() {
    let mut board = bridge();
    board.doc.cut.cast = crate::stage::performance::tests::valley();
    let original = board.doc.cut.clone();
    let head = board.doc.pos.head;
    let target = original.shots[0].id;
    board.shot_action(target, actions::Action::Remove, Path::new("."));
    assert!(board.shot_dialog_open());
    board.finish_removal(false);
    assert_eq!(board.doc.cut, original);
    assert_eq!(board.doc.pos.head, head);
    assert!(board.undo.is_empty());
    board.shot_action(target, actions::Action::Remove, Path::new("."));
    board.finish_removal(true);
    assert_eq!(board.doc.cut.shots[0].id, original.shots[1].id);
    assert_eq!(board.doc.cut.cast, original.cast);
    assert_eq!(board.doc.cut.total(), 360);
    assert_eq!(board.undo.len(), 1);
    board.undo(false);
    assert_eq!(board.doc.cut, original);
    assert_eq!(board.doc.pos.head, head);
    let (affected, outside) = original.timing_impact(168, 216);
    assert!(affected >= outside && outside > 0);
    let locked = original.shots[2].id;
    board.shot_action(locked, actions::Action::Remove, Path::new("."));
    board.finish_removal(true);
    assert_eq!(board.doc.cut, original);
    assert!(board.undo.is_empty());
}

#[test]
fn splitting_preserves_source_offsets_and_cue_time() {
    let mut b = bridge();
    let s = &mut b.doc.cut.shots[2];
    s.source = Some(serde_json::from_str(r#"{"path":"frames/take0001.png","frames":64}"#).unwrap());
    s.trim = 3;
    let id = s.id;
    s.cues.push(Cue {
        at: 20,
        locked: false,
        track: 0,
        label: "Voix".into(),
        file: String::new(),
    });
    b.shot_action(id, actions::Action::Split(188), Path::new("."));
    assert_eq!(b.doc.cut.total(), 432);
    assert_eq!(b.doc.cut.shots[2].frames, 20);
    assert_eq!(b.doc.cut.shots[2].cues[0].absolute(168), 168);
    let right = &b.doc.cut.shots[3];
    assert_eq!((right.frames, right.trim), (28, 23));
    assert_eq!(right.cues[0].absolute(188), 188);
    assert_eq!(b.doc.pos.head, 188);
    b.undo(false);
    let moving = b.doc.cut.shots[1].id;
    b.shot_action(moving, actions::Action::Split(88), Path::new("."));
    assert_eq!(b.doc.cut.shots.len(), 6);
    assert!(b.undo.is_empty());
    b.shot_action(id, actions::Action::Duplicate, Path::new("."));
    assert_eq!(b.doc.cut.shots[3].cues.len(), 1);
    assert!(!b.doc.cut.shots[3].cues[0].locked);
    assert_ne!(b.doc.cut.shots[3].id, id);
}
#[test]
fn end_stops_on_last_frame_replays_and_keeps_loop_exclusive() {
    let mut b = bridge();
    b.muted = [true; 3];
    let root = Path::new(".");
    let ctx = egui::Context::default();
    b.playing = Some((Instant::now() - Duration::from_secs(20), 0));
    b.keys(&ctx, root, false);
    assert_eq!(b.doc.pos.head, 431);
    assert!(b.playing.is_none());
    b.toggle(root);
    assert_eq!(b.doc.pos.head, 0);
    assert!(b.playing.is_some());
    b.pause();
    b.doc.pos.range = Some([100, 120]);
    b.doc.pos.repeat = true;
    b.toggle(root);
    assert_eq!(b.doc.pos.head, 100);
    b.playing = Some((Instant::now() - Duration::from_secs(20), 100));
    b.keys(&ctx, root, false);
    assert!((100..120).contains(&b.doc.pos.head));
    assert!(b.playing.is_some());
    b.pause();
    b.doc.pos.repeat = false;
    b.doc.cut.shots.last_mut().unwrap().frames = 1;
    b.go_to_shot(5, true, root);
    assert_eq!(b.doc.pos.head, b.doc.cut.total() - 1);
}

#[test]
fn cancel_removal_with_escape_does_not_seek_or_edit() {
    let mut board = bridge();
    let original = board.doc.cut.clone();
    let head = board.doc.pos.head;
    board.shot_action(
        original.shots[0].id,
        actions::Action::Remove,
        Path::new("."),
    );
    let ctx = egui::Context::default();
    let draw = |board: &mut Board, events| {
        ctx.run_ui(
            egui::RawInput {
                events,
                focused: true,
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1024., 720.))),
                ..Default::default()
            },
            |ui| {
                board.keys(ui.ctx(), Path::new("."), true);
                board.shot_dialog(ui.ctx());
            },
        )
        .drop_without_applying_deltas();
    };
    draw(&mut board, vec![]);
    let press = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    draw(&mut board, vec![press(Key::ArrowRight), press(Key::Escape)]);
    assert!(!board.shot_dialog_open());
    assert_eq!(board.doc.cut, original);
    assert_eq!(board.doc.pos.head, head);
    assert!(board.undo.is_empty());
}
