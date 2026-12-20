//! A Java stair has a full half-slab and one to three solid quarters
//! in the other half. Clip only the outside faces of the fluid.
use super::Face;

// Bits from low to high are NW, NE, SW and SE. Facing points uphill.
pub(super) fn open(facing: Option<&str>, shape: Option<&str>) -> u8 {
    let (front, left) = match facing {
        Some("east") => (0b1010, 0b0011),
        Some("west") => (0b0101, 0b1100),
        Some("south") => (0b1100, 0b1010),
        Some("north") => (0b0011, 0b0101),
        _ => return 0,
    };
    let solid = match shape {
        Some("inner_left") => front | left,
        Some("inner_right") => front | !left,
        Some("outer_left") => front & left,
        Some("outer_right") => front & !left,
        Some("straight") | None => front,
        _ => return 0,
    };
    !solid & 15
}

// Vertices are ordered around the face. Cutting at the midpoint of the
// two crossing edges preserves winding, flow UVs and the sloped waterline.
fn trim(face: &mut Face, axis: usize, side: f32) -> bool {
    let original = face.v;
    let uv = face.uv;
    if original.iter().all(|v| v[axis] == original[0][axis]) {
        return original[0][axis] == side;
    }
    for i in 0..4 {
        if original[i][axis] == side {
            continue;
        }
        let j = if original[(i + 1) % 4][axis] == side {
            (i + 1) % 4
        } else {
            (i + 3) % 4
        };
        face.v[i] = std::array::from_fn(|k| (original[i][k] + original[j][k]) * 0.5);
        face.uv[i] = std::array::from_fn(|k| (uv[i][k] + uv[j][k]) * 0.5);
    }
    true
}

pub(super) fn clip(face: &Face, quarters: u8, emit: &mut impl FnMut(&Face)) {
    for i in 0..4 {
        if quarters & (1 << i) == 0 {
            continue;
        }
        let mut part = face.clone();
        if trim(&mut part, 0, (i & 1) as f32) && trim(&mut part, 2, (i >> 1) as f32) {
            emit(&part);
        }
    }
}

#[test]
fn all_stair_rotations_and_corners_leave_the_expected_water() {
    for (direction, straight, inner, outer) in [
        ("east", 0b0101, 0b0100, 0b1101),
        ("south", 0b0011, 0b0001, 0b0111),
        ("west", 0b1010, 0b0010, 0b1011),
        ("north", 0b1100, 0b1000, 0b1110),
    ] {
        let mask = |s| open(Some(direction), Some(s));
        assert_eq!(mask("straight"), straight);
        assert_eq!(mask("inner_left"), inner);
        assert_eq!(mask("inner_right"), straight ^ inner);
        assert_eq!(mask("outer_left"), outer);
        assert_eq!(mask("outer_right"), (15 ^ outer) | straight);
    }
}
