use super::*;
use crate::stage::performance::tests::valley;

fn camera() -> Camera {
    Camera {
        id: 3,
        revision: 1,
        locked: false,
        name: "Pont".into(),
        view: View {
            eye: [2954., 121., -990.],
            yaw: 179.,
            ..Default::default()
        },
    }
}
fn pair() -> Cut {
    let mut cut = Cut {
        cast: valley(),
        ..Default::default()
    };
    cut.push(camera());
    let shot = &mut cut.shots[0];
    shot.frames = 32;
    shot.tracking = Some(Tracking {
        actor: 1,
        mode: Follow::Aim,
        height: 1.5,
        lead: 0,
    });
    shot.composition = Some(model::Composition {
        second: Some(2),
        weight: [1., 1.],
        radii: [0.4; 2],
        transition: Some([6, 26]),
        ..Default::default()
    });
    cut
}
#[test]
fn two_targets_project_to_centre_in_both_formats_in_any_seek_order() {
    let cut = pair();
    cut.validate().unwrap();
    let reopened: Cut = serde_json::from_slice(&serde_json::to_vec(&cut).unwrap()).unwrap();
    assert_eq!(cut, reopened);
    let s = &cut.shots[0];
    let portrait = variant(s);
    for (t, w) in [(31, 1.), (6, 0.), (26, 1.), (16, 0.5), (0, 0.), (16, 0.5)] {
        let a = cut.cast.items[0].tracking_point(t, 1.5);
        let b = cut.cast.items[1].tracking_point(t, 1.5);
        let anchor = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * w);
        for shot in [s, &portrait] {
            let v = shot.directed(&reopened.cast, 0, t);
            let area = Rect::from_min_size(egui::Pos2::ZERO, vec2(1080. * v.aspect, 1080.));
            assert!(
                motion::project(v, anchor, area)
                    .unwrap()
                    .distance(area.center())
                    < 1.
            );
        }
        assert_eq!(cut.shot_view(0, t), reopened.shot_view(0, t));
    }
    assert_eq!(s.camera.view.aspect, 16. / 9.);
    assert_eq!(portrait.camera.view.aspect, 9. / 16.);
    let c = model::Composition {
        weight: [3., 1.],
        ..s.composition.unwrap()
    };
    assert_eq!(c.fraction(16), 0.25);
}
#[test]
fn invalid_handoffs_and_deleted_targets_refuse_before_edit() {
    let base = pair();
    let c = base.shots[0].composition.unwrap();
    for bad in [
        model::Composition {
            second: Some(1),
            ..c
        },
        model::Composition {
            second: Some(9999),
            ..c
        },
        model::Composition {
            transition: Some([9, 9]),
            ..c
        },
        model::Composition {
            transition: Some([6, 32]),
            ..c
        },
        model::Composition {
            weight: [0.; 2],
            ..c
        },
        model::Composition {
            radii: [-1., 1.],
            ..c
        },
    ] {
        let mut cut = base.clone();
        cut.shots[0].composition = Some(bad);
        assert!(cut.validate().is_err());
    }
    let mut cut = base.clone();
    cut.cast.items[1].visible = false;
    cut.validate().unwrap();
    assert_eq!(cut.shot_view(0, 20), base.shot_view(0, 20));
    cut.push(camera());
    let before = cut.clone();
    assert!(cut.roll(1, -6).is_err());
    assert_eq!(cut, before);
}
#[test]
fn presets_protect_locked_cameras_format_and_lens() {
    let mut source = Shot::new(1, camera());
    for kind in [Move::Crane, Move::Travel, Move::Pan, Move::Orbit] {
        let sketch = Sketch {
            kind,
            amount: 60.,
            distance: 4.,
        };
        let moved = sketch.build(&source).unwrap();
        assert_eq!(moved.camera, source.camera);
        for c in moved.cameras() {
            assert_eq!(c.view.aspect, source.camera.view.aspect);
            assert_eq!(c.view.fov, source.camera.view.fov);
        }
        if kind == Move::Orbit {
            assert_eq!(moved.path.len(), 4);
        }
        if kind == Move::Pan {
            assert_eq!(moved.view(71).yaw, -121.);
        }
        source.camera.locked = true;
        assert!(sketch.build(&source).is_err());
        source.camera.locked = false;
    }
    source.end = Some(camera());
    source.end.as_mut().unwrap().view.fov += 1.;
    assert!(Sketch::default().build(&source).is_err());
    source.end = None;
    source.frames = 2;
    assert!(
        Sketch {
            kind: Move::Orbit,
            amount: 90.,
            distance: 3.
        }
        .build(&source)
        .is_err()
    );
    source.frames = 1;
    assert!(Sketch::default().build(&source).is_err());
}
#[test]
fn old_tracking_serialization_and_world_target_survive_reopen() {
    let mut cut = pair();
    let s = &mut cut.shots[0];
    s.composition = None;
    let old = serde_json::to_value(&s).unwrap();
    assert!(old.get("composition").is_none() && old.get("occlusion").is_none());
    s.tracking = None;
    s.composition = Some(model::Composition {
        world: Some([2954., 125., -990.]),
        ..Default::default()
    });
    s.frames = 1;
    cut.validate().unwrap();
    assert_eq!(cut.shot_view(0, 0).pitch, -90.);
    let copy: Cut = serde_json::from_slice(&serde_json::to_vec(&cut).unwrap()).unwrap();
    assert_eq!(copy, cut);
}
