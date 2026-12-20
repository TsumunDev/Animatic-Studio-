use super::{
    BRAID, HEAD, METAL, Model, SCARF, SCARLET, SCARLET_LIGHT, SCOUT, SOLE, TORSO, TRAVELLER,
};

pub(super) fn scout_details(model: &mut Model) {
    model.cuboid(HEAD, [-3.36, 29.42, 2.78], [-0.51, 31.01, 3.04], SCOUT.hair);
    model.cuboid(HEAD, [-3.36, 28.96, 2.78], [-2.31, 29.61, 3.04], SCOUT.hair);
    model.cuboid(
        HEAD,
        [-1.4, 31.15, -2.3],
        [3.0, 31.83, 2.15],
        SCOUT.hair_light,
    );
    model.cuboid(HEAD, [3.37, 26.39, 0.8], [3.82, 26.92, 1.34], METAL);
    for (x, y, z) in [
        (2.35, 24.5, -2.91),
        (2.76, 23.19, -3.1),
        (2.42, 21.86, -3.33),
        (2.7, 20.56, -3.51),
    ] {
        model.cuboid(BRAID, [x, y, z], [x + 1.55, y + 1.61, z + 1.43], SCOUT.hair);
        model.cuboid(
            BRAID,
            [x + 0.87, y + 0.59, z - 0.13],
            [x + 1.27, y + 1.39, z + 0.24],
            SCOUT.hair_light,
        );
    }
    model.cuboid(BRAID, [2.88, 20.4, -3.58], [4.1, 20.87, -2.01], METAL);
    model.cuboid(BRAID, [3.12, 19.75, -3.5], [3.94, 20.56, -2.29], SCOUT.hair);
    model.cuboid(TORSO, [-3.28, 22.43, -2.57], [3.29, 24.1, 2.74], SCARLET);
    model.cuboid(
        TORSO,
        [-3.19, 23.54, 2.71],
        [3.19, 23.99, 2.91],
        SCARLET_LIGHT,
    );
    model.cuboid(
        TORSO,
        [-3.52, 22.35, -3.12],
        [-1.77, 23.84, -2.4],
        SCARLET_LIGHT,
    );
    model.cuboid(SCARF, [-3.6, 19.16, -3.41], [-1.7, 23.11, -2.69], SCARLET);
    model.cuboid(SCARF, [-3.44, 17.66, -3.62], [-1.77, 19.31, -2.88], SCARLET);
    model.cuboid(
        SCARF,
        [-3.46, 18.19, -3.66],
        [-1.76, 18.61, -3.33],
        SCARLET_LIGHT,
    );
    for x in [-3.38, -2.84, -2.3] {
        model.cuboid(
            SCARF,
            [x, 17.25, -3.52],
            [x + 0.36, 17.76, -2.93],
            SCARLET_LIGHT,
        );
    }
    // Small field pouch on the scout's left hip.
    model.cuboid(
        TORSO,
        [-4.77, 12.47, 0.32],
        [-3.5, 15.5, 2.68],
        SCOUT.leather,
    );
    model.cuboid(
        TORSO,
        [-4.83, 14.39, 0.19],
        [-3.46, 15.7, 2.77],
        [120, 78, 60],
    );
    model.cuboid(TORSO, [-4.73, 13.94, 2.65], [-4.15, 14.63, 2.94], METAL);
}

pub(super) fn traveller_details(model: &mut Model) {
    model.cuboid(
        HEAD,
        [-3.18, 24.65, 2.26],
        [3.18, 26.42, 3.07],
        TRAVELLER.hair,
    );
    model.cuboid(
        HEAD,
        [-2.54, 23.49, 2.03],
        [2.54, 25.28, 3.18],
        TRAVELLER.hair,
    );
    model.cuboid(
        HEAD,
        [-1.63, 22.98, 1.94],
        [1.63, 24.03, 3.03],
        TRAVELLER.hair,
    );
    model.cuboid(
        HEAD,
        [-3.02, 25.82, 2.84],
        [-0.45, 26.4, 3.16],
        TRAVELLER.hair_light,
    );
    model.cuboid(
        HEAD,
        [0.42, 25.82, 2.84],
        [3.02, 26.37, 3.16],
        TRAVELLER.hair_light,
    );
    model.cuboid(HEAD, [-0.63, 25.36, 3.03], [0.76, 25.58, 3.13], SOLE);
    model.cuboid(
        HEAD,
        [-1.58, 23.9, 3.08],
        [-1.14, 25.0, 3.23],
        TRAVELLER.hair_light,
    );
    model.cuboid(
        HEAD,
        [0.82, 23.5, 3.0],
        [1.28, 24.75, 3.23],
        TRAVELLER.hair_light,
    );
    let hat = [80, 66, 122];
    model.cuboid(HEAD, [-3.83, 29.78, -3.19], [3.83, 30.85, 3.49], hat);
    model.cuboid(
        HEAD,
        [-3.57, 30.76, -2.99],
        [3.57, 32.13, 2.89],
        [103, 79, 148],
    );
    model.cuboid(
        HEAD,
        [-3.16, 32.06, -2.62],
        [3.16, 32.58, 2.63],
        [117, 92, 161],
    );
    for x in [-3.1, -1.9, -0.7, 0.5, 1.7, 2.9] {
        model.cuboid(
            HEAD,
            [x, 29.86, 3.44],
            [x + 0.43, 30.78, 3.59],
            [133, 106, 177],
        );
    }

    let canvas = [145, 105, 65];
    let seam = [185, 140, 83];
    model.cuboid(TORSO, [-3.78, 14.03, -6.62], [3.78, 21.82, -2.3], canvas);
    model.cuboid(TORSO, [-3.96, 19.8, -6.92], [3.96, 22.35, -2.35], seam);
    model.cuboid(
        TORSO,
        [-2.78, 14.46, -7.34],
        [2.78, 18.02, -6.39],
        [160, 114, 68],
    );
    model.cuboid(TORSO, [-2.9, 17.08, -7.48], [2.9, 18.13, -6.52], seam);
    model.cuboid(
        TORSO,
        [-4.18, 21.98, -6.31],
        [4.18, 24.15, -3.58],
        [109, 133, 125],
    );
    model.cuboid(
        TORSO,
        [-4.18, 22.29, -6.5],
        [4.18, 23.88, -3.39],
        [129, 154, 145],
    );
    for x in [-3.09, 2.0] {
        model.cuboid(
            TORSO,
            [x, 14.44, -7.01],
            [x + 0.74, 24.02, -6.65],
            TRAVELLER.leather,
        );
        model.cuboid(
            TORSO,
            [x, 21.87, -6.55],
            [x + 0.74, 24.29, -3.34],
            TRAVELLER.leather,
        );
        model.cuboid(
            TORSO,
            [x, 22.95, -3.7],
            [x + 0.74, 23.72, 2.82],
            TRAVELLER.leather,
        );
        model.cuboid(
            TORSO,
            [x, 16.8, 2.51],
            [x + 0.74, 23.63, 2.91],
            TRAVELLER.leather,
        );
        model.cuboid(TORSO, [x - 0.1, 17.8, 2.9], [x + 0.84, 18.66, 3.1], METAL);
        model.cuboid(
            TORSO,
            [x - 0.1, 18.45, -7.23],
            [x + 0.84, 19.28, -6.89],
            METAL,
        );
    }
}
