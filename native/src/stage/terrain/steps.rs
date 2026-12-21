//! Stairs use the skin of a 2×2×2 occupancy grid. UVs come from the Java resolver.
use super::slabs::{Face, Model};
use super::{Mesh, Palette, Volume};
use animatic_studio_engine::mesh::Block;

pub(super) fn key(id: &str, props: &[(String, String)]) -> Option<String> {
    if !id.starts_with("minecraft:") || !id.ends_with("_stairs") || id.len() > 90 {
        return None;
    }
    let (mut half, mut facing, mut shape) = (None, None, None);
    let mut water = false;
    for (k, v) in props {
        match (k.as_str(), v.as_str()) {
            ("half", h @ ("bottom" | "top")) if half.is_none() => half = Some(h),
            ("facing", d @ ("north" | "east" | "south" | "west")) if facing.is_none() => {
                facing = Some(d)
            }
            (
                "shape",
                s @ ("straight" | "inner_left" | "inner_right" | "outer_left" | "outer_right"),
            ) if shape.is_none() => shape = Some(s),
            ("waterlogged", "false" | "true") if !water => water = true,
            _ => return None,
        }
    }
    Some(format!("{id}/{}/{}/{}", half?, facing?, shape?))
}
fn expected(key: &str) -> Option<u8> {
    let mut parts = key.split('/');
    let (_, h, d, s) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    let (front, left) = match d {
        "north" => (0x0f, 0x55),
        "south" => (0xf0, 0xaa),
        "west" => (0x55, 0xf0),
        "east" => (0xaa, 0x0f),
        _ => return None,
    };
    let base = match h {
        "bottom" => 0x33,
        "top" => 0xcc,
        _ => return None,
    };
    Some(
        base | match s {
            "straight" => front,
            "inner_left" => front | left,
            "inner_right" => front | !left,
            "outer_left" => front & left,
            "outer_right" => front & !left,
            _ => return None,
        },
    )
}
pub(super) fn origin(index: usize) -> [f32; 3] {
    std::array::from_fn(|a| ((index >> a) & 1) as f32 * 0.5)
}
fn exterior(index: usize, side: usize) -> bool {
    (index >> (side / 2)) & 1 == side % 2
}
impl Model {
    pub(super) fn valid_stairs(&self, key: &str) -> bool {
        if expected(key) != Some(self.mask) || self.faces.len() > 24 {
            return false;
        }
        let mut faces = self.faces.iter();
        for index in 0..8 {
            if self.mask & (1 << index) == 0 {
                continue;
            }
            for side in 0..6 {
                if !exterior(index, side) && self.mask & (1 << (index ^ (1 << (side / 2)))) != 0 {
                    continue;
                }
                let Some(f) = faces.next() else { return false };
                if f.side != side || !f.valid(side, origin(index).map(|a| [a, a + 0.5])) {
                    return false;
                }
            }
        }
        faces.next().is_none()
    }
    pub(super) fn occupancy(&self) -> u8 {
        if self.panel {
            return 0;
        }
        if self.mask != 0 {
            return self.mask;
        }
        match self.span() {
            [0., 0.5] => 0x33,
            [0.5, 1.] => 0xcc,
            _ => 255,
        }
    }
}
fn quadrant(p: [f32; 3]) -> usize {
    usize::from(p[0] >= 0.5) + 2 * usize::from(p[1] >= 0.5) + 4 * usize::from(p[2] >= 0.5)
}
impl Mesh {
    pub(super) fn steps(
        &mut self,
        cell: [i32; 3],
        origin: [i32; 3],
        model: &Model,
        volume: &Volume,
        palette: &Palette,
    ) {
        let neighbors: [u8; 6] = std::array::from_fn(|side| {
            let mut other = cell;
            other[side / 2] += if side % 2 == 0 { -1 } else { 1 };
            let id = volume.get(other);
            super::slabs::lookup(&self.atlas, palette, id).map_or_else(
                || {
                    if matches!(palette.block(id), Block::Opaque(_)) {
                        255
                    } else {
                        0
                    }
                },
                Model::occupancy,
            )
        });
        for f in &model.faces {
            let axis = f.side / 2;
            if f.verts[0][axis] == (f.side % 2) as f32 {
                let mut center = std::array::from_fn(|i| (f.verts[0][i] + f.verts[2][i]) * 0.5);
                center[axis] = 1. - center[axis];
                if neighbors[f.side] & (1 << quadrant(center)) != 0 {
                    continue;
                }
            }
            self.patch(cell, origin, f.side, f, f.verts, f.uv);
        }
    }
    pub(super) fn patch(
        &mut self,
        cell: [i32; 3],
        origin: [i32; 3],
        side: usize,
        f: &Face,
        verts: [[f32; 3]; 4],
        uv: [[f32; 2]; 4],
    ) {
        let brightness = [222, 173, 135, 255, 201, 184][side];
        self.fill(
            verts.map(|v| std::array::from_fn(|a| v[a] + (cell[a] - origin[a]) as f32)),
            [brightness; 3],
            255,
            self.atlas.rect(&f.tile),
            uv,
        );
    }
    pub(super) fn against_step(
        &mut self,
        cell: [i32; 3],
        origin: [i32; 3],
        side: usize,
        f: &Face,
        mask: u8,
    ) {
        let a = side / 2;
        if f.verts[0][a] != (side % 2) as f32 {
            self.patch(cell, origin, side, f, f.verts, f.uv);
            return;
        }
        let edge = |n: usize| (0..3).find(|&i| f.verts[0][i] != f.verts[n][i]).unwrap();
        let count = |n: usize| (2. * (f.verts[0][edge(n)] - f.verts[n][edge(n)]).abs()) as usize;
        let (w, h) = (count(1), count(3));
        for x in 0..w {
            for y in 0..h {
                let offsets = [[x, y], [x + 1, y], [x + 1, y + 1], [x, y + 1]];
                let sample = |[i, j]: [usize; 2], p: f32, q: f32, r: f32| {
                    p + (q - p) * i as f32 / w as f32 + (r - p) * j as f32 / h as f32
                };
                let vs: [[f32; 3]; 4] = offsets.map(|xy| {
                    std::array::from_fn(|k| sample(xy, f.verts[0][k], f.verts[1][k], f.verts[3][k]))
                });
                let mut center = std::array::from_fn(|i| (vs[0][i] + vs[2][i]) * 0.5);
                center[a] = 1. - center[a];
                if mask & (1 << quadrant(center)) != 0 {
                    continue;
                }
                let uv = offsets.map(|xy| {
                    std::array::from_fn(|k| sample(xy, f.uv[0][k], f.uv[1][k], f.uv[3][k]))
                });
                self.patch(cell, origin, side, f, vs, uv);
            }
        }
    }
}

#[test]
fn signed_steps_retain_direction_in_water() {
    let mut props = vec![
        ("half".into(), "bottom".into()),
        ("shape".into(), "inner_right".into()),
        ("facing".into(), "south".into()),
    ];
    let id = "minecraft:oak_stairs";
    assert_eq!(expected(&key(id, &props).unwrap()), Some(0xf7));
    props.push(("waterlogged".into(), "true".into()));
    assert_eq!(expected(&key(id, &props).unwrap()), Some(0xf7));
    props.push(("waterlogged".into(), "false".into()));
    assert!(key(id, &props).is_none());
    props.pop();
    props.last_mut().unwrap().1 = "maybe".into();
    assert!(key(id, &props).is_none());
}
