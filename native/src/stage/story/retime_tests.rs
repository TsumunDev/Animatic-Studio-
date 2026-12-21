use super::*;
use crate::stage::performance::tests::valley;

fn fixture() -> Board {
    let cameras = (1..=6)
        .map(|id| Camera {
            id,
            name: format!("Caméra {id}"),
            view: View::default(),
            locked: false,
            revision: 1,
        })
        .collect::<Vec<_>>();
    let mut b = super::super::tests::example(&cameras);
    b.doc.cut.cast = valley();
    b.doc.pos.range = Some([144, 192]);
    b.doc.pos.repeat = true;
    b
}

#[test]
#[ignore = "GX_CAST_DEMO disposable river project"]
fn river_move_both_ways_on_a_checkpoint() {
    use crate::stage::{Rig, View};
    let (p, f) = crate::stage::performance::tests::project();
    let rig = Rig::open(&p, &f, View::default()).unwrap();
    let mut board = Board::open(&p, &rig, None).unwrap();
    let cut = board.doc.cut.clone();
    assert_eq!(cut.total(), 432);
    for linked in [false, true] {
        board.move_shot(0, 1, linked);
        assert_eq!(board.doc.cut.shots[0], cut.shots[1]);
        assert_eq!(board.doc.cut.shots[1], cut.shots[0]);
        assert_eq!(board.doc.cut.start(2), 168);
        assert_eq!(board.doc.cut.cast != cut.cast, linked);
        board.undo(false);
        assert_eq!(board.doc.cut, cut);
    }
}

#[test]
fn shift_gesture_and_roll_once_reopen_undo_redo() {
    let mut b = fixture();
    let original = b.doc.cut.clone();
    let pos = b.doc.pos.clone();
    b.rehearse_timing(3, 12, 1).unwrap();
    let after = &b.doc.cut;
    assert_eq!(after.start(2), 180);
    assert_eq!(after.total(), 432);
    assert_eq!(after.locate(168), Some((1, 96)));
    assert_eq!(after.shots[2].cues[0].absolute(180), 168);
    assert_eq!(after.marks, original.marks);
    assert_eq!(after.cast.items[1..], original.cast.items[1..]);
    assert_eq!(after.cast.items[0].keys[3].at, 180);
    assert_eq!(
        after.cast.items[0].keys[3].phase(180),
        original.cast.items[0].keys[3].phase(168)
    );
    assert_eq!(b.doc.pos.range, pos.range);
    let changed = after.clone();
    let path = std::env::temp_dir().join(format!(
        "gx-timing-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&path).unwrap();
    let root = crate::project::canonical(&path).unwrap();
    b.doc.publish(&root).unwrap();
    let loaded = Document::load(&root, "test").unwrap();
    assert_eq!(loaded.cut, changed);
    assert_eq!(loaded.pos, b.doc.pos);
    std::fs::remove_file(root.join("storyboard-test.json")).unwrap();
    std::fs::remove_dir(root).unwrap();
    b.undo(false);
    assert_eq!(b.doc.cut, original);
    assert_eq!(b.doc.pos, pos);
    b.undo(true);
    assert_eq!(b.doc.cut, changed);
}

#[test]
fn shorten_preserve_keys_outside_or_shift_only_the_affected_actor() {
    let mut b = fixture();
    let actor = &mut b.doc.cut.cast.items[0];
    let mut key = actor.keys.last().unwrap().clone();
    key.at = 431;
    actor.keys.push(key);
    let before = b.doc.cut.clone();
    let mut plan = Plan::new(
        &before,
        &b.doc.pos,
        Change::Duration {
            shot: 6,
            frames: 40,
        },
    )
    .unwrap();
    let (preserved, _) = b.timing_preview(&plan).unwrap();
    assert_eq!(preserved.total(), 400);
    assert_eq!(preserved.cast, before.cast);
    plan.actors.insert(1);
    let preview = b.timing_preview(&plan).unwrap();
    assert_eq!(preview.0.cast.items[0].keys.last().unwrap().at, 399);
    assert_eq!(preview.0.cast.items[1..], before.cast.items[1..]);
    b.apply_timing(&plan, &preview).unwrap();
    assert_eq!(b.doc.cut, preview.0);
    b.undo(false);
    assert_eq!(b.doc.cut, before);
}

#[test]
fn collision_locked_dependency_and_stale_preview_never_change_part_of_a_cut() {
    let mut b = fixture();
    let before = b.doc.cut.clone();
    assert!(b.rehearse_timing(3, -12, 1).unwrap_err().contains("156"));
    assert_eq!(b.doc.cut, before);
    let mut plan = Plan::new(&before, &b.doc.pos, Change::Keys).unwrap();
    plan.actors.extend([1, 2]);
    plan.span = [216, 217];
    plan.offset = 48;
    assert!(b.timing_preview(&plan).unwrap_err().contains("264"));
    assert_eq!(b.doc.cut, before);
    plan.offset = 4;
    let expected = b.timing_preview(&plan).unwrap();
    assert_eq!(expected.0.cast.items[3], before.cast.items[3]);
    let mut json = serde_json::to_value(&before.cast).unwrap();
    json["items"][3]["locked"] = serde_json::json!(true);
    b.doc.cut.cast = serde_json::from_value(json).unwrap();
    assert!(b.timing_preview(&plan).unwrap_err().contains("Colis"));
    b.doc.cut = before;
    b.doc.cut.shots[0].notes.push('x');
    assert!(b.apply_timing(&plan, &expected).is_err());
    assert_eq!(b.doc.cut.shots[0].notes, "x");
    assert!(b.undo.is_empty());
}

#[test]
fn selected_transposition_preserves_the_unselected_performance_and_attached_item() {
    let mut b = fixture();
    let before = b.doc.cut.clone();
    let mut plan = Plan::new(&before, &b.doc.pos, Change::Move { shot: 3, to: 4 }).unwrap();
    plan.actors.insert(2);
    let preview = b.timing_preview(&plan).unwrap();
    b.apply_timing(&plan, &preview).unwrap();
    let after = &b.doc.cut;
    assert_eq!(after.shots[3].id, 3);
    assert_eq!(after.shots[3].cues[0].absolute(after.start(3)), 168);
    assert_eq!(after.cast.items[0], before.cast.items[0]);
    assert_ne!(after.cast.items[1], before.cast.items[1]);
    assert_eq!(after.cast.items[2..], before.cast.items[2..]);
    assert_eq!(
        after.cast.items[1].context(168).clip,
        before.cast.items[1].context(216).clip
    );
    b.undo(false);
    assert_eq!(b.doc.cut, before);
}

#[test]
fn duration_rejects_trim_overflow_and_truncated_media_before_touching_keys() {
    let mut b = fixture();
    b.doc.cut.shots[5].source =
        Some(serde_json::from_str(r#"{"path":"frames/take0001.png","frames":104}"#).unwrap());
    b.doc.cut.shots[5].trim = 32;
    b.doc.cut.shots[5].cues.push(Cue {
        track: 0,
        label: "Contact".into(),
        at: 55,
        locked: false,
        file: String::new(),
    });
    b.doc.cut.validate().unwrap();
    let before = b.doc.cut.clone();
    for frames in [40, 73] {
        let plan = Plan::new(&before, &b.doc.pos, Change::Duration { shot: 6, frames }).unwrap();
        assert!(b.timing_preview(&plan).is_err());
    }
    let valid = Plan::new(
        &before,
        &b.doc.pos,
        Change::Duration {
            shot: 6,
            frames: 56,
        },
    )
    .unwrap();
    let (after, _) = b.timing_preview(&valid).unwrap();
    assert_eq!(after.shots[5].trim, 32);
    assert_eq!(after.shots[5].cues[0].absolute(360), 415);
    assert_eq!(after.total(), 416);
    assert_eq!(b.doc.cut, before);
    assert!(b.undo.is_empty());
}

#[test]
fn gesture_alone_moves_four_frames_without_touching_the_cut() {
    let mut b = fixture();
    let original = b.doc.cut.clone();
    let mut plan = Plan::new(&original, &b.doc.pos, Change::Keys).unwrap();
    plan.actors.insert(1);
    plan.span = [168, 169];
    plan.offset = 4;
    let preview = b.timing_preview(&plan).unwrap();
    assert_eq!(preview.0.shots, original.shots);
    assert_eq!(preview.0.cast.items[0].keys[3].at, 172);
    assert_eq!(preview.0.cast.items[0].keys[3].phase(172), 0);
    assert_eq!(preview.0.cast.items[1..], original.cast.items[1..]);
    b.apply_timing(&plan, &preview).unwrap();
    assert_eq!(b.doc.pos.head, 172);
    b.undo(false);
    assert_eq!(b.doc.cut, original);
}
