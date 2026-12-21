//! Validated Java slab and stair faces. One descriptor per state, shared across biomes.
use super::{Mesh, Palette, Volume};
use crate::stage::textures::Atlas;
use animatic_studio_engine::mesh::Block;
use serde::Deserialize;

// The terrain vertex alpha byte carries a surface class, never the PNG opacity.
pub(in crate::stage) const STAINED_PANE: u8 = 192;
pub(in crate::stage) const LIT_LAMP: u8 = 224;
pub(super) const LIT_TORCH: u8 = 225;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Face {
    #[serde(default)]
    pub side: usize,
    #[serde(default)]
    pub cull: bool,
    pub verts: [[f32; 3]; 4],
    pub uv: [[f32; 2]; 4],
    pub tile: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Model {
    pub model: String,
    #[serde(default)]
    pub parts: Vec<String>,
    pub faces: Vec<Face>,
    #[serde(default)]
    pub mask: u8,
    #[serde(default)]
    pub panel: bool,
}
fn resource(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 160
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"_./:-".contains(&c))
        && !s.contains("..")
}
impl Face {
    pub(super) fn valid(&self, i: usize, bounds: [[f32; 2]; 3]) -> bool {
        let f = self;
        let mut corners = 0u8;
        let axis = i / 2;
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;

        for (j, p) in f.verts.iter().enumerate() {
            if p[axis] != bounds[axis][i % 2] || !(0..3).all(|a| bounds[a].contains(&p[a])) {
                return false;
            }
            let next = f.verts[(j + 1) % 4];
            if (p[u] != next[u]) == (p[v] != next[v]) {
                return false;
            }
            corners |=
                1 << (usize::from(p[u] == bounds[u][1]) + 2 * usize::from(p[v] == bounds[v][1]));
        }
        corners == 15
            && resource(&f.tile)
            && f.tile.starts_with("block/")
            && f.uv.iter().flatten().all(|x| x.abs() <= 16.)
    }
}
impl Model {
    pub fn valid(&self, key: &str) -> bool {
        if !resource(&self.model) {
            return false;
        }
        if key
            .split_once('/')
            .is_some_and(|(name, _)| super::fences::connected(name))
        {
            return self.panel
                && self.parts.iter().all(|s| resource(s))
                && self.valid_connected(key);
        }
        if !self.parts.is_empty() {
            return false;
        }
        if self.panel && !key.contains("_door/") && !key.contains("_trapdoor/") {
            return self.valid_connected(key);
        }
        if self.panel || key.contains("_door/") || key.contains("_trapdoor/") {
            return self.panel && self.valid_panel(key);
        }
        if key.contains("_stairs/") {
            return self.valid_stairs(key);
        }
        let (lo, hi) = match key.rsplit_once('/').map(|v| v.1) {
            Some("bottom") => (0., 0.5),
            Some("top") => (0.5, 1.),
            Some("double") => (0., 1.),
            _ => return false,
        };
        self.mask == 0
            && self.faces.len() == 6
            && self
                .faces
                .iter()
                .enumerate()
                .all(|(i, f)| f.valid(i, [[0., 1.], [lo, hi], [0., 1.]]))
    }
    pub(super) fn span(&self) -> [f32; 2] {
        [self.faces[2].verts[0][1], self.faces[3].verts[0][1]]
    }
}
pub(super) fn lookup<'a>(atlas: &'a Atlas, palette: &Palette, id: u16) -> Option<&'a Model> {
    atlas.models.get(palette.model_keys[id as usize].as_ref()?)
}
impl Mesh {
    pub(super) fn slab(
        &mut self,
        cell: [i32; 3],
        origin: [i32; 3],
        model: &Model,
        volume: &Volume,
        palette: &Palette,
    ) {
        let [lo, hi] = model.span();
        for (i, f) in model.faces.iter().enumerate() {
            let axis = i / 2;
            let mut other = cell;
            other[axis] += if i % 2 == 0 { -1 } else { 1 };
            let id = volume.get(other);
            let mut verts = f.verts;
            let mut uv = f.uv;
            let adjacent = lookup(&self.atlas, palette, id);
            if let Some(step) = adjacent.filter(|m| m.mask != 0) {
                self.against_step(cell, origin, i, f, step.mask);
                continue;
            }
            let span = match adjacent {
                Some(m) if m.panel => None,
                Some(m) => Some(m.span()),
                None => matches!(palette.block(id), Block::Opaque(_)).then_some([0., 1.]),
            };
            if let Some([a, b]) = span {
                if axis == 1 {
                    if i == 2 && lo == 0. && b == 1. || i == 3 && hi == 1. && a == 0. {
                        continue;
                    }
                } else if a <= lo && b >= hi {
                    continue;
                } else if lo < b && a < hi {
                    // Clip the hidden half of a double slab, including rotated UVs.
                    for (n, p) in verts.iter_mut().enumerate() {
                        if p[1] == a || p[1] == b {
                            let j = if f.verts[(n + 1) % 4][1] != p[1] {
                                (n + 1) % 4
                            } else {
                                (n + 3) % 4
                            };
                            p[1] = 0.5;
                            uv[n] = std::array::from_fn(|k| (f.uv[n][k] + f.uv[j][k]) * 0.5);
                        }
                    }
                }
            }
            self.patch(cell, origin, i, f, verts, uv);
        }
    }
}
