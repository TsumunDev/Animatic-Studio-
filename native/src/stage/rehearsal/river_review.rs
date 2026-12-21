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
