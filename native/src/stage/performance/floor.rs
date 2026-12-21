//! Top surface for staging. The Java world remains read-only.
use super::*;
use std::collections::BTreeMap;
pub(in crate::stage) struct Floor {
    pub origin: [i32; 3],
    heights: BTreeMap<(i32, i32), f64>,
    partial: BTreeMap<(i32, i32), Vec<Surface>>,
}
struct Surface {
    x: [f64; 2],
    z: [f64; 2],
    top: f64,
}
impl Surface {
    fn contains(&self, x: f64, z: f64) -> bool {
        (self.x[0]..self.x[1]).contains(&x) && (self.z[0]..self.z[1]).contains(&z)
    }

    fn center(&self) -> Point {
        [
            f64::midpoint(self.x[0], self.x[1]),
            self.top,
            f64::midpoint(self.z[0], self.z[1]),
        ]
    }
}
impl Floor {
    pub fn new(mesh: &Mesh, origin: [i32; 3]) -> Self {
        let mut heights = BTreeMap::new();
        let mut partial: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for face in mesh.vertices.as_chunks::<4>().0 {
            let [start, next, opposite, last] = face.map(|v| v.position);
            let [x, y, z] = start;
            let [opposite_x, _, opposite_z] = opposite;
            let normal_y = (next[2] - z) * (last[0] - x) - (next[0] - x) * (last[2] - z);
            if normal_y <= 0.
                || [next, opposite, last].iter().any(|p| p[1] != y)
                || !matches!(
                    face[0].color[3],
                    255 | crate::stage::terrain::slabs::STAINED_PANE
                        | crate::stage::terrain::slabs::LIT_LAMP
                )
            {
                continue;
            }
            let top = f64::from(y) + f64::from(origin[1]);
            let xs = [x.min(opposite_x), x.max(opposite_x)];
            let zs = [z.min(opposite_z), z.max(opposite_z)];
            if xs.into_iter().chain(zs).any(|v| v.fract() != 0.) {
                // Validated fractional treads and panel strips each stay in one voxel.
                let surface = Surface {
                    x: xs.map(|p| f64::from(p) + f64::from(origin[0])),
                    z: zs.map(|p| f64::from(p) + f64::from(origin[2])),
                    top,
                };
                partial
                    .entry((surface.x[0].floor() as i32, surface.z[0].floor() as i32))
                    .or_default()
                    .push(surface);
                continue;
            }
            for dx in xs[0] as i32..xs[1] as i32 {
                for dz in zs[0] as i32..zs[1] as i32 {
                    let height = heights
                        .entry((dx + origin[0], dz + origin[2]))
                        .or_insert(f64::NEG_INFINITY);
                    *height = (*height).max(top);
                }
            }
        }
        Self {
            origin,
            heights,
            partial,
        }
    }
    fn surface(&self, x: f64, z: f64) -> Option<&Surface> {
        self.partial
            .get(&(x.floor() as i32, z.floor() as i32))?
            .iter()
            .filter(|s| s.contains(x, z))
            .max_by(|a, b| a.top.total_cmp(&b.top))
    }

    pub fn ground(&self, x: f64, z: f64) -> Option<f64> {
        self.heights
            .get(&(x.floor() as i32, z.floor() as i32))
            .copied()
            .into_iter()
            .chain(self.surface(x, z).map(|s| s.top))
            .reduce(f64::max)
    }
    pub fn hit(&self, view: View, uv: egui::Vec2) -> Option<Point> {
        let (eye, dir) = motion::ray(view, uv);
        for n in 1..8192 {
            let t = n as f64 / 8.;
            let [x, y, z]: Point = std::array::from_fn(|i| eye[i] + t * dir[i]);
            if let Some(top) = self.ground(x, z)
                && y <= top
            {
                let center = [x.floor() + 0.5, top, z.floor() + 0.5];
                if self.ground(center[0], center[2]) == Some(top) {
                    return Some(center);
                }
                return self.surface(x, z).map(Surface::center);
            }
        }
        None
    }
}
