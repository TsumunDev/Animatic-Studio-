use super::Model;

const OAK: [u8; 3] = [143, 97, 60];
const OAK_LIGHT: [u8; 3] = [179, 125, 72];
const OAK_DARK: [u8; 3] = [99, 67, 45];
const IRON: [u8; 3] = [51, 56, 61];
const IRON_EDGE: [u8; 3] = [80, 85, 86];

pub(super) fn sample(index: usize) -> Model {
    let mut model = Model::new();
    model.bone("root", None, [0.0, 0.0, 0.0]);
    match index {
        3 => crate_slats(&mut model),
        4 => tree(&mut model),
        5 => lamp(&mut model),
        6 => deck(&mut model),
        _ => unreachable!("prop catalog index"),
    }
    model
}

fn crate_slats(model: &mut Model) {
    model.cuboid(0, [-6.64, 0.38, -6.64], [6.64, 12.62, 6.64], OAK_DARK);
    for (y, color) in [(0.8, OAK), (3.85, OAK_LIGHT), (6.9, OAK), (9.95, OAK_LIGHT)] {
        model.cuboid(0, [-7.21, y, -6.95], [-6.55, y + 2.71, 6.95], color);
        model.cuboid(0, [6.55, y, -6.95], [7.21, y + 2.71, 6.95], color);
        model.cuboid(0, [-6.95, y, -7.21], [6.95, y + 2.71, -6.55], color);
        model.cuboid(0, [-6.95, y, 6.55], [6.95, y + 2.71, 7.21], color);
    }
    for x in [-7.33, 5.57] {
        for z in [-7.33, 5.57] {
            model.cuboid(0, [x, 0.0, z], [x + 1.76, 13.23, z + 1.76], OAK_DARK);
        }
    }
    for (x, color) in [
        (-7.12, OAK_LIGHT),
        (-3.54, OAK),
        (0.04, OAK_LIGHT),
        (3.62, OAK),
    ] {
        model.cuboid(0, [x, 12.52, -7.1], [x + 3.46, 13.12, 7.1], color);
    }
    for z in [-5.64, 4.12] {
        model.cuboid(0, [-7.45, 13.01, z], [7.45, 13.55, z + 1.52], OAK_DARK);
    }
    for x in [-6.72, 6.02] {
        for y in [2.4, 10.77] {
            model.cuboid(0, [x, y, 7.29], [x + 0.7, y + 0.7, 7.55], IRON);
            model.cuboid(0, [x, y, -7.55], [x + 0.7, y + 0.7, -7.29], IRON);
        }
    }
    for z in [-7.43, 7.12] {
        model.cuboid(0, [-1.6, 8.44, z], [1.6, 9.84, z + 0.31], OAK_DARK);
    }
    model.cuboid(0, [-3.91, 4.27, 7.17], [-0.76, 6.16, 7.28], [205, 179, 122]);
    model.cuboid(0, [-3.45, 5.07, 7.27], [-1.55, 5.41, 7.33], [118, 79, 57]);
}

fn tree(model: &mut Model) {
    let bark = [93, 73, 52];
    let bark_light = [125, 95, 62];
    let moss = [92, 113, 55];
    let needles = [[47, 86, 64], [56, 104, 71], [75, 123, 80], [95, 141, 87]];
    model.cuboid(0, [-2.9, 0.0, -2.95], [3.15, 7.2, 3.0], bark);
    model.cuboid(0, [-2.15, 5.0, -2.08], [2.34, 24.0, 2.09], bark);
    model.cuboid(0, [-1.5, 23.0, -1.57], [1.64, 40.0, 1.57], bark_light);
    model.cuboid(0, [-1.59, 0.0, 1.4], [1.24, 2.11, 5.97], bark);
    model.cuboid(0, [1.81, 0.0, -1.4], [5.82, 2.28, 1.35], bark);
    model.cuboid(0, [-5.36, 0.0, -2.07], [-1.73, 1.63, 0.95], bark);
    model.cuboid(0, [-1.45, 0.0, -4.92], [0.83, 1.36, -2.05], bark);
    model.cuboid(0, [-1.9, 1.13, 2.96], [0.13, 4.11, 3.21], moss);
    model.cuboid(0, [2.29, 0.75, -1.8], [3.32, 3.08, -0.5], moss);
    model.cuboid(0, [0.61, 6.25, 2.0], [1.23, 16.69, 2.26], bark_light);
    model.cuboid(0, [-2.28, 8.41, -0.91], [-2.08, 19.16, -0.33], bark_light);
    model.cuboid(0, [-6.9, 17.45, -1.18], [-1.93, 19.25, 0.95], bark);
    model.cuboid(0, [1.72, 21.82, 0.58], [7.36, 23.35, 2.23], bark_light);
    model.cuboid(0, [-1.11, 21.4, -6.65], [0.78, 23.4, -1.8], bark_light);

    // Offset tiers keep the silhouette irregular from both camera axes.
    for (low, high, tone) in [
        ([-10.56, 19.0, -6.0], [6.5, 24.6, 7.24], 0),
        ([-4.53, 21.3, -9.6], [8.52, 26.65, 5.35], 1),
        ([-7.54, 22.47, 3.75], [8.31, 27.1, 10.33], 1),
        ([-11.55, 23.1, 0.62], [-7.1, 27.55, 6.2], 1),
        ([5.9, 23.75, -5.82], [11.2, 28.95, 6.31], 0),
        ([-5.48, 24.95, -11.1], [5.73, 30.13, -7.39], 0),
        ([-8.37, 26.35, -7.26], [7.63, 32.66, 7.18], 1),
        ([-9.8, 29.01, -6.38], [-5.78, 32.53, 4.51], 2),
        ([5.53, 29.94, -4.44], [9.56, 33.65, 5.5], 2),
        ([-5.58, 31.95, -6.43], [7.05, 37.73, 5.5], 2),
        ([-4.57, 34.55, 4.89], [4.48, 38.41, 7.58], 1),
        ([-4.2, 36.88, -4.91], [4.86, 41.16, 4.84], 2),
        ([-2.81, 40.56, -3.74], [3.56, 45.3, 3.86], 3),
        ([-1.42, 44.37, -2.19], [2.3, 48.27, 2.3], 3),
        ([-0.58, 47.78, -1.35], [1.46, 49.46, 0.96], 2),
    ] {
        model.cuboid(0, low, high, needles[tone]);
    }
}

fn lamp(model: &mut Model) {
    let stone = [92, 91, 92];
    let brass = [158, 119, 62];
    let amber = [240, 156, 63];
    let gold = [255, 214, 124];
    model.cuboid(0, [-3.0, 0.0, -3.0], [3.0, 1.08, 3.0], stone);
    model.cuboid(0, [-2.52, 1.0, -2.52], [2.52, 1.85, 2.52], IRON_EDGE);
    model.cuboid(0, [-1.65, 1.62, -1.65], [1.65, 5.53, 1.65], IRON);
    model.cuboid(0, [-1.78, 4.35, -1.78], [1.78, 5.15, 1.78], brass);
    model.cuboid(0, [-1.01, 4.89, -1.01], [1.01, 32.34, 1.01], IRON);
    model.cuboid(0, [-0.81, 6.1, 0.97], [-0.41, 29.3, 1.1], IRON_EDGE);
    model.cuboid(0, [-1.29, 27.5, -1.29], [1.29, 28.39, 1.29], brass);
    model.cuboid(0, [-2.43, 30.39, -2.43], [2.43, 31.34, 2.43], IRON_EDGE);
    model.cuboid(0, [-3.42, 31.21, -3.42], [3.42, 32.35, 3.42], IRON);
    model.cuboid(0, [-2.68, 32.21, -2.68], [2.68, 37.68, 2.68], amber);
    for x in [-2.2, 0.36] {
        model.cuboid(0, [x, 33.02, 2.66], [x + 1.83, 36.81, 2.77], gold);
        model.cuboid(0, [x, 33.02, -2.77], [x + 1.83, 36.81, -2.66], gold);
        model.cuboid(0, [2.66, 33.02, x], [2.77, 36.81, x + 1.83], gold);
        model.cuboid(0, [-2.77, 33.02, x], [-2.66, 36.81, x + 1.83], gold);
    }
    for x in [-3.05, 2.19] {
        for z in [-3.05, 2.19] {
            model.cuboid(0, [x, 32.25, z], [x + 0.86, 38.12, z + 0.86], IRON);
        }
    }
    model.cuboid(0, [-0.22, 32.25, 2.76], [0.22, 37.94, 3.03], IRON);
    model.cuboid(0, [-0.22, 32.25, -3.03], [0.22, 37.94, -2.76], IRON);
    model.cuboid(0, [2.76, 32.25, -0.22], [3.03, 37.94, 0.22], IRON);
    model.cuboid(0, [-3.03, 32.25, -0.22], [-2.76, 37.94, 0.22], IRON);
    model.cuboid(0, [-3.87, 37.57, -3.87], [3.87, 38.51, 3.87], IRON_EDGE);
    model.cuboid(0, [-3.17, 38.42, -3.17], [3.17, 39.38, 3.17], IRON);
    model.cuboid(0, [-2.33, 39.28, -2.33], [2.33, 40.31, 2.33], IRON);
    model.cuboid(0, [-1.22, 40.21, -1.22], [1.22, 41.23, 1.22], IRON_EDGE);
    model.cuboid(0, [-0.58, 41.15, -0.58], [0.58, 42.24, 0.58], brass);
}

fn deck(model: &mut Model) {
    // Exact 16-pixel extent on each axis. All details stay inside the tile bounds.
    model.cuboid(0, [-8.0, 12.8, -8.0], [8.0, 14.68, 8.0], OAK_DARK);
    for x in [-7.8, 5.12] {
        for z in [-7.8, 5.12] {
            model.cuboid(0, [x, 0.0, z], [x + 2.68, 13.11, z + 2.68], OAK);
            model.cuboid(0, [x, 0.0, z], [x + 2.68, 1.04, z + 2.68], OAK_DARK);
        }
    }
    for z in [-7.8, 6.48] {
        model.cuboid(0, [-7.82, 2.24, z], [7.82, 4.14, z + 1.32], OAK_DARK);
        model.cuboid(0, [-7.94, 11.05, z], [7.94, 13.15, z + 1.32], OAK);
    }
    for x in [-7.8, 6.48] {
        model.cuboid(0, [x, 2.24, -6.48], [x + 1.32, 4.14, 6.48], OAK_DARK);
        model.cuboid(0, [x, 11.05, -6.48], [x + 1.32, 13.15, 6.48], OAK);
    }
    for (left, right, color) in [
        (-8.0, -4.13, OAK_LIGHT),
        (-4.0, -0.13, [164, 111, 63]),
        (0.0, 3.87, OAK_LIGHT),
        (4.0, 8.0, [169, 115, 67]),
    ] {
        model.cuboid(0, [left, 14.61, -8.0], [right, 16.0, 8.0], color);
    }
}
