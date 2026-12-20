use super::*;
use std::fs;

fn camera(id: u64, view: View) -> Camera {
    Camera {
        id,
        name: format!("Caméra {id}"),
        view,
        revision: 1,
        locked: false,
    }
}
fn example(cameras: &[Camera]) -> Board {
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
