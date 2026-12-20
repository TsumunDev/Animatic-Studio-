mod animation;
mod details;

use super::{Color, Model};

const TORSO: usize = 1;
const HEAD: usize = 2;
const PELVIS: usize = 3;
const RIGHT_ARM: usize = 4;
const RIGHT_ELBOW: usize = 5;
const RIGHT_HAND: usize = 6;
const LEFT_ARM: usize = 7;
const LEFT_ELBOW: usize = 8;
const LEFT_HAND: usize = 9;
const RIGHT_LEG: usize = 10;
const RIGHT_KNEE: usize = 11;
const LEFT_LEG: usize = 13;
const LEFT_KNEE: usize = 14;
const SCARF: usize = 16;
const BRAID: usize = 17;

const RIG: [(&str, Option<usize>, [f32; 3]); 18] = [
    ("root", None, [0.0, 0.0, 0.0]),
    ("torso", Some(0), [0.0, 13.5, 0.0]),
    ("head", Some(TORSO), [0.0, 24.0, 0.0]),
    ("pelvis", Some(0), [0.0, 12.5, 0.0]),
    ("right_shoulder", Some(TORSO), [5.1, 21.8, 0.0]),
    ("right_elbow", Some(RIGHT_ARM), [5.5, 17.1, 0.0]),
    ("right_hand", Some(RIGHT_ELBOW), [5.55, 13.3, 0.2]),
    ("left_shoulder", Some(TORSO), [-5.1, 21.8, 0.0]),
    ("left_elbow", Some(LEFT_ARM), [-5.5, 17.1, 0.0]),
    ("left_hand", Some(LEFT_ELBOW), [-5.55, 13.3, 0.2]),
    ("right_hip", Some(PELVIS), [2.05, 12.5, 0.0]),
    ("right_knee", Some(RIGHT_LEG), [2.05, 6.8, 0.0]),
    ("right_foot", Some(RIGHT_KNEE), [2.05, 2.0, 0.0]),
    ("left_hip", Some(PELVIS), [-2.05, 12.5, 0.0]),
    ("left_knee", Some(LEFT_LEG), [-2.05, 6.8, 0.0]),
    ("left_foot", Some(LEFT_KNEE), [-2.05, 2.0, 0.0]),
    ("scarf_tail", Some(TORSO), [-2.7, 23.3, -2.35]),
    ("braid", Some(HEAD), [3.15, 26.4, -2.0]),
];

struct Palette {
    skin: Color,
    light: Color,
    shadow: Color,
    hair: Color,
    hair_light: Color,
    iris: Color,
    tunic: Color,
    trim: Color,
    sleeve: Color,
    pants: Color,
    wrap: Color,
    leather: Color,
}

const SCOUT: Palette = Palette {
    skin: [174, 108, 78],
    light: [195, 129, 94],
    shadow: [143, 82, 62],
    hair: [48, 34, 37],
    hair_light: [75, 49, 48],
    iris: [50, 105, 89],
    tunic: [34, 96, 93],
    trim: [72, 152, 140],
    sleeve: [44, 115, 111],
    pants: [50, 59, 66],
    wrap: [77, 95, 98],
    leather: [84, 55, 52],
};

const TRAVELLER: Palette = Palette {
    skin: [193, 139, 103],
    light: [217, 164, 121],
    shadow: [155, 103, 78],
    hair: [72, 58, 60],
    hair_light: [109, 94, 89],
    iris: [88, 106, 136],
    tunic: [85, 86, 132],
    trim: [140, 143, 185],
    sleeve: [100, 103, 151],
    pants: [75, 64, 59],
    wrap: [108, 87, 67],
    leather: [78, 51, 40],
};

const THREAD: Color = [213, 178, 113];
const METAL: Color = [222, 172, 74];
const SOLE: Color = [42, 37, 39];
const SCARLET: Color = [175, 55, 62];
const SCARLET_LIGHT: Color = [209, 86, 76];

pub(super) fn sample(index: usize, clip: usize, time: f32) -> Model {
    let mut model = Model::new();
    let scout = index == 0;
    let palette = if scout { &SCOUT } else { &TRAVELLER };
    // Both bipeds retain the same indices and attachment names. Only the scout uses the last two bones.
    let bones = if scout { &RIG[..] } else { &RIG[..SCARF] };
    for &(name, parent, pivot) in bones {
        model.bone(name, parent, pivot);
    }
    body(&mut model, palette);
    limbs(&mut model, palette);
    face(&mut model, palette);
    if scout {
        details::scout_details(&mut model);
    } else {
        details::traveller_details(&mut model);
    }
    animation::animate(&mut model, scout, clip, time);
    model
}

fn body(model: &mut Model, colors: &Palette) {
    model.cuboid(
        PELVIS,
        [-4.0, 10.9, -2.45],
        [4.0, 13.65, 2.45],
        colors.pants,
    );
    model.cuboid(TORSO, [-4.2, 13.4, -2.6], [4.2, 23.5, 2.6], colors.tunic);
    model.cuboid(TORSO, [-2.6, 22.3, -1.95], [2.6, 25.0, 1.95], colors.skin);
    model.cuboid(
        TORSO,
        [-4.35, 13.5, -2.77],
        [4.35, 15.1, 2.77],
        colors.leather,
    );
    model.cuboid(TORSO, [-0.8, 13.62, 2.75], [0.8, 15.0, 3.04], METAL);
    model.cuboid(TORSO, [-0.46, 13.97, 3.02], [0.46, 14.66, 3.1], SOLE);
    model.cuboid(TORSO, [-0.24, 15.1, 2.59], [0.24, 21.8, 2.76], colors.trim);
    model.cuboid(TORSO, [1.76, 19.0, 2.58], [3.42, 20.8, 2.88], colors.sleeve);
    model.cuboid(TORSO, [1.7, 20.5, 2.83], [3.47, 21.0, 3.0], colors.trim);
    for y in [16.0, 17.6, 19.2] {
        model.cuboid(TORSO, [-0.2, y, 2.73], [0.24, y + 0.42, 2.96], THREAD);
    }
}

fn limbs(model: &mut Model, colors: &Palette) {
    let sides = [
        (1.0, RIGHT_ARM, RIGHT_ELBOW, RIGHT_HAND, RIGHT_LEG),
        (-1.0, LEFT_ARM, LEFT_ELBOW, LEFT_HAND, LEFT_LEG),
    ];
    for (side, arm, elbow, hand, leg) in sides {
        let limb = |model: &mut Model, bone, mut low: [f32; 3], mut high: [f32; 3], color| {
            if side < 0.0 {
                (low[0], high[0]) = (-high[0], -low[0]);
            }
            model.cuboid(bone, low, high, color);
        };

        limb(
            model,
            arm,
            [4.05, 16.8, -1.73],
            [7.05, 22.8, 1.73],
            colors.sleeve,
        );
        limb(
            model,
            arm,
            [4.3, 21.8, -1.84],
            [6.82, 23.24, 1.84],
            colors.trim,
        );
        limb(
            model,
            elbow,
            [4.18, 13.15, -1.5],
            [6.94, 17.55, 1.5],
            colors.sleeve,
        );
        limb(
            model,
            elbow,
            [4.1, 13.5, -1.61],
            [7.02, 14.7, 1.61],
            colors.trim,
        );
        limb(
            model,
            hand,
            [4.35, 11.42, -1.18],
            [6.75, 13.39, 1.38],
            colors.skin,
        );
        limb(
            model,
            hand,
            [4.13, 11.83, 0.23],
            [4.64, 13.01, 1.48],
            colors.light,
        );
        limb(
            model,
            hand,
            [4.45, 11.65, -1.25],
            [6.71, 12.52, -1.16],
            colors.leather,
        );

        let knee = leg + 1;
        let foot = leg + 2;
        limb(
            model,
            leg,
            [0.3, 6.57, -1.94],
            [3.81, 12.73, 1.94],
            colors.pants,
        );
        limb(
            model,
            knee,
            [0.43, 2.06, -1.77],
            [3.67, 7.07, 1.77],
            colors.pants,
        );
        limb(
            model,
            knee,
            [0.4, 5.55, 1.71],
            [3.7, 6.83, 2.11],
            colors.wrap,
        );
        limb(model, foot, [0.29, 0.0, -2.05], [3.84, 0.6, 2.65], SOLE);
        limb(
            model,
            foot,
            [0.39, 0.54, -1.9],
            [3.72, 2.38, 2.56],
            colors.leather,
        );
        limb(
            model,
            foot,
            [0.48, 2.09, -1.88],
            [3.64, 3.11, 1.84],
            colors.leather,
        );
        limb(
            model,
            foot,
            [0.7, 2.47, 1.8],
            [3.47, 2.92, 1.94],
            colors.wrap,
        );
        limb(model, foot, [1.1, 2.1, 2.13], [3.01, 2.39, 2.41], THREAD);
    }
}

fn face(model: &mut Model, colors: &Palette) {
    model.cuboid(HEAD, [-3.32, 24.4, -2.55], [3.32, 31.32, 2.78], colors.skin);
    model.cuboid(
        HEAD,
        [-2.74, 24.13, -2.04],
        [2.74, 25.19, 2.7],
        colors.light,
    );
    model.cuboid(
        HEAD,
        [-3.54, 29.82, -2.85],
        [3.54, 31.66, 2.95],
        colors.hair,
    );
    model.cuboid(
        HEAD,
        [-3.37, 25.48, -2.89],
        [3.37, 31.03, -1.76],
        colors.hair,
    );
    model.cuboid(HEAD, [-3.63, 27.1, -2.17], [-2.95, 30.75, 1.9], colors.hair);
    model.cuboid(HEAD, [2.95, 27.3, -2.18], [3.63, 30.75, 1.4], colors.hair);
    for x in [-3.5, 3.15] {
        model.cuboid(
            HEAD,
            [x, 26.66, 0.08],
            [x + 0.35, 27.79, 1.45],
            colors.light,
        );
    }
    for x in [-2.25, 0.93] {
        model.cuboid(
            HEAD,
            [x, 27.42, 2.74],
            [x + 1.42, 28.27, 2.95],
            [235, 213, 182],
        );
        model.cuboid(
            HEAD,
            [x + 0.5, 27.47, 2.93],
            [x + 1.07, 28.25, 3.03],
            colors.iris,
        );
        model.cuboid(
            HEAD,
            [x + 0.66, 27.69, 3.02],
            [x + 0.91, 28.18, 3.08],
            [37, 33, 35],
        );
        model.cuboid(
            HEAD,
            [x - 0.11, 28.62, 2.74],
            [x + 1.48, 28.96, 2.98],
            colors.hair,
        );
    }
    model.cuboid(
        HEAD,
        [-0.45, 26.53, 2.74],
        [0.45, 27.65, 3.23],
        colors.light,
    );
    model.cuboid(
        HEAD,
        [-0.8, 25.55, 2.73],
        [0.85, 25.81, 2.99],
        colors.shadow,
    );
}
