//! Precompute the boundary a neighbouring model can actually cover.
use super::{Grid, Model, SEALED};

#[derive(Clone, Copy, Default)]
pub(super) struct Boundary {
    opaque: u8,
    medium: u16,
    pub split: bool,
}

impl Boundary {
    pub fn table(grid: &Grid, models: &[Model]) -> Vec<Self> {
        let mut table = vec![Self::default(); SEALED as usize + 1];
        table[SEALED as usize].opaque = 63;
        for (i, state) in grid.states.iter().enumerate() {
            let model = &models[i + 1];
            let boundary = &mut table[i + 1];
            boundary.split = model.split;
            if grid.keep_faces || model.split || model.scatter != [false; 2] {
                continue;
            }
            boundary.opaque = model.covered;
            boundary.medium = match state.id.as_str() {
                "minecraft:water" | "minecraft:bubble_column" => 1,
                "minecraft:lava" => 2,
                // Reserve one medium per resolved state. A pane, a layered
                // model or a missing texture is never proof of continuity.
                name if glass_cube(name, model) => (i + 3) as u16,
                _ => 0,
            };
        }
        table
    }

    pub fn solid(self) -> bool {
        self.opaque == 63
    }

    pub fn covers_opposite(self, direction: usize) -> bool {
        self.opaque & (1 << (direction ^ 1)) != 0
    }

    pub fn hides(self, direction: usize, source: Self) -> bool {
        self.covers_opposite(direction) || (self.medium != 0 && self.medium == source.medium)
    }
}

fn glass_cube(id: &str, model: &Model) -> bool {
    let Some(name) = id.strip_prefix("minecraft:") else {
        return false;
    };
    if !matches!(name, "glass" | "tinted_glass") && !name.ends_with("_stained_glass") {
        return false;
    }
    let [faces] = model.variants.as_slice() else {
        return false;
    };
    model.mask == 63
        && faces.len() == 6
        && faces.iter().all(|f| f.full_face() && f.mat == faces[0].mat)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::compact::{Choice, Face};

    fn side(n: u8) -> Face {
        let uv = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
        let v = uv.map(|[a, b]| {
            let mut xyz = [f32::from(n % 2), a, b];
            xyz.rotate_right(usize::from(n / 2));
            xyz
        });
        Face {
            v,
            uv,
            mat: 1,
            cull: n,
            opaque: true,
            repeat: false,
            missing: false,
            axis: None,
            source: (0, 0, 0),
        }
    }

    #[test]
    fn only_a_common_opaque_plane_can_hide_the_opposite_side() {
        for n in 0..6 {
            let mut cutout = side(n ^ 1);
            cutout.opaque = false;
            let mut model = Model {
                variants: vec![vec![side(n), side(n ^ 1)], vec![side(n), cutout]],
                choices: vec![Choice {
                    salt: String::new(),
                    weights: vec![1, 1],
                }],
                ..Default::default()
            };
            model.prepare(false).unwrap();
            let target = Boundary {
                opaque: model.covered,
                ..Default::default()
            };
            for d in 0..6 {
                assert_eq!(target.covers_opposite(d), d == usize::from(n ^ 1));
            }
        }
    }

    #[test]
    fn do_not_join_a_pane_a_layered_model_or_a_missing_texture() {
        let mut model = Model {
            variants: vec![(0..6).map(side).collect()],
            ..Default::default()
        };
        model.prepare(false).unwrap();
        assert!(glass_cube("minecraft:glass", &model));
        for name in ["minecraft:glass_pane", "minecraft:oak_leaves", "mod:glass"] {
            assert!(!glass_cube(name, &model));
        }
        model.variants[0][3].missing = true;
        assert!(!glass_cube("minecraft:glass", &model));
        model.variants[0][3].missing = false;
        model.variants[0].push(side(0));
        assert!(!glass_cube("minecraft:glass", &model));
    }
}
