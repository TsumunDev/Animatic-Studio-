use super::*;

#[test]
fn bilingual_take_is_local_and_revalidated() {
    let mut b = bridge();
    let fr = b.doc.cut.clone();
    b.edit(false, |cut, pos| {
        cut.switch_film(pos);
        Ok(())
    });
    assert_eq!(b.doc.cut.language(), "EN");
    let root = std::env::temp_dir().join(format!(
        "voice-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    fs::create_dir(root.join("audio")).unwrap();
    let voice = root.join("audio/line.wav");
    fs::write(&voice, audio::wav(1, 8000, 8, &vec![128; 24000])).unwrap();
    let take = profiles::Take::read(&root, "line.wav", 0).unwrap();
    b.doc.cut.shots[2].card.candidate = Some(take.clone());
    assert_eq!(b.doc.cut.total(), 432);
    let next = b.doc.cut.shots[2].propose_take(168).unwrap();
    assert_eq!(next.frames, 72);
    assert_eq!(next.cues[0].absolute(168), 168);
    b.edit(false, |cut, _| {
        cut.shots[2] = next;
        Ok(())
    });
    assert_eq!(b.doc.cut.total(), 456);
    b.doc.publish(&root).unwrap();
    let mut doc = Document::load(&root, "test").unwrap();
    assert_eq!(doc.cut.language(), "EN");
    doc.cut.switch_film(&mut doc.pos);
    assert_eq!(doc.cut.shots, fr.shots);
    assert_eq!(doc.cut.language(), "FR");
    doc.cut.switch_film(&mut doc.pos);
    assert_eq!(doc.cut, b.doc.cut);
    fs::write(&voice, audio::wav(1, 8000, 8, &vec![129; 24000])).unwrap();
    assert!(take.verify(&root).is_err());
    b.undo(false);
    assert_eq!(b.doc.cut.total(), 432);
    assert!(b.doc.cut.shots[2].card.candidate.is_some());
    fs::remove_file(voice).unwrap();
    fs::remove_dir(root.join("audio")).unwrap();
    fs::remove_file(root.join("storyboard-test.json")).unwrap();
    fs::remove_dir(root).unwrap();
}

#[test]
fn clip_move_keeps_the_receiving_root_and_other_tracks() {
    let mut cast = crate::stage::performance::tests::valley();
    let before = cast.clone();
    assert!(cast.transfer_clip(1, 2, 168, 50, 432).is_err());
    assert_eq!(cast, before);
    let mut actor = cast.items[0].clone();
    actor.id = cast.next;
    cast.next += 1;
    actor.keys.truncate(1);
    actor.keys[0].pos[0] += 20.;
    let pos = actor.keys[0].pos;
    let id = actor.id;
    cast.items.push(actor);
    assert_eq!(cast.transfer_clip(1, id, 168, 50, 432).unwrap(), 98);
    cast.validate().unwrap();
    let target = cast.items.last().unwrap();
    assert!(target.keys.iter().all(|k| k.pos == pos));
    assert_eq!(target.keys[1].clip, 4);
    assert_eq!(target.keys[1].phase(50), 0);
    assert_eq!(target.keys[2].at, 98);
    assert_eq!(target.keys[2].clip, target.keys[0].clip);
    assert_eq!(cast.items[1], before.items[1]);
}

#[test]
fn drag_preview_escape_release_and_nudge_share_one_roll() {
    let mut b = bridge();
    let original = b.doc.cut.clone();
    let ctx = egui::Context::default();
    let origin = std::cell::Cell::new(egui::Pos2::ZERO);
    let draw = |b: &mut Board, events| {
        ctx.run_ui(
            egui::RawInput {
                focused: true,
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(980., 400.))),
                events,
                ..Default::default()
            },
            |ui| {
                origin.set(ui.next_widget_position());
                b.track_strip(ui, Path::new("."), 432, 864., 68.);
            },
        )
        .drop_without_applying_deltas();
    };
    let pointer = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    let press = |key, modifiers| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    draw(&mut b, vec![]);
    let start = origin.get() + vec2(336., 43.);
    let target = origin.get() + vec2(324., 43.);
    for cancel in [true, false] {
        draw(
            &mut b,
            vec![egui::Event::PointerMoved(start), pointer(start, true)],
        );
        draw(&mut b, vec![egui::Event::PointerMoved(target)]);
        assert!(b.preview_roll(2).is_some());
        assert_eq!(b.doc.cut, original);
        if cancel {
            draw(&mut b, vec![press(Key::Escape, egui::Modifiers::NONE)])
        }
        draw(&mut b, vec![pointer(target, false)]);
        if cancel {
            assert!(b.undo.is_empty());
            assert_eq!(b.doc.cut, original)
        }
    }
    assert_eq!(b.undo.len(), 1);
    assert_eq!(b.doc.cut.start(2), 162);
    assert_eq!(b.doc.cut.shots[2].cues[0].absolute(162), 168);
    let modifiers = egui::Modifiers::ALT;
    ctx.run_ui(
        egui::RawInput {
            events: vec![
                egui::Event::ModifiersChanged(modifiers),
                press(Key::ArrowRight, modifiers),
            ],
            ..Default::default()
        },
        |ui| b.keys(ui.ctx(), Path::new("."), true),
    )
    .drop_without_applying_deltas();
    assert_eq!(b.doc.cut.start(2), 163);
    b.undo(false);
    b.undo(false);
    assert_eq!(b.doc.cut, original);
}
