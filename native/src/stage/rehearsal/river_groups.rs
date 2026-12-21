//! Explicit sharing and a manual rig change on a disposable six-shot river cut.
use super::*;

#[test]
#[ignore = "Fresh GEONEXIS_PROFILE, GX_CAST_DEMO=<profile>/Cast, GX_SHOT_DEMO=Rive, GPU and GX_CODEX_CLI"]
fn rehearse_river_groups() {
    let source = PathBuf::from(env::var_os("GX_SHOT_DEMO").unwrap());
    let mut test = Rehearsal::open_copy(&source);
    let initial = test.live().board.doc.cut.clone();
    let free = test.live().rig.free;
    assert_eq!(initial.total(), 432);
    assert_eq!(initial.locate(184), Some((2, 16)));
    assert_eq!(test.live().board.doc.pos.head, 184);
    assert_eq!(test.live().editor.selected, Some(2));
    assert_eq!(
        initial.shots.iter().map(|s| s.frames).collect::<Vec<_>>(),
        [72, 96, 48, 72, 72, 72]
    );

    // A client cannot infer the project before the director shares the stage.
    test.host(false);
    test.click("Partager avec Codex");
    let settle = |t: &mut Rehearsal| {
        let since = Instant::now();
        while since.elapsed() < Duration::from_millis(650) {
            t.tick(vec![]);
            thread::sleep(Duration::from_millis(32));
        }
    };
    settle(&mut test);
    test.run_client(false, false, Some("river-stale"));
    test.click("Comparer les variantes");
    test.click("Croisement · 125");
    test.click("Réplique · 168");
    test.click("Contact · 240");
    test.click("Retour aux variantes");
    assert_eq!(test.live().board.doc.cut, initial);
    assert_eq!(test.live().board.doc.pos.head, 184);
    assert_eq!(test.live().rig.free, free);
    // Camera 11 is the interior key of C, never a snapshot of the original cut.
    let live = test.edit();
    let cam = live
        .rig
        .cameras
        .iter()
        .find(|c| c.id == 11)
        .unwrap()
        .clone();
    let mut view = cam.view;
    view.fov += 1.;
    live.rig.edit(11, cam.name, view).unwrap();
    live.rig.save().unwrap();
    test.locate("Groupe périmé");
    test.click("Comparer les variantes");
    assert!(!test.live().shot_compare_open());
    test.click("Refuser le groupe");
    assert_eq!(test.live().board.doc.cut, initial);
    settle(&mut test);
    test.run_client(false, false, Some("river-fresh"));
    let revision = test.live().board.doc.revision;
    test.click("Comparer les variantes");
    test.click("C");
    test.click("Réplique · 168");
    test.click("Appliquer C");
    let live = test.live();
    assert_eq!(live.board.doc.revision, revision + 1);
    let approved = &live.board.doc.cut;
    assert_eq!(approved.shots[1].path.len(), 1);
    let key = &approved.shots[1].path[0];
    assert_eq!((key.at, key.camera.id, key.camera.revision), (53, 11, 2));
    assert_eq!(approved.shot_view(1, 53), view);
    assert_eq!(approved.shots[2..], initial.shots[2..]);
    assert_eq!(approved.cast, initial.cast);
    assert_eq!(approved.marks, initial.marks);
    assert_eq!(approved.total(), 432);
    assert_eq!(approved.start(2), 168);
    assert_eq!(approved.start(3), 216);
    assert_eq!(live.board.doc.pos.head, 184);
    assert_eq!(live.rig.free, free);
    let stored = story::Board::open(&live.project, &live.rig, None).unwrap();
    assert_eq!(stored.doc.cut.shots, approved.shots);
    let live = test.edit();
    live.board.undo(false);
    assert_eq!(live.board.doc.cut, initial);
    assert!(live.board.flush(&live.project));
    test.click("Arrêter le partage");
    test.host(false);
    let live = test.live();
    let reopened = story::Board::open(&live.project, &live.rig, None).unwrap();
    assert_eq!(reopened.doc.cut.shots, initial.shots);
    assert_eq!(reopened.doc.cut.marks, initial.marks);
    assert_eq!(reopened.doc.pos.head, 184);
    assert_eq!(reopened.doc.pos.focus, Some(2));
    assert_eq!(reopened.doc.cut.locate(184), Some((2, 16)));
    assert_eq!(live.rig.free, free);
    eprintln!("GX_RIVER_GROUPS_PASS · 432 frames · line 168 · contact 240 · resumed at 184");
}

#[test]
#[ignore = "Fresh profile, six-shot stage copy, GPU and local Codex CLI"]
fn rehearse_complete_scene_review() {
    let source = PathBuf::from(env::var_os("GX_SHOT_DEMO").unwrap());
    let mut test = Rehearsal::open_copy(&source);
    let initial = test.live().board.doc.cut.clone();
    assert_eq!(initial.shots.len(), 6);

    test.host(false);
    test.click("Partager avec Codex");
    test.run_client(false, false, Some("scene-blocked"));
    test.click("Comparer les variantes");
    test.locate("À compléter · Rôle témoin introuvable");
    test.click("Appliquer A");
    assert_eq!(test.live().board.doc.cut, initial);
    test.click("Refuser le groupe");
    test.run_client(false, false, Some("scene-ready"));
    test.click("Comparer les variantes");
    test.click("Appliquer A");

    let approved = test.live().board.doc.cut.clone();
    assert_eq!(approved.shots.len(), initial.shots.len());
    assert_eq!(approved.total(), initial.total());
    assert_eq!(approved.cast, initial.cast);
    assert_eq!(approved.marks, initial.marks);
    assert_eq!(
        approved
            .shots
            .iter()
            .zip(&initial.shots)
            .filter(|(a, b)| a != b)
            .count(),
        1
    );
    test.click("Arrêter le partage");
    test.host(false);
    let live = test.live();
    let reopened = story::Board::open(&live.project, &live.rig, None).unwrap();
    assert_eq!(reopened.doc.cut, approved);
    test.edit().board.undo(false);
    assert_eq!(test.live().board.doc.cut, initial);
}
