use super::{ACTORS, CLIPS, Model, NAMES, sample};
use std::collections::BTreeSet;

fn bounds(model: &Model) -> ([f32; 3], [f32; 3]) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for cube in &model.cubes {
        for axis in 0..3 {
            min[axis] = min[axis].min(cube.center[axis] - cube.size[axis] / 2.0);
            max[axis] = max[axis].max(cube.center[axis] + cube.size[axis] / 2.0);
        }
    }
    (min, max)
}

fn same_pose(first: &Model, second: &Model) -> bool {
    (first.lift - second.lift).abs() < 1e-4
        && first.bones.iter().zip(&second.bones).all(|(a, b)| {
            a.rotation
                .iter()
                .zip(b.rotation)
                .all(|(a, b)| (a - b).abs() < 1e-4)
        })
}

#[test]
fn catalog_binds_to_feet_and_bounded_topological_rigs() {
    assert_eq!(NAMES.len(), 7);
    assert_eq!(ACTORS, 3);
    assert_eq!(CLIPS.len(), 6);
    for index in 0..NAMES.len() {
        let model = sample(index, 0, 0.0);
        assert!((1..=140).contains(&model.cubes.len()));
        assert!((1..=24).contains(&model.bones.len()));
        let mut names = BTreeSet::new();
        for (index, bone) in model.bones.iter().enumerate() {
            assert!(names.insert(bone.name.as_str()));
            assert!(bone.pivot.iter().all(|value| value.is_finite()));
            assert_eq!(bone.rotation, [0.0; 3]);
            if index == 0 {
                assert_eq!(bone.parent, None);
                assert_eq!(bone.pivot, [0.0; 3]);
            } else {
                assert!(bone.parent.is_some_and(|parent| parent < index));
            }
        }
        for cube in &model.cubes {
            assert!(cube.bone < model.bones.len());
            assert!(cube.center.iter().all(|value| value.is_finite()));
            assert!(
                cube.size
                    .iter()
                    .all(|value| value.is_finite() && *value > 0.0)
            );
        }
        let (min, max) = bounds(&model);
        assert_eq!(min[1], 0.0);
        if index < 2 {
            assert_eq!(model.bones[6].name, "right_hand");
            assert!((1.9..2.1).contains(&max[1]));
        }
        if index == 6 {
            assert_eq!(min, [-0.5, 0.0, -0.5]);
            assert_eq!(max, [0.5, 1.0, 0.5]);
        }
    }
}

#[test]
fn loop_phases_are_seamless_and_sampling_is_deterministic_at_24_fps() {
    for actor in 0..ACTORS {
        let neutral = sample(actor, 0, 0.0);
        for (clip, frames) in [(1, 60), (2, 24), (3, 12)] {
            for frame in 0..frames {
                let time = frame as f32 / 24.0;
                let pose = sample(actor, clip, time);
                assert_eq!(pose, sample(actor, clip, time));
                assert_eq!(pose.cubes, neutral.cubes);
                assert!(same_pose(
                    &pose,
                    &sample(actor, clip, time + frames as f32 / 24.0)
                ));
            }
            assert!(!same_pose(
                &sample(actor, clip, 0.0),
                &sample(actor, clip, 0.25 * frames as f32 / 24.0)
            ));
        }
    }
}

#[test]
fn one_shots_settle_and_props_ignore_clips() {
    for actor in 0..ACTORS {
        let neutral = sample(actor, 0, 0.0);
        for (clip, duration) in [(4, 2.0), (5, 1.0)] {
            assert!(same_pose(&sample(actor, clip, 0.0), &neutral));
            assert!(!same_pose(&sample(actor, clip, duration / 2.0), &neutral));
            assert!(same_pose(&sample(actor, clip, duration), &neutral));
            assert!(same_pose(&sample(actor, clip, 100.0), &neutral));
        }
        assert!(sample(actor, 5, 12.0 / 24.0).lift > 0.55);
    }
    for prop in ACTORS..NAMES.len() {
        let neutral = sample(prop, 0, 0.0);
        for clip in 0..CLIPS.len() {
            assert_eq!(sample(prop, clip, 0.5), neutral);
        }
    }
}
