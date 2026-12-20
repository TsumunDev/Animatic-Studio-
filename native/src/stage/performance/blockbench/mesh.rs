//! Parse rigid Blockbench meshes with triangular or convex quadrilateral faces.
use super::{
    Cuboid, INVALID, MAX_POSITION, MAX_ROTATION, Quad, Resolution, bounded,
    images::Images,
    surfaces::{MAX_FACES, face_texture, rotate},
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Point = [f32; 3];

#[derive(Deserialize)]
pub(super) struct Mesh {
    #[serde(default)]
    origin: Point,
    #[serde(default)]
    rotation: Point,
    vertices: BTreeMap<String, Point>,
    faces: BTreeMap<String, Face>,
}

#[derive(Deserialize)]
struct Face {
    vertices: Vec<String>,
    uv: BTreeMap<String, [f32; 2]>,
    #[serde(default)]
    texture: Value,
}

impl Mesh {
    pub(super) fn read(
        value: &Value,
        bone: usize,
        color: [u8; 3],
        resolution: Resolution,
        images: &mut Images<'_>,
        quads: &mut Vec<Quad>,
    ) -> Result<Cuboid, String> {
        let mesh = Self::deserialize(value).map_err(|_| INVALID)?;
        if mesh.vertices.len() > 1024
            || mesh.faces.len() > MAX_FACES.saturating_sub(quads.len())
            || !bounded(mesh.rotation, MAX_ROTATION)
            || !bounded(mesh.origin, MAX_POSITION * 16.)
        {
            return Err(INVALID.into());
        }
        let transform = |p: Point| {
            let p = rotate(p, mesh.rotation, false);
            std::array::from_fn(|axis| (p[axis] + mesh.origin[axis]) / 16.)
        };
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        let start = quads.len();
        for (id, face) in mesh.faces {
            if value["faces"][id].get("texture") == Some(&Value::Null) {
                continue;
            }
            if !(3..=4).contains(&face.vertices.len()) {
                return Err("Les faces des maillages Blockbench doivent être des triangles ou quadrilatères convexes.".into());
            }
            let mut ids = BTreeSet::new();
            let corners = face
                .vertices
                .iter()
                .map(|id| {
                    if !ids.insert(id) {
                        return Err(INVALID);
                    }
                    let position = transform(*mesh.vertices.get(id).ok_or(INVALID)?);
                    if !bounded(position, MAX_POSITION) {
                        return Err(INVALID);
                    }
                    Ok(Corner {
                        position,
                        uv: *face.uv.get(id).ok_or(INVALID)?,
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            let corners = order(corners)?;
            let Some((texture, size)) = face_texture(
                (!face.texture.is_null()).then_some(&face.texture),
                true,
                resolution,
                images,
            )?
            else {
                continue;
            };
            let positions = corners.map(|corner| corner.position);
            let uv = corners.map(|c| [c.uv[0] / size.width as f32, c.uv[1] / size.height as f32]);
            for position in positions {
                for axis in 0..3 {
                    min[axis] = min[axis].min(position[axis]);
                    max[axis] = max[axis].max(position[axis]);
                }
            }
            quads.push(Quad {
                bone,
                positions,
                uv,
                texture,
                color,
            });
        }
        if quads.len() == start {
            return Err("Le maillage Blockbench ne contient aucune face visible.".into());
        }
        Ok(Cuboid {
            bone,
            center: std::array::from_fn(|axis| (min[axis] + max[axis]) / 2.),
            size: std::array::from_fn(|axis| (max[axis] - min[axis]).max(0.00001)),
            color,
        })
    }
}

#[derive(Clone, Copy)]
struct Corner {
    position: Point,
    uv: [f32; 2],
}

fn order(mut corners: Vec<Corner>) -> Result<[Corner; 4], String> {
    let a = corners[0].position;
    let u = diff(corners[1].position, a);
    let v = diff(corners[2].position, a);
    let normal = cross(u, v);
    let length = dot(normal, normal).sqrt();
    if length <= 1e-12 {
        return Err(INVALID.into());
    }
    if corners.len() == 3 {
        return Ok([corners[0], corners[1], corners[2], corners[2]]);
    }
    let n = normal.map(|axis| axis / length);
    if dot(n, diff(corners[3].position, a)).abs() > 1e-5 {
        return Err("Un quadrilatère Blockbench non plan doit être triangulé.".into());
    }
    let center =
        std::array::from_fn(|axis| corners.iter().map(|p| p.position[axis]).sum::<f32>() / 4.);
    let side = cross(n, u);
    let angle = |corner: &Corner| {
        let ray = diff(corner.position, center);
        dot(ray, side).atan2(dot(ray, u))
    };
    corners.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
    for i in 0..4 {
        let ab = diff(corners[(i + 1) % 4].position, corners[i].position);
        let bc = diff(corners[(i + 2) % 4].position, corners[(i + 1) % 4].position);
        if dot(cross(ab, bc), n) <= 1e-12 {
            return Err("Un quadrilatère Blockbench concave doit être triangulé.".into());
        }
    }
    Ok([corners[0], corners[1], corners[2], corners[3]])
}

fn diff(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}

fn dot(a: Point, b: Point) -> f32 {
    a.into_iter().zip(b).map(|(x, y)| x * y).sum()
}

fn cross([ax, ay, az]: Point, [bx, by, bz]: Point) -> Point {
    [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx]
}
