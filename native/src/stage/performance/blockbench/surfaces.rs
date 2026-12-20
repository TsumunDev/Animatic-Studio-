//! Build indexed-by-bone surfaces with UVs in normalized, top-left image space.
use super::{Cuboid, INVALID, MAX_POSITION, MAX_ROTATION, Resolution, bounded, images::Images};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub(super) const MAX_FACES: usize = 6 * super::MAX_CUBES;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::stage::performance) struct Quad {
    pub bone: usize,
    pub positions: [[f32; 3]; 4],
    pub uv: [[f32; 2]; 4],
    pub texture: Option<usize>,
    pub color: [u8; 3],
}

impl Quad {
    pub(super) fn valid(&self, bones: usize, textures: usize) -> bool {
        self.bone < bones
            && self.positions.iter().all(|p| bounded(*p, MAX_POSITION))
            && self.uv.iter().flatten().all(|u| (-4. ..=4.).contains(u))
            && self.texture.is_none_or(|i| i < textures)
    }
}

#[derive(Deserialize)]
pub(super) struct Element {
    #[serde(rename = "type")]
    pub kind: Option<String>,
    from: [f32; 3],
    to: [f32; 3],
    #[serde(default)]
    rotation: [f32; 3],
    #[serde(default)]
    origin: [f32; 3],
    #[serde(default)]
    inflate: f32,
    #[serde(default = "unit")]
    stretch: [f32; 3],
    #[serde(default = "unit")]
    scale: [f32; 3],
    #[serde(default)]
    rescale: bool,
    #[serde(default)]
    pub color: usize,
    box_uv: Option<bool>,
    #[serde(default)]
    uv_offset: [f32; 2],
    #[serde(default)]
    mirror_uv: bool,
    #[serde(default)]
    faces: Map<String, Value>,
}
fn unit() -> [f32; 3] {
    [1.; 3]
}

#[derive(Clone, Copy)]
enum Side {
    East,
    West,
    Up,
    Down,
    South,
    North,
}

impl Side {
    const ALL: [Side; 6] = [
        Self::East,
        Self::West,
        Self::Up,
        Self::Down,
        Self::South,
        Self::North,
    ];

    // Columns run left to right as seen from outside each face. Order is TL, BL, BR, TR.
    fn face(self) -> (&'static str, [usize; 4]) {
        match self {
            Self::East => ("east", [7, 5, 1, 3]),
            Self::West => ("west", [2, 0, 4, 6]),
            Self::Up => ("up", [2, 6, 7, 3]),
            Self::Down => ("down", [4, 0, 1, 5]),
            Self::South => ("south", [6, 4, 5, 7]),
            Self::North => ("north", [3, 1, 0, 2]),
        }
    }

    fn flat_uv(self, [w, h, d]: [f32; 3], mirror: bool) -> [f32; 4] {
        let side = match (self, mirror) {
            (Self::East, true) => Self::West,
            (Self::West, true) => Self::East,
            _ => self,
        };
        let mut uv = match side {
            Self::East => [0., d, d, d + h],
            Self::West => [d + w, d, 2. * d + w, d + h],
            Self::Up => [d + w, d, d, 0.],
            Self::Down => [d + 2. * w, 0., d + w, d],
            Self::South => [2. * d + w, d, 2. * (d + w), d + h],
            Self::North => [d, d, d + w, d + h],
        };
        if mirror {
            uv.swap(0, 2);
        }
        uv
    }
}

impl Element {
    pub(super) fn geometry(
        &self,
        bone: usize,
        color: [u8; 3],
        default_box_uv: bool,
        resolution: Resolution,
        images: &mut Images<'_>,
        quads: &mut Vec<Quad>,
    ) -> Result<Cuboid, String> {
        if self.faces.len() > 6
            || self
                .faces
                .keys()
                .any(|key| !Side::ALL.iter().any(|s| s.face().0 == key))
            || !bounded(self.rotation, MAX_ROTATION)
            || !bounded(self.origin, MAX_POSITION * 16.)
            || self.scale != [1.; 3]
            || !self.stretch.iter().all(|v| (0.01..=16.).contains(v))
            || !self.inflate.is_finite()
        {
            return Err(INVALID.into());
        }
        let dimensions: [f32; 3] = std::array::from_fn(|i| self.to[i] - self.from[i]);
        let center: [f32; 3] = std::array::from_fn(|i| (self.to[i] + self.from[i]) / 2.);
        let half: [f32; 3] =
            std::array::from_fn(|i| (dimensions[i] / 2. + self.inflate) * self.stretch[i]);
        if !half.iter().all(|v| v.is_finite() && *v >= 0.) || !dimensions.iter().all(|v| *v >= 0.) {
            return Err(INVALID.into());
        }
        let mut minimum = [f32::INFINITY; 3];
        let mut maximum = [f32::NEG_INFINITY; 3];
        let points: [[f32; 3]; 8] = std::array::from_fn(|i| {
            let from_pivot = std::array::from_fn(|axis| {
                let sign = if i & (1 << axis) == 0 { -1. } else { 1. };
                center[axis] + sign * half[axis].max(0.0005) - self.origin[axis]
            });
            let rotated = rotate(from_pivot, self.rotation, self.rescale);
            std::array::from_fn(|axis| {
                let p = (self.origin[axis] + rotated[axis]) / 16.;
                minimum[axis] = minimum[axis].min(p);
                maximum[axis] = maximum[axis].max(p);
                p
            })
        });
        if !points.iter().all(|p| bounded(*p, MAX_POSITION)) {
            return Err(INVALID.into());
        }
        let box_uv = self.box_uv.unwrap_or(default_box_uv);
        for side in Side::ALL {
            let (face, vertices) = side.face();
            let settings = self.faces.get(face);
            if !self.faces.is_empty() && settings.is_none() {
                continue;
            }
            let Some((texture, size)) = face_texture(
                settings.and_then(|value| value.get("texture")),
                box_uv || settings.is_some(),
                resolution,
                images,
            )?
            else {
                continue;
            };
            let bounds = if box_uv && !images.is_empty() {
                let uv = side.flat_uv(dimensions, self.mirror_uv);
                std::array::from_fn(|i| uv[i] + self.uv_offset[i % 2])
            } else if let Some(uv) = settings.and_then(|s| s.get("uv")) {
                <[f32; 4]>::deserialize(uv).map_err(|_| INVALID)?
            } else {
                [0., 0., size.width as f32, size.height as f32]
            };
            let [u0, v0, u1, v1] = [
                bounds[0] / size.width as f32,
                bounds[1] / size.height as f32,
                bounds[2] / size.width as f32,
                bounds[3] / size.height as f32,
            ];
            let rotation = match settings.and_then(|s| s.get("rotation")) {
                Some(value) => value.as_i64().filter(|n| n % 90 == 0).ok_or(INVALID)?,
                None => 0,
            };
            let mut uv = [[u0, v0], [u0, v1], [u1, v1], [u1, v0]];
            uv.rotate_left((rotation / 90).rem_euclid(4) as usize);
            quads.push(Quad {
                bone,
                positions: vertices.map(|i| points[i]),
                uv,
                texture,
                color,
            });
        }
        Ok(Cuboid {
            bone,
            center: std::array::from_fn(|i| (minimum[i] + maximum[i]) / 2.),
            size: std::array::from_fn(|i| maximum[i] - minimum[i]),
            color,
        })
    }
}

pub(super) fn face_texture(
    value: Option<&Value>,
    implicit: bool,
    resolution: Resolution,
    images: &mut Images<'_>,
) -> Result<Option<(Option<usize>, Resolution)>, String> {
    let source = match value {
        Some(Value::Null) => return Ok(None),
        Some(Value::Bool(false)) => None,
        Some(value) => {
            if let Some(slot) = value.as_u64().and_then(|n| usize::try_from(n).ok()) {
                Some(images.get(slot, resolution)?)
            } else if value.as_i64() == Some(-1) {
                None
            } else {
                return Err(INVALID.into());
            }
        }
        None if implicit && images.implicit_source() => Some(images.get(0, resolution)?),
        None => None,
    };
    Ok(Some(
        source.map_or((None, resolution), |(i, size)| (Some(i), size)),
    ))
}

// Intrinsic Z-Y-X in the generic Blockbench model, around the cube's own origin.
pub(super) fn rotate(point: [f32; 3], angles: [f32; 3], rescale: bool) -> [f32; 3] {
    let [a, b, c] = angles.map(f32::to_radians);
    let (a_sin, a_cos) = a.sin_cos();
    let (b_sin, b_cos) = b.sin_cos();
    let (c_sin, c_cos) = c.sin_cos();
    let [x, y, z] = if rescale {
        let scale = [a_cos, b_cos, c_cos].map(|cos| 1. / cos.abs().max(0.5));
        std::array::from_fn(|axis| point[axis] * scale[(axis + 1) % 3] * scale[(axis + 2) % 3])
    } else {
        point
    };
    let (y, z) = (a_cos * y - a_sin * z, a_sin * y + a_cos * z);
    let (x, z) = (b_cos * x + b_sin * z, b_cos * z - b_sin * x);
    [c_cos * x - c_sin * y, c_sin * x + c_cos * y, z]
}
