use super::super::motion;
use super::{
    BRAID, HEAD, LEFT_ARM, LEFT_LEG, Model, PELVIS, RIGHT_ARM, RIGHT_ELBOW, RIGHT_HAND, RIGHT_LEG,
    SCARF, TORSO,
};
use std::f32::consts::PI;

pub(super) fn animate(model: &mut Model, scout: bool, clip: usize, time: f32) {
    match clip {
        1 => {
            let phase = motion::phase(time, 2.5);
            model.rotate(
                TORSO,
                1.8 * phase.sin(),
                1.0 * phase.cos(),
                1.2 * phase.sin(),
            );
            model.rotate(
                HEAD,
                1.5 * phase.cos(),
                3.5 * phase.sin(),
                1.0 * phase.cos(),
            );
            model.rotate(RIGHT_ARM, phase.cos() * 1.9, 0.0, 3.0);
            model.rotate(LEFT_ARM, -phase.cos() * 1.4, 0.0, -3.0);
            if scout {
                model.rotate(SCARF, phase.sin() * 4.2, 0.0, 2.0);
                model.rotate(BRAID, phase.cos() * 3.0, 0.0, 0.0);
            }
        }
        2 | 3 => gait(model, scout, clip == 3, time),
        4 => {
            let raise = motion::wave_envelope(time);
            let swing = motion::phase(time - 0.35, 0.375).sin() * raise;
            model.rotate(TORSO, -3.0 * raise, 8.0 * raise, -5.0 * raise);
            model.rotate(HEAD, -5.0 * raise, -11.0 * raise, -5.0 * raise);
            model.rotate(RIGHT_ARM, -28.0 * raise, 0.0, 48.0 * raise);
            model.rotate(RIGHT_ELBOW, -18.0 * raise, 0.0, 89.0 * raise + 14.0 * swing);
            model.rotate(RIGHT_HAND, 6.0 * swing, 0.0, 12.0 * swing);
            model.rotate(LEFT_ARM, 2.0 * raise, 0.0, -7.0 * raise);
            if scout {
                model.rotate(SCARF, 2.0 * swing, 0.0, 3.0 * raise);
                model.rotate(BRAID, 2.2 * swing, 0.0, 2.0 * raise);
            }
        }
        5 => jump(model, scout, time),
        _ => {}
    }
}

fn gait(model: &mut Model, scout: bool, running: bool, time: f32) {
    let (period, stride, arm_swing, lean, knee_flex) = if running {
        (0.5, 43.0, 42.0, 13.0, 52.0)
    } else {
        (1.0, 25.0, 22.0, 3.5, 32.0)
    };
    let phase = motion::phase(time, period);
    let twist = phase.cos();
    model.rotate(
        TORSO,
        lean + 2.0 * (2.0 * phase).cos(),
        twist * 6.0,
        twist * 2.3,
    );
    model.rotate(PELVIS, 0.0, -twist * 3.5, 0.0);
    model.rotate(HEAD, -lean * 0.65, -twist * 3.3, -twist * 1.6);
    for (arm, leg, cycle, roll) in [
        (RIGHT_ARM, RIGHT_LEG, phase, 4.0),
        (LEFT_ARM, LEFT_LEG, phase + PI, -4.0),
    ] {
        let stride_phase = cycle.cos();
        let flex = cycle.sin().max(0.0);
        model.rotate(arm, -stride_phase * arm_swing, 0.0, roll);
        model.rotate(arm + 1, -(0.3 + 0.7 * flex) * (arm_swing + 4.0), 0.0, 0.0);
        model.rotate(leg, stride_phase * stride, 0.0, 0.0);
        model.rotate(leg + 1, flex * knee_flex, 0.0, 0.0);
        model.rotate(
            leg + 2,
            -(stride_phase * stride + flex * knee_flex) * 0.72,
            0.0,
            0.0,
        );
    }
    if scout {
        model.rotate(
            SCARF,
            lean * 1.4 + (2.0 * phase - 0.7).sin() * 8.0,
            0.0,
            -twist * 3.0,
        );
        model.rotate(
            BRAID,
            lean * 0.55 + (2.0 * phase - 0.4).sin() * 6.0,
            0.0,
            twist * 3.0,
        );
    }
}

fn jump(model: &mut Model, scout: bool, time: f32) {
    let jump = motion::Jump::at(time, 0.74);
    model.lift = jump.lift;
    model.rotate(
        TORSO,
        20.0 * jump.bend - 6.0 * jump.air,
        3.0 * jump.air,
        0.0,
    );
    model.rotate(HEAD, -13.0 * jump.bend + 4.0 * jump.air, 0.0, 0.0);
    for (arm, leg, side) in [(RIGHT_ARM, RIGHT_LEG, 1.0), (LEFT_ARM, LEFT_LEG, -1.0)] {
        model.rotate(
            arm,
            31.0 * jump.gather - (100.0 + side * 9.0) * jump.air,
            0.0,
            7.0 * side * jump.air,
        );
        model.rotate(arm + 1, -24.0 * jump.air - 12.0 * jump.bend, 0.0, 0.0);
        let thigh = -29.0 * jump.bend - (9.0 + side * 12.0) * jump.air;
        let knee = 58.0 * jump.bend + (23.0 + side * 10.0) * jump.air;
        model.rotate(leg, thigh, 0.0, 0.0);
        model.rotate(leg + 1, knee, 0.0, 0.0);
        model.rotate(leg + 2, -(thigh + knee) + 10.0 * jump.air, 0.0, 0.0);
    }
    if scout {
        model.rotate(
            SCARF,
            27.0 * jump.air - 13.0 * jump.bend,
            0.0,
            5.0 * jump.air,
        );
        model.rotate(BRAID, 18.0 * jump.air - 8.0 * jump.bend, 0.0, 0.0);
    }
}
