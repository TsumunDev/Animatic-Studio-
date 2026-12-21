use super::*;

fn request() -> Request {
    Request {
        session: "12-4".into(),
        share_id: 1,
        scope: "b".repeat(64),
        cut_revision: 3,
        rig_revision: 7,
        shot_id: 1,
        camera_id: Some(8),
        roll: Some(8),
        motion: None,
        tracking: None,
    }
}
fn sample() -> Vec<Interval> {
    vec![
        Interval {
            linked: false,
            locked: false,
            second_actor: None,
            id: 1,
            start: 0,
            end_exclusive: 32,
            camera_id: 7,
            camera_revision: 1,
            end_camera_id: None,
            tracking: None,
            cue_count: 0,
            path: vec![],
            interpolation: None,
        },
        Interval {
            linked: false,
            locked: false,
            second_actor: None,
            id: 2,
            start: 32,
            end_exclusive: 58,
            camera_id: 9,
            camera_revision: 2,
            end_camera_id: None,
            tracking: None,
            cue_count: 0,
            path: vec![],
            interpolation: None,
        },
    ]
}

#[test]
fn offer_has_a_stable_identity_and_exact_boundaries() {
    let r = request();
    let cam = Camera {
        id: 8,
        name: "Reverse".into(),
        view: View::default(),
        locked: false,
        revision: 1,
    };
    let d = describe(&r, &sample(), std::slice::from_ref(&cam)).unwrap();
    assert_eq!(d.after(&r).unwrap(), 40);
    let mut offer = Offer {
        id: String::new(),
        request: r.clone(),
        delta: d,
        project: None,
    };
    offer.id = offer.key().unwrap();
    assert!(offer.valid());
    let mut items = vec![];
    enqueue(&mut items, offer.clone()).unwrap();
    enqueue(&mut items, offer.clone()).unwrap();
    assert_eq!(items.len(), 1);
    offer.request.roll = Some(7);
    assert!(!offer.valid());
    let mut moving = sample();
    moving[0].end_camera_id = Some(4);
    assert!(describe(&r, &moving, &[cam]).is_err());
    assert!(describe(&r, &sample(), &[]).is_err());
}

#[test]
fn reject_unknown_fields_empty_edits_and_out_of_bounds_rolls() {
    let mut r = request();
    let mut data = json!(r);
    data["path"] = json!("blocked");
    assert!(serde_json::from_value::<Request>(data).is_err());
    r.camera_id = None;
    for step in [0, -32, 26, i32::MAX, i32::MIN] {
        r.roll = Some(step);
        assert!(!r.valid() || describe(&r, &sample(), &[]).is_err());
    }
    r.roll = None;
    assert!(!r.valid());
    r.roll = Some(-31);
    assert_eq!(describe(&r, &sample(), &[]).unwrap().after(&r).unwrap(), 1);
    r.shot_id = 2;
    assert!(describe(&r, &sample(), &[]).is_err());
    r.share_id = 0;
    assert!(!r.valid());
}
