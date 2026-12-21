//! Render Java blockstate choices that do not fit the specialised voxel shapes.
use super::{Mesh, Palette, Shape, Volume};
use crate::stage::textures::Atlas;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::stage) struct Face {
    pub verts: [[f32; 3]; 4],
    pub uv: [[f32; 2]; 4],
    pub tile: String,
    side: Option<usize>,
    layer: u8,
    tint: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::stage) struct Variant {
    pub name: String,
    weight: u16,
    pub faces: Vec<Face>,
}
pub(in crate::stage) type Groups = Vec<Vec<Variant>>;

pub(in crate::stage) fn valid(groups: &Groups) -> bool {
    !groups.is_empty()
        && groups.len() <= 32
        && groups.iter().all(|variants| {
            !variants.is_empty()
                && variants.len() <= 16
                && variants.iter().all(|v| {
                    v.weight > 0
                        && !v.name.is_empty()
                        && v.name.len() <= 256
                        && !v.faces.is_empty()
                        && v.faces.iter().all(|f| {
                            f.side.is_none_or(|n| n < 6)
                                && f.layer <= 8
                                && !f.tile.is_empty()
                                && f.tile.len() <= 256
                                && !f.tile.contains("..")
                                && f.verts.iter().flatten().all(|p| (-4. ..=4.).contains(p))
                                && f.uv.iter().flatten().all(|p| p.abs() <= 16.)
                        })
                })
        })
        && groups
            .iter()
            .flatten()
            .map(|v| v.faces.len())
            .sum::<usize>()
            <= 288
}

// Vary weighted models and render offsets consistently by world position.
fn seed([x, y, z]: [i32; 3]) -> i64 {
    let n = i64::from(x.wrapping_mul(3_129_871)) ^ (i64::from(z) * 116_129_781) ^ i64::from(y);
    n.wrapping_mul(n)
        .wrapping_mul(42_317_861)
        .wrapping_add(n.wrapping_mul(11))
        >> 16
}
fn offset(name: &str, [x, _, z]: [i32; 3]) -> [f32; 3] {
    let cap = match name {
        "minecraft:bamboo" | "minecraft:bamboo_sapling" => 0.125,
        "minecraft:short_grass"
        | "minecraft:tall_grass"
        | "minecraft:fern"
        | "minecraft:large_fern"
        | "minecraft:dandelion"
        | "minecraft:poppy"
        | "minecraft:blue_orchid"
        | "minecraft:oxeye_daisy"
        | "minecraft:cornflower"
        | "minecraft:azure_bluet"
        | "minecraft:allium"
        | "minecraft:lily_of_the_valley"
        | "minecraft:red_tulip"
        | "minecraft:orange_tulip"
        | "minecraft:white_tulip"
        | "minecraft:pink_tulip" => 0.25,
        _ => return [0.; 3],
    };
    let n = seed([x, 0, z]);
    let coord = |shift: u32| ((((n >> shift) & 15i64) as f32 / 15. - 0.5) * 0.5).clamp(-cap, cap);
    [coord(0), 0., coord(8)]
}

impl Face {
    pub(super) fn has_tint(&self) -> bool {
        self.tint
    }
}
pub(super) fn variants(groups: &Groups, cell: [i32; 3]) -> impl Iterator<Item = &Variant> {
    groups.iter().enumerate().map(move |(n, variants)| {
        if variants.len() == 1 {
            return &variants[0];
        }
        let total = variants.iter().map(|v| u32::from(v.weight)).sum::<u32>();
        let bits = (seed(cell) as u64).rotate_right((n as u32 * 7) % 64);
        let mut pick = (bits % u64::from(total)) as u32;
        variants
            .iter()
            .find(|v| {
                if pick < u32::from(v.weight) {
                    true
                } else {
                    pick -= u32::from(v.weight);
                    false
                }
            })
            .unwrap()
    })
}

pub(super) fn visible(
    face: &Face,
    cell: [i32; 3],
    atlas: &Atlas,
    palette: &Palette,
    at: impl Fn([i32; 3]) -> u16,
) -> bool {
    let Some(side) = face.side else { return true };
    let axis = side / 2;
    let mut next = cell;
    next[axis] += if side % 2 == 0 { -1 } else { 1 };
    let id = at(next);
    if id == 0 {
        return true;
    }
    let current = at(cell);
    let name = &palette.names[id as usize];
    if name == &palette.names[current as usize] && palette.get(id).shape == Shape::Glass {
        return false;
    }
    if let Some(full) = atlas.solid.get(&palette.java[id as usize]) {
        return !full;
    }
    if super::slabs::lookup(atlas, palette, id).is_some() {
        return true;
    }
    !super::visibility::simple_block(name)
}

pub(in crate::stage) fn solid(groups: &Groups, atlas: &Atlas) -> bool {
    groups.len() == 1
        && groups[0].iter().all(|v| {
            let mut sides = 0u8;
            v.faces.iter().for_each(|f| {
                if let Some(side) = f.side
                    && f.verts.iter().all(|p| {
                        p.iter().all(|&x| x == 0. || x == 1.) && p[side / 2] == (side % 2) as f32
                    })
                    && atlas.images[&f.tile]
                        .rgba
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .all(|p| p[3] == 255)
                {
                    sides |= 1 << side;
                }
            });
            sides == 63
        })
}
pub(super) fn corners(face: &Face, cell: [i32; 3], origin: [i32; 3], name: &str) -> [[f32; 3]; 4] {
    let mut off = offset(name, cell);
    if let Some(side) = face.side {
        off[side / 2] += f32::from(face.layer) * if side % 2 == 0 { -0.0002 } else { 0.0002 };
    }
    face.verts
        .map(|p| std::array::from_fn(|i| (cell[i] - origin[i]) as f32 + p[i] + off[i]))
}
pub(super) fn side(face: &Face) -> usize {
    let [a, b, c, _] = face.verts;
    let u: [f32; 3] = std::array::from_fn(|i| b[i] - a[i]);
    let v: [f32; 3] = std::array::from_fn(|i| c[i] - a[i]);
    let normal: [f32; 3] =
        std::array::from_fn(|i| u[(i + 1) % 3] * v[(i + 2) % 3] - v[(i + 1) % 3] * u[(i + 2) % 3]);
    let axis = (0..3)
        .max_by(|&i, &j| normal[i].abs().total_cmp(&normal[j].abs()))
        .unwrap();
    2 * axis + usize::from(normal[axis] >= 0.)
}
impl Mesh {
    pub(super) fn java_model(
        &mut self,
        cell: [i32; 3],
        origin: [i32; 3],
        volume: &Volume,
        palette: &Palette,
        id: u16,
    ) {
        let key = palette.java[id as usize];
        let mat = palette.get(id);
        let name = &palette.names[id as usize];
        let atlas = self.atlas.clone();
        let geometry = &atlas.java[&key];
        for variant in variants(geometry, cell) {
            for face in &variant.faces {
                if !visible(face, cell, &atlas, palette, |p| volume.get(p)) {
                    continue;
                }
                let color = if face.tint {
                    palette.tint(id)
                } else {
                    [255; 3]
                };
                let light = match side(face) {
                    2 => 0.5,
                    3 => 1.,
                    0 | 1 => 0.6,
                    _ => 0.8,
                };
                let surface = if mat.shape == Shape::Glass && name.contains("stained") {
                    super::slabs::STAINED_PANE
                } else {
                    255
                };
                self.fill(
                    corners(face, cell, origin, name),
                    color.map(|c| (f32::from(c) * light).round() as u8),
                    surface,
                    atlas.rect(&face.tile),
                    face.uv,
                );
            }
        }
    }
}
