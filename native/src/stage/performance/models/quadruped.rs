use super::{Color, Model, motion};
use std::f32::consts::PI;

const BODY: usize = 1;
const HEAD: usize = 2;
const EAR_R: usize = 3;
const EAR_L: usize = 4;
const TAIL: usize = 5;
const TAIL_MIDDLE: usize = 6;
const TAIL_TIP: usize = 7;
const FRONT_R: usize = 8;
const FRONT_L: usize = 10;
const HIND_R: usize = 12;
const HIND_L: usize = 14;

const FUR: Color = [93, 124, 92];
const FUR_LIGHT: Color = [137, 161, 106];
const DARK_FUR: Color = [59, 83, 73];
const CHEST: Color = [220, 202, 158];
const TOES: Color = [177, 160, 122];
const INK: Color = [40, 47, 46];
const GOLD: Color = [235, 181, 78];
const EAR_PINK: Color = [158, 103, 99];

const RIG: [(&str, Option<usize>, [f32; 3]); 16] = [
    ("root", None, [0.0, 0.0, 0.0]),
    ("body", Some(0), [0.0, 8.3, 0.0]),
    ("head", Some(BODY), [0.0, 10.1, 5.1]),
    ("right_ear", Some(HEAD), [2.4, 14.28, 6.7]),
    ("left_ear", Some(HEAD), [-2.4, 14.28, 6.7]),
    ("tail", Some(BODY), [0.0, 9.0, -7.65]),
    ("tail_middle", Some(TAIL), [0.0, 11.55, -12.02]),
    ("tail_tip", Some(TAIL_MIDDLE), [0.0, 12.1, -17.32]),
    ("front_right", Some(BODY), [2.2, 7.65, 4.42]),
    ("front_right_paw", Some(FRONT_R), [2.2, 3.17, 4.42]),
    ("front_left", Some(BODY), [-2.2, 7.65, 4.42]),
    ("front_left_paw", Some(FRONT_L), [-2.2, 3.17, 4.42]),
    ("hind_right", Some(BODY), [2.16, 7.42, -4.85]),
    ("hind_right_paw", Some(HIND_R), [2.16, 3.65, -5.76]),
    ("hind_left", Some(BODY), [-2.16, 7.42, -4.85]),
    ("hind_left_paw", Some(HIND_L), [-2.16, 3.65, -5.76]),
];

pub(super) fn sample(clip: usize, time: f32) -> Model {
    let mut model = Model::new();
    for (name, parent, pivot) in RIG {
        model.bone(name, parent, pivot);
    }
    model.cuboid(BODY, [-3.23, 5.9, -7.72], [3.23, 10.83, 5.7], FUR);
    model.cuboid(BODY, [-2.87, 10.35, -6.99], [2.87, 11.78, 4.31], FUR_LIGHT);
    model.cuboid(BODY, [-2.81, 5.52, -5.68], [2.81, 7.15, 5.84], CHEST);
    model.cuboid(BODY, [-3.02, 6.8, 3.66], [3.02, 11.88, 6.81], FUR);
    model.cuboid(BODY, [-2.52, 5.85, 5.45], [2.52, 10.93, 7.08], CHEST);
    model.cuboid(BODY, [-2.08, 7.55, 6.95], [2.08, 10.26, 7.7], CHEST);
    model.cuboid(BODY, [-2.6, 10.39, -7.3], [2.6, 11.32, -4.62], DARK_FUR);
    for side in [-1.0_f32, 1.0] {
        for (height, rear) in [(9.29, -5.52), (8.5, -4.15), (9.13, -2.91)] {
            let x = side * 3.23;
            model.cuboid(
                BODY,
                [x - 0.12, height, rear],
                [x + 0.12, height + 0.62, rear + 0.8],
                FUR_LIGHT,
            );
        }
    }
    head(&mut model);
    tail(&mut model);
    legs(&mut model);
    animate(&mut model, clip, time);
    model
}

fn head(model: &mut Model) {
    model.cuboid(HEAD, [-3.65, 9.55, 4.66], [3.65, 14.45, 10.26], FUR);
    model.cuboid(HEAD, [-3.3, 13.97, 5.11], [3.3, 15.01, 9.39], FUR_LIGHT);
    model.cuboid(HEAD, [-1.18, 12.25, 10.16], [1.18, 14.26, 10.44], FUR_LIGHT);
    model.cuboid(HEAD, [-3.77, 9.62, 7.72], [3.77, 11.59, 10.36], CHEST);
    model.cuboid(HEAD, [-2.61, 9.44, 9.78], [2.61, 12.45, 11.55], CHEST);
    model.cuboid(HEAD, [-1.75, 9.67, 11.35], [1.75, 11.86, 13.3], CHEST);
    model.cuboid(HEAD, [-1.24, 10.72, 12.65], [1.24, 11.78, 13.66], INK);
    model.cuboid(
        HEAD,
        [-0.76, 11.37, 13.15],
        [0.06, 11.83, 13.62],
        [84, 99, 90],
    );
    model.cuboid(HEAD, [-1.35, 10.01, 13.24], [1.35, 10.24, 13.41], DARK_FUR);
    for (sign, ear) in [(1.0, EAR_R), (-1.0, EAR_L)] {
        let detail = |model: &mut Model, bone, mut low: [f32; 3], mut high: [f32; 3], color| {
            if sign < 0.0 {
                (low[0], high[0]) = (-high[0], -low[0]);
            }
            model.cuboid(bone, low, high, color);
        };
        detail(
            model,
            HEAD,
            [1.37, 11.8, 10.19],
            [3.34, 13.29, 10.55],
            DARK_FUR,
        );
        detail(
            model,
            HEAD,
            [1.49, 12.01, 10.51],
            [2.99, 12.98, 10.68],
            GOLD,
        );
        detail(model, HEAD, [1.86, 11.98, 10.67], [2.32, 12.98, 10.78], INK);
        detail(
            model,
            HEAD,
            [1.9, 12.57, 10.76],
            [2.18, 12.86, 10.83],
            [244, 230, 178],
        );
        detail(
            model,
            HEAD,
            [1.33, 13.35, 10.18],
            [3.11, 13.71, 10.5],
            FUR_LIGHT,
        );
        detail(model, HEAD, [3.22, 10.57, 9.76], [3.85, 11.26, 10.7], CHEST);

        detail(
            model,
            ear,
            [1.26, 14.14, 5.83],
            [3.6, 16.66, 8.38],
            DARK_FUR,
        );
        detail(
            model,
            ear,
            [1.79, 16.5, 6.03],
            [3.46, 18.12, 8.11],
            DARK_FUR,
        );
        detail(
            model,
            ear,
            [2.25, 17.98, 6.22],
            [3.34, 18.74, 7.98],
            DARK_FUR,
        );
        detail(
            model,
            ear,
            [1.63, 14.79, 8.33],
            [3.19, 16.46, 8.59],
            EAR_PINK,
        );
        detail(
            model,
            ear,
            [2.09, 16.33, 8.07],
            [3.08, 17.37, 8.36],
            EAR_PINK,
        );
    }
    model.cuboid(EAR_L, [-3.69, 14.74, 7.03], [-3.53, 15.6, 7.76], GOLD);
}

fn tail(model: &mut Model) {
    model.cuboid(TAIL, [-1.63, 7.76, -9.89], [1.63, 10.51, -7.38], DARK_FUR);
    model.cuboid(TAIL, [-1.91, 8.8, -12.47], [1.91, 11.87, -9.26], FUR);
    model.cuboid(
        TAIL_MIDDLE,
        [-2.18, 9.83, -15.36],
        [2.18, 13.12, -12.04],
        FUR,
    );
    model.cuboid(
        TAIL_MIDDLE,
        [-2.12, 10.01, -17.98],
        [2.12, 13.7, -14.99],
        FUR_LIGHT,
    );
    model.cuboid(
        TAIL_TIP,
        [-1.95, 10.28, -20.48],
        [1.95, 13.8, -17.18],
        CHEST,
    );
    model.cuboid(TAIL_TIP, [-1.49, 10.67, -21.76], [1.49, 13.3, -20.4], CHEST);
    model.cuboid(
        TAIL_TIP,
        [-0.98, 11.04, -22.45],
        [0.98, 12.95, -21.62],
        CHEST,
    );
}

fn legs(model: &mut Model) {
    for (bone, x, z, knee) in [
        (FRONT_R, 2.2, 4.42, 3.17),
        (FRONT_L, -2.2, 4.42, 3.17),
        (HIND_R, 2.16, -5.76, 3.65),
        (HIND_L, -2.16, -5.76, 3.65),
    ] {
        if bone >= HIND_R {
            model.cuboid(
                bone,
                [x - 1.44, 4.38, z - 1.15],
                [x + 1.44, 8.42, z + 2.3],
                FUR,
            );
            model.cuboid(
                bone,
                [x - 1.02, knee - 0.28, z - 1.07],
                [x + 1.02, 5.46, z + 1.4],
                DARK_FUR,
            );
        } else {
            model.cuboid(
                bone,
                [x - 1.18, knee - 0.3, z - 1.16],
                [x + 1.18, 8.08, z + 1.3],
                FUR,
            );
        }
        model.cuboid(
            bone + 1,
            [x - 0.89, 0.96, z - 0.88],
            [x + 0.89, knee + 0.46, z + 0.95],
            DARK_FUR,
        );
        model.cuboid(
            bone + 1,
            [x - 1.02, 0.0, z - 1.05],
            [x + 1.02, 1.29, z + 1.55],
            DARK_FUR,
        );
        model.cuboid(
            bone + 1,
            [x - 0.87, 0.0, z + 0.97],
            [x + 0.87, 0.84, z + 1.64],
            TOES,
        );
    }
}

fn animate(model: &mut Model, clip: usize, time: f32) {
    match clip {
        1 => {
            let phase = motion::phase(time, 2.5);
            model.rotate(
                HEAD,
                2.5 * phase.cos(),
                6.0 * phase.sin(),
                4.0 * phase.sin(),
            );
            model.rotate(EAR_R, 5.0 * phase.sin(), 0.0, 3.0 * phase.cos());
            model.rotate(EAR_L, -4.0 * phase.sin(), 0.0, 0.0);
            model.rotate(TAIL, 3.0 * phase.cos(), 13.0 * phase.sin(), 0.0);
            model.rotate(
                TAIL_MIDDLE,
                2.0 * phase.cos(),
                9.0 * (phase - 0.55).sin(),
                0.0,
            );
        }
        2 | 3 => gait(model, clip == 3, time),
        4 => {
            let raise = motion::wave_envelope(time);
            let beat = raise * motion::phase(time - 0.35, 0.375).sin();
            model.rotate(HEAD, -8.0 * raise, 6.0 * raise, -9.0 * raise);
            model.rotate(EAR_R, -9.0 * raise, 3.0 * beat, 6.0 * raise);
            model.rotate(EAR_L, 13.0 * raise, 0.0, 8.0 * beat);
            model.rotate(FRONT_R, -38.0 * raise, 0.0, 9.0 * raise);
            model.rotate(FRONT_R + 1, 63.0 * raise, 0.0, 10.0 * beat);
            model.rotate(TAIL, 4.0 * raise, 21.0 * beat, 0.0);
            model.rotate(TAIL_MIDDLE, 3.0 * raise, 13.0 * beat, 0.0);
        }
        5 => jump(model, time),
        _ => {}
    }
}

fn gait(model: &mut Model, running: bool, time: f32) {
    let (period, stride, body_pitch, hind_delay) = if running {
        (0.5, 38.0, 6.5, PI)
    } else {
        (1.0, 23.0, 1.7, PI * 0.53)
    };
    let phase = motion::phase(time, period);
    let right_delay = if running { PI * 0.34 } else { PI };
    let pitch = body_pitch * phase.cos();
    model.rotate(BODY, pitch, 0.0, 0.0);
    model.rotate(HEAD, -pitch * 0.7, 2.0 * phase.sin(), 0.0);
    model.rotate(TAIL, -pitch * 0.9, 9.0 * phase.sin(), 0.0);
    model.rotate(
        TAIL_MIDDLE,
        4.0 * (phase - 0.5).cos(),
        6.0 * (phase - 0.5).sin(),
        0.0,
    );
    for (bone, cycle) in [
        (FRONT_R, phase),
        (FRONT_L, phase + right_delay),
        (HIND_R, phase + hind_delay),
        (HIND_L, phase + hind_delay + right_delay),
    ] {
        let flex = cycle.sin().max(0.0);
        let swing = cycle.cos() * stride;
        model.rotate(bone, swing, 0.0, 0.0);
        model.rotate(
            bone + 1,
            (stride + 7.0) * flex - (pitch + swing) * 0.35,
            0.0,
            0.0,
        );
    }
}

fn jump(model: &mut Model, time: f32) {
    let jump = motion::Jump::at(time, 0.61);
    model.lift = jump.lift;
    model.rotate(BODY, -7.0 * jump.bend - 17.0 * jump.air, 0.0, 0.0);
    model.rotate(HEAD, 9.0 * jump.bend + 11.0 * jump.air, 0.0, 0.0);
    model.rotate(EAR_R, -18.0 * jump.air, 0.0, 0.0);
    model.rotate(EAR_L, -21.0 * jump.air, 0.0, 0.0);
    model.rotate(TAIL, 14.0 * jump.air - 9.0 * jump.bend, 0.0, 0.0);
    for bone in [FRONT_R, FRONT_L] {
        model.rotate(bone, -41.0 * jump.air - 18.0 * jump.bend, 0.0, 0.0);
        model.rotate(bone + 1, 59.0 * jump.air + 27.0 * jump.bend, 0.0, 0.0);
    }
    for bone in [HIND_R, HIND_L] {
        model.rotate(bone, 36.0 * jump.air - 17.0 * jump.bend, 0.0, 0.0);
        model.rotate(bone + 1, 27.0 * jump.air + 35.0 * jump.bend, 0.0, 0.0);
    }
}
