use super::*;

fn export(test: &mut Rehearsal, success: bool) {
    test.click("Revue");
    test.click("MP4 avec sons témoins");
    let start = Instant::now();
    loop {
        test.tick(vec![]);
        if !test.live().exchange_busy() {
            break;
        }
        assert!(start.elapsed().as_secs() < 90);
        thread::sleep(Duration::from_millis(10));
    }
    test.tick(vec![]);
    let error = test
        .labels
        .iter()
        .find(|(t, _)| t.contains("Contrôle Java"));
    println!(
        "Export {success} · {:?}",
        test.labels.iter().take(11).collect::<Vec<_>>()
    );
    assert_eq!(error.is_none(), success);
}

#[test]
#[ignore = "Fresh profile, Chouette project copy, GPU, Python and FFmpeg"]
fn rehearse_delivery() {
    let original = PathBuf::from(env::var_os("GX_SHOT_DEMO").unwrap());
    let mut test = Rehearsal::open_copy(&original);
    let root = test.profile.join("Cast");
    fs::copy(original.join("cover.png"), root.join("cover.png")).unwrap();
    test.edit().board.edit(false, |cut, pos| {
        let s = &mut cut.shots[0];
        let [x, y, z] = cut.cast.items[0].keys[0].pos;
        let mut player = performance::tests::valley().items.remove(0);
        player.id = cut.cast.items[0].id;
        player.keys.truncate(2);
        player.keys[0].pos = [x - 0.4, y + 12., z];
        player.keys[1].pos = [x + 0.4, y + 12., z];
        player.keys[0].clip = 2;
        cut.cast.items[0] = player;
        s.camera.view.eye = [x, y + 13., z - 4.];
        s.camera.view.yaw = 0.;
        s.camera.view.pitch = 0.;
        s.camera.view.fov = 34.;
        s.frames = 24;
        s.cues[0].at = 12;
        s.cues[0].locked = true;
        let mut b = s.clone();
        b.id = cut.next;
        b.camera.view.eye[0] += 0.18;
        b.cues.clear();
        cut.next += 1;
        cut.shots.push(b);
        pos.head = 12;
        Ok(())
    });
    println!(
        "Cycles {:?}",
        test.live().scene.atlas().cycles.keys().collect::<Vec<_>>()
    );
    test.click("Animatique");
    test.click("EN");
    assert_eq!(test.live().board.doc.cut.language(), "EN");
    let deliveries = || {
        fs::read_dir(&root)
            .unwrap()
            .flatten()
            .filter(|e| e.path().join("plans.json").is_file())
            .flat_map(|e| fs::read_dir(e.path()).unwrap().flatten())
            .filter(|e| e.path().join("livraison.json").is_file())
            .map(|e| e.path())
            .collect::<Vec<_>>()
    };
    export(&mut test, true);
    let first = deliveries();
    assert_eq!(first.len(), 1);
    let manifest = first[0].join("livraison.json");
    let saved = fs::read(&manifest).unwrap();
    test.edit().board.edit(false, |cut, _| {
        let v = &mut cut.shots[1].camera.view;
        v.pitch = 85.;
        v.eye[1] += 24.;
        v.fov = 90.;
        Ok(())
    });
    export(&mut test, false);
    assert_eq!(test.live().board.doc.pos.head, 24);
    assert_eq!(deliveries(), first);
    test.edit().board.undo(false);
    export(&mut test, true);
    assert_eq!(deliveries().len(), 2);
    assert_eq!(fs::read(manifest).unwrap(), saved);
    let live = test.edit();
    assert!(live.board.flush(&live.project));
    let reopened = story::Board::open(&live.project, &live.rig, None).unwrap();
    assert_eq!(reopened.doc.cut, live.board.doc.cut);
}

#[test]
#[ignore = "Fresh profile, Chouette project copy and GPU"]
fn rehearse_directing() {
    let original = PathBuf::from(env::var_os("GX_SHOT_DEMO").unwrap());
    let mut test = Rehearsal::open_copy(&original);
    {
        let live = test.edit();
        let [x, y, z] = live.board.doc.cut.cast.items[0].keys[0].pos;
        let mut actor = performance::tests::valley().items.remove(0);
        actor.keys.truncate(1);
        actor.keys[0].pos = [x, y + 12., z];
        actor.keys[0].clip = 2;
        let front = View {
            eye: [x, y + 13., z - 5.],
            yaw: 0.,
            pitch: 0.,
            fov: 48.,
            aspect: 16. / 9.,
            ..View::default()
        };
        let away = View { yaw: 180., ..front };
        let front_id = live.rig.add(front).unwrap();
        let away_id = live.rig.add(away).unwrap();
        assert_ne!(front_id, away_id);
        let away = live.rig.cameras.last().unwrap().clone();
        live.rig.save().unwrap();
        live.sync();
        live.board.edit(false, |cut, pos| {
            let s = &mut cut.shots[0];
            s.camera = away;
            s.frames = 24;
            s.cues[0].at = 12;
            s.cues[0].locked = true;
            cut.cast.items = vec![actor];
            pos.head = 12;
            Ok(())
        });
        live.editor.select(1);
        assert!(live.board.flush(&live.project));
    }
    test.click("Storyboard");
    test.click("Réalisation");
    test.click("Révéler le sujet à la coupe");
    let before = test.live().board.doc.cut.clone();
    test.click("Proposer un cadrage");
    test.click("Portrait");
    test.click("Paysage");
    assert_eq!(test.live().board.doc.cut, before);
    test.click("Appliquer au brouillon");
    assert_eq!(test.live().board.doc.cut.shots.len(), 2);
    assert_eq!(test.live().board.doc.cut.start(1), 12);
    assert_eq!(test.live().board.doc.cut.shots[1].cues[0].at, 12);
    assert_eq!(test.live().board.doc.cut.cast, before.cast);
    test.edit().board.undo(false);
    let restored = &test.live().board.doc.cut;
    assert!(restored.next > before.next);
    assert_eq!(restored.shots, before.shots);
    assert_eq!(restored.cast, before.cast);
    assert_eq!(restored.marks, before.marks);
    test.edit().board.undo(true);
    let live = test.edit();
    assert!(live.board.flush(&live.project));
    let reopened = story::Board::open(&live.project, &live.rig, None).unwrap();
    assert_eq!(reopened.doc.cut, live.board.doc.cut);
    assert_eq!(reopened.doc.cut.locate(11), Some((0, 11)));
    assert_eq!(reopened.doc.cut.locate(12), Some((1, 0)));
}

#[test]
#[ignore = "Real terrain copy, fresh profile and GPU"]
fn rehearse_actor_route_across_cut() {
    let source = PathBuf::from(env::var_os("GX_SHOT_DEMO").unwrap());
    let mut test = Rehearsal::open_copy(&source);
    let live = test.edit();
    let [base_x, _, base_z] = live.floor.origin;
    let (a, b) = (2..24)
        .flat_map(|x| (2..24).map(move |z| (x, z)))
        .find_map(|(x, z)| {
            let [x, z] = [f64::from(base_x + x) + 0.5, f64::from(base_z + z) + 0.5];
            let y = live.floor.ground(x, z)?;
            let level = (1..=6).all(|i| live.floor.ground(x + f64::from(i) / 4., z) == Some(y));
            level.then_some(([x, y, z], [x + 1.5, y, z]))
        })
        .expect("walkable patch in the copied scene");
    let mut actor = performance::tests::valley().items.remove(0);
    actor.keys.truncate(1);
    actor.keys[0].pos = a;
    let id = actor.id;
    live.board.edit(false, |cut, pos| {
        assert!(cut.shots.len() > 1);
        cut.cast.items = vec![actor];
        cut.shots[0].frames = 12;
        cut.shots[1].frames = 36;
        pos.head = 0;
        Ok(())
    });
    live.editor.select(id);
    let before = test.live().board.doc.cut.clone();
    test.tick(vec![]);
    test.click("Jeu · trajet et regard");
    test.click("Choisir une destination");
    let end = test.edit().seed_test_route(b).unwrap();
    assert!(end > 12);
    test.tick(vec![]);
    test.click("Appliquer le trajet");
    let moved = test.live().board.doc.cut.clone();
    assert_eq!(moved.cast.items[0].context(end).position, b);
    assert_ne!(moved.cast.items[0].context(13).position, a);
    test.edit().board.edit(false, |cut, _| cut.roll(1, -1));
    assert_eq!(test.live().board.doc.cut.cast, moved.cast);
    test.edit().board.undo(false);
    assert_eq!(test.live().board.doc.cut, moved);
    test.edit().board.undo(false);
    assert_eq!(test.live().board.doc.cut, before);
    test.edit().board.undo(true);
    let live = test.edit();
    let project = live.project.clone();
    assert!(live.board.flush(&project));
    let frame = project.state().unwrap().draft.unwrap();
    assert!(test.stage.navigate(None));
    test.stage
        .enter(&project, &frame, MaterialColors::default())
        .unwrap();
    let pending = test.stage.pending.take().unwrap();
    test.stage.finish(pending).unwrap();
    assert_eq!(test.live().board.doc.cut.cast, moved.cast);
}
