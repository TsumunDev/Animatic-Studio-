use super::*;

fn drag(test: &mut Rehearsal, start: Pos2, end: Pos2, cancel: bool) {
    test.tick(vec![Event::PointerMoved(start)]);
    test.tick(vec![button(start, true)]);
    test.tick(vec![Event::PointerMoved(start + vec2(12., 0.))]);
    test.tick(vec![Event::PointerMoved(end)]);
    test.tick(vec![Event::PointerMoved(end)]);
    if end.y > 600. {
        println!(
            "Timeline {:?} {:?}",
            end,
            test.labels
                .iter()
                .filter(|(s, _)| s.contains(" · i") || s.contains("incompatible"))
                .collect::<Vec<_>>()
        );
    }
    if cancel {
        test.press(egui::Key::Escape);
    }
    test.tick(vec![button(end, false)]);
    test.tick(vec![]);
}

#[test]
#[ignore = "GPU, empty stage fixture and unused profile"]
fn rehearse_workshop() {
    let original = PathBuf::from(env::var_os("GX_EMPTY_PROJECT").unwrap());
    let mut test = Rehearsal::open_copy(&original);
    let root = test.profile.join("Cast");
    let model = root.join("Chouette.bbmodel");
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../benchmarks/fixtures/Chouette.bbmodel"),
        &model,
    )
    .unwrap();
    let vallee = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/Studio-2.0.0-beta/Vallee");
    fs::create_dir(root.join("audio")).unwrap();
    fs::copy(vallee.join("audio/pas.wav"), root.join("audio/pas.wav")).unwrap();
    fs::copy(vallee.join("cover.png"), root.join("cover.png")).unwrap();
    fs::write(
        test.profile.join("workshop-folder-v1.json"),
        serde_json::to_vec(&root).unwrap(),
    )
    .unwrap();
    assert!(test.live().board.doc.cut.cast.items.is_empty());
    test.locate("Chronologie");
    test.click("Ajouter un personnage");
    test.click("Dossiers");
    test.locate("Chouette.bbmodel");
    test.click("Personnages");
    let pt = test.locate("Chouette.bbmodel");
    let target = test.live().smoke.inner.unwrap().center();
    drag(&mut test, pt, target, true);
    assert!(test.live().board.doc.cut.cast.items.is_empty());
    let pt = test.locate("Chouette.bbmodel");
    drag(&mut test, pt, egui::pos2(1., 1.), false);
    assert!(test.live().board.doc.cut.cast.items.is_empty());
    let original = fs::read(&model).unwrap();
    let mut changed = original.clone();
    changed.push(b' ');
    fs::write(&model, &changed).unwrap();
    drag(&mut test, pt, target, false);
    assert!(test.live().board.doc.cut.cast.items.is_empty());
    fs::write(&model, &original).unwrap();
    let pt = test.locate("Chouette.bbmodel");
    let target = test.live().smoke.inner.unwrap().center();
    drag(&mut test, pt, target, false);
    assert_eq!(
        test.live().board.doc.cut.cast.items.len(),
        1,
        "{:?}",
        test.labels
    );
    assert!(test.live().board.doc.cut.shots.is_empty());
    let item = test.live().board.doc.cut.cast.items[0].clone();
    assert!(item.imported());
    assert_eq!(test.live().editor.selected, Some(item.id));
    test.edit().board.undo(false);
    assert!(test.live().board.doc.cut.cast.items.is_empty());
    test.edit().board.undo(true);
    assert_eq!(test.live().board.doc.cut.cast.items[0], item);
    let digest = fs::read(&model).unwrap();
    let moved = root.join("Oiseau.bbmodel");
    fs::rename(&model, &moved).unwrap();
    let source = test
        .labels
        .iter()
        .find(|(t, _)| t.starts_with("Source · Chouette"))
        .unwrap()
        .0
        .clone();
    test.click(&source);
    test.click("Revérifier la source");
    test.locate("Révéler la source");
    assert_eq!(fs::read(&moved).unwrap(), digest);
    fs::rename(&moved, &model).unwrap();
    test.click("Revérifier la source");
    test.locate("Révéler la source");
    test.click(&source);
    test.click("Détails techniques");
    test.click("Ajouter un personnage");
    test.click("Animations");
    test.click("Guet · Chouette.bbmodel");
    let actor = &test.live().board.doc.cut.cast.items[0];
    assert_eq!(actor.label(&actor.keys[0]), "Guet");
    test.click("+ Caméra");
    assert_eq!(test.live().rig.cameras.len(), 1);
    assert!(test.live().board.doc.cut.shots.is_empty());
    let pt = test.locate("Battement · Chouette.bbmodel");
    let lane = test.locate("Chouette");
    drag(&mut test, pt, egui::pos2(450., lane.y), false);
    let actor = &test.live().board.doc.cut.cast.items[0];
    assert_eq!(actor.keys.len(), 2, "{:?}", test.labels);
    assert_eq!(actor.label(&actor.keys[1]), "Battement");
    let at = actor.keys[1].at;
    test.edit().board.undo(false);
    assert_eq!(test.live().board.doc.cut.cast.items[0].keys.len(), 1);
    test.edit().board.undo(true);
    test.click("+ Plan");
    assert_eq!(test.live().board.doc.cut.shots.len(), 1);
    test.click("Audio");
    if !test.labels.iter().any(|(t, _)| t == "Voix") {
        test.click("Pistes");
    }
    let pt = test.locate(r"audio\pas.wav");
    let lane = test.locate("Effets");
    drag(&mut test, pt, egui::pos2(450., lane.y), false);
    assert_eq!(
        test.live().board.doc.cut.shots[0].cues.len(),
        1,
        "{:?}",
        test.labels
    );
    test.click("Images");
    let pt = test.locate("cover.png");
    let lane = test.locate("1 plan");
    drag(&mut test, pt, egui::pos2(450., lane.y), false);
    assert!(test.live().board.doc.cut.shots[0].card.has_reference());
    test.edit().board.undo(false);
    assert!(!test.live().board.doc.cut.shots[0].card.has_reference());
    test.edit().board.undo(true);
    let live = test.edit();
    assert!(live.board.flush(&live.project));
    let saved = story::Board::open(&live.project, &live.rig, None).unwrap();
    assert!(saved.doc.cut.shots[0].card.has_reference());
    assert_eq!(saved.doc.pos.focus, Some(item.id));
    assert_eq!(saved.doc.cut.cast.items[0].keys[1].at, at);
    assert_eq!(saved.doc.cut.cast.items[0].keys[0].pos, item.keys[0].pos);
    assert_eq!(saved.doc.cut.shots[0].cues[0].file, "pas.wav");
    println!(
        "Actor {} · camera without cut · {:?}",
        item.name, item.keys[0].pos
    );
}
