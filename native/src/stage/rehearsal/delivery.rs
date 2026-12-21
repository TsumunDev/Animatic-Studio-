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
