//! Neighbour-aware fluid strips. Geometry, picking and inspection share the same height.
use super::{Mesh, Palette, Shape, Volume, slabs, steps};
use animatic_studio_engine::mesh::Block;

pub(super) fn height(level: u8, above: bool) -> f32 {
    if above {
        1.
    } else {
        f32::from(if level >= 8 { 8 } else { 8 - level }) / 9.
    }
}

impl Mesh {
    pub(super) fn water(
        &mut self,
        cell: [i32; 3],
        origin: [i32; 3],
        level: u8,
        solid: u8,
        volume: &Volume,
        palette: &Palette,
    ) {
        let water = |p| palette.water[usize::from(volume.get(p))];
        let offset = |mut p: [i32; 3], side: usize| {
            p[side / 2] += if side.is_multiple_of(2) { -1 } else { 1 };
            p
        };
        let above = water(offset(cell, 3)).is_some();
        let top = height(level, above);
        let id = volume.get(cell);
        let tint = if palette.get(id).shape == Shape::Liquid {
            palette.get(id).top
        } else {
            crate::map::stage_swatch("water", Some("minecraft:water"), None)
        };
        let base: [f32; 3] = std::array::from_fn(|i| (cell[i] - origin[i]) as f32);
        let still = self.atlas.rect("block/water_still");
        let flow = self.atlas.rect("block/water_flow");
        let mut neighbors = [0.; 6];
        for (side, h) in neighbors.iter_mut().enumerate() {
            let p = offset(cell, side);
            let other = volume.get(p);
            if let Some(l) = water(p) {
                if palette.get(other).shape == Shape::Liquid {
                    *h = height(l, water(offset(p, 3)).is_some());
                }
            } else if matches!(palette.block(other), Block::Opaque(_))
                && slabs::lookup(&self.atlas, palette, other).is_none()
            {
                *h = 1.;
            }
        }
        let gradient = [neighbors[0] - neighbors[1], neighbors[4] - neighbors[5]];
        let angle = gradient[1].atan2(gradient[0]) - std::f32::consts::FRAC_PI_2;
        let (sin, cos) = angle.sin_cos();
        // Empty half-cells in a waterlogged stair retain their original Java stair mask.
        let count = if solid == 0 { 1 } else { 8 };
        for index in 0..count {
            if solid & (1 << index) != 0 {
                continue;
            }
            let min = steps::origin(index);
            let mut max = min.map(|v| v + if solid == 0 { 1. } else { 0.5 });
            max[1] = max[1].min(top);
            if max[1] <= min[1] {
                continue;
            }
            for (side, &adjacent) in neighbors.iter().enumerate() {
                let axis = side / 2;
                let high = side % 2 == 1;
                let bound = if high { max[axis] } else { min[axis] };
                let mut lo = min;
                if axis == 1 {
                    if high && (bound != top || adjacent > 0.)
                        || !high && (bound != 0. || adjacent == 1.)
                    {
                        continue;
                    }
                } else {
                    if bound != f32::from(u8::from(high)) || adjacent >= max[1] {
                        continue;
                    }
                    lo[1] = lo[1].max(adjacent);
                }
                let u = (axis + 1) % 3;
                let v = (axis + 2) % 3;
                let mut positions = [[0.; 3]; 4];
                let mut uv = [[0.; 2]; 4];
                let moving =
                    flow[2] > 0 && (axis != 1 || level >= 8 || level > 0 && gradient != [0.; 2]);
                for (j, [a, b]) in [[false, false], [true, false], [true, true], [false, true]]
                    .into_iter()
                    .enumerate()
                {
                    let mut p = lo;
                    p[axis] = bound;
                    if a {
                        p[u] = max[u];
                    }
                    if b {
                        p[v] = max[v];
                    }
                    let k = if high { j } else { (4 - j) % 4 };
                    positions[k] = std::array::from_fn(|i| p[i] + base[i]);
                    uv[k] = if axis != 1 {
                        [p[2 - axis] * 0.5, (1. - p[1]) * 0.5]
                    } else if moving {
                        let (x, z) = (p[0] - 0.5, p[2] - 0.5);
                        [
                            0.5 + 0.5 * (x * cos + z * sin),
                            0.5 + 0.5 * (z * cos - x * sin),
                        ]
                    } else {
                        [p[0], p[2]]
                    };
                }
                self.fill(positions, tint, 193, if moving { flow } else { still }, uv);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn falling_fluid_and_stacked_water_keep_the_full_column() {
        assert_eq!(height(0, false), 8. / 9.);
        assert_eq!(height(7, false), 1. / 9.);
        assert_eq!(height(11, false), 8. / 9.);
        assert_eq!(height(1, true), 1.);
    }
}
