//! Walk the rendered grid, including partial models and the applied patch.
use super::{Change, Source, panels, slabs};
use crate::stage::{View, motion};
use eframe::egui;
type Vec3 = [f64; 3];

struct Ray {
    eye: Vec3,
    direction: Vec3,
}
impl Ray {
    fn java_face(
        &self,
        face: &super::java_models::Face,
        cell: [i32; 3],
        name: &str,
        tile: &super::super::textures::Tile,
    ) -> Option<(f64, Hit)> {
        let corners = super::java_models::corners(face, cell, cell, name)
            .map(|p| std::array::from_fn(|i| f64::from(p[i]) + f64::from(cell[i])));
        let sub = |a: Vec3, b: Vec3| std::array::from_fn(|i| a[i] - b[i]);
        let cross = |a: Vec3, b: Vec3| {
            std::array::from_fn(|i| {
                a[(i + 1) % 3] * b[(i + 2) % 3] - a[(i + 2) % 3] * b[(i + 1) % 3]
            })
        };
        let dot = |a: Vec3, b: Vec3| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
        for [a, b, c] in [[0, 1, 2], [0, 2, 3]] {
            let ab = sub(corners[b], corners[a]);
            let ac = sub(corners[c], corners[a]);
            let p = cross(self.direction, ac);
            let d = dot(ab, p);
            if d.abs() < 1e-10 {
                continue;
            }
            let ray = sub(self.eye, corners[a]);
            let u = dot(ray, p) / d;
            let q = cross(ray, ab);
            let v = dot(self.direction, q) / d;
            if u < 0. || v < 0. || u + v > 1. {
                continue;
            }
            let t = dot(ac, q) / d;
            if t < 0.05 {
                continue;
            }
            let uv: [f64; 2] = std::array::from_fn(|i| {
                f64::from(face.uv[a][i]) * (1. - u - v)
                    + f64::from(face.uv[b][i]) * u
                    + f64::from(face.uv[c][i]) * v
            });
            let [_, _, width, height] = tile.rect.map(usize::from);
            let x = (uv[0].rem_euclid(1.) * width as f64) as usize;
            let y = (uv[1].rem_euclid(1.) * height as f64) as usize;
            if tile
                .rgba
                .get((y * width + x) * 4 + 3)
                .is_none_or(|&alpha| alpha < 26)
            {
                continue;
            }
            return Some((
                t,
                Hit {
                    side: super::java_models::side(face),
                    cell,
                    corners,
                },
            ));
        }
        None
    }
    fn panel_face(&self, cell: [i32; 3], face: &slabs::Face) -> Option<(f64, Hit)> {
        let axis = face.side / 2;
        if self.direction[axis].abs() < 1e-12 {
            return None;
        }
        let corners = face
            .verts
            .map(|p| std::array::from_fn(|i| f64::from(cell[i]) + f64::from(p[i])));
        let t = (corners[0][axis] - self.eye[axis]) / self.direction[axis];
        if t < 0.05 {
            return None;
        }
        for i in (0..3).filter(|&i| i != axis) {
            let (a, b) = (corners[0][i], corners[2][i]);
            if !(a.min(b)..a.max(b)).contains(&(self.eye[i] + t * self.direction[i])) {
                return None;
            }
        }
        Some((
            t,
            Hit {
                cell,
                corners,
                side: face.side,
            },
        ))
    }

    fn interval(&self, min: Vec3, max: Vec3) -> Option<(f64, f64, usize)> {
        let (mut near, mut far, mut side) = (f64::NEG_INFINITY, f64::INFINITY, 0);
        for axis in 0..3 {
            let d = self.direction[axis];
            let o = self.eye[axis];
            if d.abs() < 1e-12 {
                if o < min[axis] || o >= max[axis] {
                    return None;
                }
                continue;
            }
            let a = (min[axis] - o) / d;
            let b = (max[axis] - o) / d;
            if a.min(b) > near {
                near = a.min(b);
                side = 2 * axis + usize::from(d < 0.);
            }
            far = far.min(a.max(b));
        }
        (near < far && far > 0.05).then_some((near, far, side))
    }
}
#[derive(Clone, Copy)]
pub(in crate::stage) struct Hit {
    pub side: usize,
    pub cell: [i32; 3],
    pub corners: [Vec3; 4],
}
impl Source {
    pub(in crate::stage) fn pick(
        &self,
        view: View,
        uv: egui::Vec2,
        applied: &[Change],
    ) -> Option<Hit> {
        self.pick_slice(view, uv, applied, None)
    }
    pub(in crate::stage) fn pick_slice(
        &self,
        view: View,
        uv: egui::Vec2,
        applied: &[Change],
        ceiling: Option<i32>,
    ) -> Option<Hit> {
        let mut max = self.crop.max;
        if let Some(y) = ceiling {
            max[1] = max[1].min(y);
        }
        if max[1] < self.crop.min[1] {
            return None;
        }
        let (eye, direction) = motion::ray(view, uv);
        let ray = Ray { eye, direction };
        let (near, far, _) =
            ray.interval(self.crop.min.map(f64::from), max.map(|v| f64::from(v) + 1.))?;
        let start = near.max(0.05) + 1e-7;
        let mut cell = std::array::from_fn(|i| (eye[i] + start * direction[i]).floor() as i32);
        let step = direction.map(|v| if v < 0. { -1 } else { 1 });
        let stride = direction.map(|v| {
            if v.abs() < 1e-12 {
                f64::INFINITY
            } else {
                1. / v.abs()
            }
        });
        let mut next: Vec3 = std::array::from_fn(|i| {
            if stride[i].is_finite() {
                (f64::from(cell[i] + i32::from(step[i] > 0)) - eye[i]) / direction[i]
            } else {
                f64::INFINITY
            }
        });
        // At most 320 + 320 + 4096 voxel boundaries inside this crop.
        for _ in 0..4800 {
            if !self.contains(cell) || cell[1] > max[1] {
                break;
            }
            let (id, _) = self.applied_id(cell, applied);
            let java = self.atlas.java.get(&self.palette.java[id as usize]);
            if let Some(groups) = java {
                let name = &self.palette.names[id as usize];
                if let Some((_, hit)) = super::java_models::variants(groups, cell)
                    .flat_map(|v| &v.faces)
                    .filter(|f| {
                        super::java_models::visible(f, cell, &self.atlas, &self.palette, |p| {
                            self.applied_id(p, applied).0
                        })
                    })
                    .filter_map(|f| ray.java_face(f, cell, name, &self.atlas.images[&f.tile]))
                    .min_by(|(a, _), (b, _)| a.total_cmp(b))
                {
                    return Some(hit);
                }
            }
            let id = if java.is_some() { 0 } else { id };
            let model = slabs::lookup(&self.atlas, &self.palette, id);
            if id != 0 && (self.palette.plant(id).is_none() || model.is_some()) {
                let mut closest = None;
                if let Some(panel) = model.filter(|m| m.panel) {
                    if let Some((_, hit)) = panel
                        .faces
                        .iter()
                        .filter(|f| {
                            panels::visible(f, cell, &self.atlas, &self.palette, |p| {
                                self.applied_id(p, applied).0
                            })
                        })
                        .filter_map(|f| ray.panel_face(cell, f))
                        .min_by(|(a, _), (b, _)| a.total_cmp(b))
                    {
                        return Some(hit);
                    }
                } else if let Some(step) = model.filter(|m| m.mask != 0) {
                    for index in 0..8 {
                        if step.mask & (1 << index) == 0 {
                            continue;
                        }
                        let corner = super::steps::origin(index);
                        let min =
                            std::array::from_fn(|i| f64::from(cell[i]) + f64::from(corner[i]));
                        let max = min.map(|v| v + 0.5);
                        if let Some((t, _, side)) = ray.interval(min, max)
                            && t >= 0.05
                            && closest.is_none_or(|(distance, _, _, _)| t < distance)
                        {
                            closest = Some((t, side, min, max));
                        }
                    }
                } else {
                    let [bottom, top] = if self.palette.get(id).shape == super::Shape::Liquid
                        && let Some(level) = self.palette.water[usize::from(id)]
                    {
                        let [x, y, z] = cell;
                        let above = self.applied_id([x, y + 1, z], applied).0;
                        [
                            0.,
                            super::water::height(
                                level,
                                self.palette.water[usize::from(above)].is_some(),
                            ),
                        ]
                    } else {
                        model.map_or([0., 1.], |m| m.span())
                    };
                    let mut min = cell.map(f64::from);
                    let mut max = min.map(|v| v + 1.);
                    max[1] = min[1] + f64::from(top);
                    min[1] += f64::from(bottom);
                    if let Some((t, _, side)) = ray.interval(min, max)
                        && t >= 0.05
                    {
                        closest = Some((t, side, min, max));
                    }
                }
                if let Some((_, side, min, max)) = closest {
                    let a = side / 2;
                    let u = (a + 1) % 3;
                    let v = (a + 2) % 3;
                    let corners = [[false, false], [false, true], [true, true], [true, false]].map(
                        |[x, y]| {
                            let mut p = min;
                            if side % 2 == 1 {
                                p[a] = max[a]
                            }
                            if x {
                                p[u] = max[u]
                            }
                            if y {
                                p[v] = max[v]
                            }
                            p
                        },
                    );
                    return Some(Hit {
                        cell,
                        corners,
                        side,
                    });
                }
            }
            let boundary = next[0].min(next[1]).min(next[2]);
            if boundary >= far {
                break;
            }
            for a in 0..3 {
                if next[a] <= boundary + 1e-9 {
                    cell[a] += step[a];
                    next[a] += stride[a];
                }
            }
        }
        None
    }
}
