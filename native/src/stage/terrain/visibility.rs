//! Conservative visibility using the same represented surfaces as the editor picker.
use super::*;
use crate::stage::{View, motion};
use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::stage) enum Sight {
    Clear,
    Blocked,
    Unknown,
}

pub(super) fn simple_block(name: &str) -> bool {
    let Some(id) = name.strip_prefix("minecraft:") else {
        return false;
    };
    matches!(
        id,
        "stone"
            | "dirt"
            | "grass_block"
            | "cobblestone"
            | "bedrock"
            | "sand"
            | "gravel"
            | "deepslate"
            | "stone_bricks"
            | "bricks"
            | "moss_block"
            | "andesite"
            | "granite"
            | "diorite"
            | "smooth_stone"
            | "sandstone"
            | "netherrack"
            | "obsidian"
            | "clay"
            | "mud"
            | "calcite"
            | "tuff"
            | "snow_block"
            | "terracotta"
    ) || [
        "_planks",
        "_log",
        "_wood",
        "_bricks",
        "_wool",
        "_concrete",
        "_terracotta",
        "_ore",
    ]
    .iter()
    .any(|suffix| id.ends_with(suffix))
}

impl Source {
    fn classify(&self, cell: [i32; 3], changes: &[Change], inside: Option<[f64; 3]>) -> Sight {
        if !self.writable(cell) {
            return Sight::Unknown;
        }
        let (id, _) = self.applied_id(cell, changes);
        if id == 0 {
            return Sight::Clear;
        }
        let name = &self.palette.names[id as usize];
        if !matches!(self.palette.get(id).shape, Shape::Cube | Shape::Grass)
            || name.contains("glass")
            || name.ends_with("iron_bars")
            || self.palette.water[usize::from(id)].is_some()
            || matches!(
                name.as_str(),
                "minecraft:torch"
                    | "minecraft:soul_torch"
                    | "minecraft:wheat"
                    | "minecraft:carrots"
                    | "minecraft:potatoes"
                    | "minecraft:beetroots"
            )
        {
            return Sight::Unknown;
        }
        let Some(model) = slabs::lookup(&self.atlas, &self.palette, id) else {
            return if simple_block(name) {
                Sight::Blocked
            } else {
                Sight::Unknown
            };
        };
        let Some(p) = inside else {
            return Sight::Blocked;
        };
        let local: [f64; 3] = std::array::from_fn(|i| p[i] - f64::from(cell[i]));
        if model.panel {
            return Sight::Unknown;
        }
        let occupied = if model.mask != 0 {
            let bit = usize::from(local[0] >= 0.5)
                + 2 * usize::from(local[1] >= 0.5)
                + 4 * usize::from(local[2] >= 0.5);
            model.mask & (1 << bit) != 0
        } else {
            let [lo, hi] = model.span().map(f64::from);
            (lo..hi).contains(&local[1])
        };
        if occupied {
            Sight::Blocked
        } else {
            Sight::Clear
        }
    }

    pub(in crate::stage) fn occupancy_at(&self, p: [f64; 3], changes: &[Change]) -> Sight {
        self.classify(p.map(|x| x.floor() as i32), changes, Some(p))
    }

    pub(in crate::stage) fn line_of_sight(
        &self,
        v: View,
        p: [f64; 3],
        changes: &[Change],
    ) -> Sight {
        let rect = egui::Rect::from_center_size(egui::Pos2::ZERO, egui::vec2(v.aspect * 2., 2.));
        let Some(pixel) = motion::project(v, p, rect) else {
            return Sight::Unknown;
        };
        let uv = pixel.to_vec2();
        let (origin, dir) = motion::ray(v, uv);
        let mut uncertain = self.volume.missing != 0;
        for q in [origin, p] {
            if !self.contains(q.map(|x| x.floor() as i32)) {
                uncertain = true;
            }
        }
        let Some(hit) = self.pick(v, uv, changes) else {
            return if uncertain {
                Sight::Unknown
            } else {
                Sight::Clear
            };
        };
        let Some(axis) =
            (0..3).find(|&a| hit.corners[0][a] == hit.corners[2][a] && dir[a].abs() > 1e-8)
        else {
            return Sight::Unknown;
        };
        let t = (hit.corners[0][axis] - origin[axis]) / dir[axis];
        let depth = (p[axis] - origin[axis]) / dir[axis];
        if t < depth - 0.02 {
            self.classify(hit.cell, changes, None)
        } else if uncertain {
            Sight::Unknown
        } else {
            Sight::Clear
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unsupported_shapes_are_not_solid_evidence() {
        assert!(simple_block("minecraft:oak_planks"));
        for n in [
            "minecraft:oak_fence",
            "minecraft:glass",
            "minecraft:oak_stairs",
            "mod:stone",
        ] {
            assert!(!simple_block(n))
        }
    }
}
