use super::*;

fn river() -> Rehearsal {
    let source = PathBuf::from(env::var_os("GX_SHOT_DEMO").unwrap());
    Rehearsal::open_copy(&source)
}

#[test]
#[ignore = "Fresh profile, river copy and GPU"]
fn rehearse_river_review() {
    check_sheet(river());
}

#[test]
#[ignore = "Fresh profile, river copy and GPU"]
fn rehearse_river_timing() {
    let mut test = river();
    let cut = test.live().board.doc.cut.clone();
    assert_eq!(cut.total(), 432);
    assert_eq!(cut.locate(184), Some((2, 16)));
    assert_eq!(test.live().editor.selected, Some(2));
    {
        let live = test.edit();
        live.board.rehearse_timing(3, -1, 2).unwrap();
        assert_eq!(live.board.doc.cut.start(2), 167);
        assert_eq!(
            live.board.doc.cut.shots[2]
                .cues
                .iter()
                .find(|c| c.locked)
                .unwrap()
                .absolute(167),
            168
        );
        live.board.undo(false);
        assert_eq!(live.board.doc.cut, cut);
        assert!(live.board.flush(&live.project));
    }
    let mut samples = Vec::new();
    for n in 0..50 {
        let now = Instant::now();
        test.edit().board.seek(167 + (n % 2));
        test.tick(vec![]);
        assert_eq!(test.live().board.doc.pos.head, 167 + (n % 2));
        samples.push(now.elapsed().as_micros());
    }
    samples.sort_unstable();
    println!("GX_SEEK_US median={} p95={}", samples[24], samples[47]);
    test.edit().board.seek(184);
    assert_eq!(test.live().board.doc.cut, cut);
}

#[test]
#[ignore = "Fresh profile, river copy and GPU"]
fn rehearse_actor_eye() {
    let mut test = river();
    test.edit().solo = true;
    let live = test.live();
    let view = live.rig.free;
    let cameras = live.rig.cameras.clone();
    let cut = live.board.doc.cut.clone();
    let head = live.board.doc.pos.head;
    let actor = live.editor.selected;
    test.click("Vue");
    test.click("Regard de l’acteur");
    assert_eq!(test.live().eye_subject, actor);
    let actor_eye = test.frame("regard-acteur");

    test.press(egui::Key::Escape);
    assert_eq!(test.live().eye_subject, None);
    assert!(test.live().solo);
    assert_eq!(test.live().rig.free, view);
    assert_eq!(test.live().rig.cameras, cameras);
    assert_eq!(test.live().board.doc.cut, cut);
    assert_eq!(test.live().board.doc.pos.head, head);
    assert_eq!(test.live().editor.selected, actor);
    assert_ne!(actor_eye, test.frame("vue-libre"));
    test.click("Animatique");
    test.click("Préparer le rendu…");
    test.click("Valider l’animatique");
    let file = test
        .live()
        .project
        .root
        .join(format!("animatic-{}-FR.json", test.live().board.doc.scope));
    let approval: serde_json::Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
    assert_eq!(approval["language"], "FR");
    assert_eq!(approval["revision"], test.live().board.doc.revision);
    assert_eq!(test.live().board.doc.cut, cut);
}
