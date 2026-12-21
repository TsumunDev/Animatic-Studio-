//! Use the same bind-space faces in the two monitors, shot cards and Blender.
use super::*;
use crate::stage::textures::{self, Atlas, Rect};
use base64::{Engine, engine::general_purpose::STANDARD};

#[derive(Serialize, Clone, Copy)]
pub(super) struct Face {
    bone: usize,
    positions: [V; 4],
    pub(super) uv: [[f32; 2]; 4],
    texture: Option<usize>,
    color: [u8; 3],
}
pub(super) struct Surface<'a> {
    pub faces: Vec<Face>,
    images: Vec<(u32, u32, &'a [u8])>,
}
impl Surface<'_> {
    pub fn images(&self) -> Vec<serde_json::Value> {
        self.images.iter().map(|(width,height,pixels)|serde_json::json!({"width":width,"height":height,"rgba":STANDARD.encode(pixels)})).collect()
    }
}
const SIDES: [[usize; 4]; 6] = [
    [3, 1, 5, 7],
    [7, 5, 4, 6],
    [6, 4, 0, 2],
    [2, 0, 1, 3],
    [3, 7, 6, 2],
    [5, 1, 0, 4],
];
struct Part {
    bone: usize,
    center: V,
    size: V,
    uv: [f32; 2],
    span: V,
    cut: f32,
    inflate: f32,
}
impl Part {
    fn new(bone: usize, center: V, size: V, uv: [f32; 2]) -> Self {
        Self {
            bone,
            center,
            size,
            uv,
            span: size,
            cut: 0.,
            inflate: 0.,
        }
    }
    fn faces(self, [w, h]: [f32; 2]) -> [Face; 6] {
        let [x, _, z] = self.span;
        let [u, v] = self.uv;
        let t = v + z + self.cut;
        let len = self.size[1];
        let rects = [
            [u, t, z, len],
            [u + z, t, x, len],
            [u + z + x, t, z, len],
            [u + z + x + z, t, x, len],
            [u + z, v, x, z],
            [u + z + x, v, x, z],
        ];
        std::array::from_fn(|i| {
            let [l, t, a, b] = rects[i];
            let positions = SIDES[i].map(|n| {
                std::array::from_fn(|j| {
                    (self.center[j]
                        + (self.size[j] * 0.5 + self.inflate)
                            * if n & (1 << j) == 0 { -1. } else { 1. })
                        / 16.
                })
            });
            // Java uses a left-handed scene basis. Reverse winding for the exported mesh.
            let uv = [
                [l / w, t / h],
                [l / w, (t + b) / h],
                [(l + a) / w, (t + b) / h],
                [(l + a) / w, t / h],
            ];
            Face {
                bone: self.bone,
                positions: [positions[0], positions[3], positions[2], positions[1]],
                uv: [uv[0], uv[3], uv[2], uv[1]],
                texture: Some(0),
                color: [255; 3],
            }
        })
    }
}
pub(super) fn player() -> Vec<Face> {
    let mut faces = Vec::new();
    for outer in [false, true] {
        let mut add = |bone, center, size, uv, overlay, cut: f32| {
            let mut part = Part::new(bone, center, size, if outer { overlay } else { uv });
            if cut >= 0. {
                part.span[1] = 12.;
                part.cut = cut;
            }
            if outer {
                part.inflate = if bone == 2 { 0.5 } else { 0.24 };
            }
            faces.extend(part.faces([64., 64.]));
        };
        add(2, [0., 28., 0.], [8.; 3], [0., 0.], [32., 0.], -1.);
        add(1, [0., 18., 0.], [8., 12., 4.], [16., 16.], [16., 32.], -1.);
        for (bone, x, top, uv, overlay) in [
            (4, 6., 24., [40., 16.], [40., 32.]),
            (7, -6., 24., [32., 48.], [48., 48.]),
            (10, 2., 12., [0., 16.], [0., 32.]),
            (13, -2., 12., [16., 48.], [0., 48.]),
        ] {
            for (offset, cut, len) in [(0, 0., 6.), (1, 6., 4.), (2, 10., 2.)] {
                add(
                    bone + offset,
                    [x, top - cut - len * 0.5, 0.],
                    [4., len, 4.],
                    uv,
                    overlay,
                    cut,
                );
            }
        }
    }
    faces
}
pub(super) fn fox() -> Vec<Face> {
    let mut faces = Vec::new();
    for (bone, center, size, uv) in [
        (2, [0., 11.5, 7.], [8., 6., 6.], [1., 5.]),
        (2, [0., 9.5, 11.5], [4., 2., 3.], [6., 18.]),
        (3, [3., 15.5, 7.], [2., 2., 1.], [8., 1.]),
        (4, [-3., 15.5, 7.], [2., 2., 1.], [15., 1.]),
        (8, [2., 3., 4.], [2., 6., 2.], [4., 24.]),
        (10, [-2., 3., 4.], [2., 6., 2.], [4., 24.]),
        (12, [2., 3., -5.], [2., 6., 2.], [4., 24.]),
        (14, [-2., 3., -5.], [2., 6., 2.], [4., 24.]),
    ] {
        faces.extend(Part::new(bone, center, size, uv).faces([48., 32.]));
    }
    for (bone, center, size, uv) in [
        (1, [0., 8.5, -1.], [6., 11., 6.], [24., 15.]),
        (5, [0., 9., -10.], [4., 5., 5.], [30., 0.]),
        (6, [0., 10., -14.5], [4., 4., 5.], [30., 0.]),
    ] {
        let mut part = Part::new(bone, [0.; 3], size, uv);
        if bone == 6 {
            part.cut = 5.;
        }
        for mut face in part.faces([48., 32.]) {
            for p in &mut face.positions {
                *p = [p[0], center[1] / 16. - p[2], center[2] / 16. + p[1]];
            }
            faces.push(face);
        }
    }
    faces
}

impl Item {
    pub(super) fn surface<'a>(
        &'a self,
        atlas: &'a Atlas,
        model: &models::Model,
    ) -> Option<Surface<'a>> {
        if let Some(asset) = &self.asset {
            return asset.has_quads().then(|| Surface {
                faces: asset
                    .quads()
                    .map(|q| Face {
                        bone: q.bone,
                        positions: q.positions,
                        uv: q.uv,
                        texture: q.texture,
                        color: q.color,
                    })
                    .collect(),
                images: asset
                    .images()
                    .iter()
                    .map(|i| (i.width, i.height, &i.rgba[..]))
                    .collect(),
            });
        }
        if self.skin == 0 {
            return None;
        }
        let mut images = Vec::new();
        let mut image = |name: &str| {
            let tile = atlas.images.get(name)?;
            images.push((
                u32::from(tile.rect[2]),
                u32::from(tile.rect[3]),
                &tile.rgba[..],
            ));
            Some(images.len() - 1)
        };
        let faces = match self.model {
            0 | 1 => {
                image(&textures::skin(usize::from(self.skin - 1)))?;
                player()
            }
            2 => {
                image(textures::FOX)?;
                fox()
            }
            _ => {
                let planks = image("block/oak_planks")?;
                let log = image("block/oak_log").unwrap_or(planks);
                let leaves = image("block/oak_leaves").unwrap_or(planks);
                let metal = image("block/polished_deepslate").unwrap_or(log);
                let gold = image("block/gold_block").unwrap_or(planks);
                let mut faces = Vec::new();
                for c in &model.cubes {
                    let [r, g, _] = c.color;
                    let foliage = self.model == 4 && g > r;
                    for mut f in Part::new(
                        c.bone,
                        c.center.map(|v| v * 16.),
                        c.size.map(|v| v * 16.),
                        [0.; 2],
                    )
                    .faces([16.; 2])
                    {
                        let length = |i: usize, j: usize| {
                            (0..3)
                                .map(|k| (f.positions[i][k] - f.positions[j][k]).abs())
                                .sum::<f32>()
                        };
                        let (u, v) = (length(0, 1), length(0, 3));
                        f.uv = [[0., 0.], [u, 0.], [u, v], [0., v]];
                        f.texture = Some(if self.model == 5 && r == 158 {
                            gold
                        } else if self.model == 5 || (self.model == 3 && g > r) {
                            metal
                        } else if foliage {
                            leaves
                        } else if self.model == 4 || r < 110 {
                            log
                        } else {
                            planks
                        });
                        if foliage {
                            f.color = [105, 177, 66];
                        }
                        if self.model == 5 && r > 170 {
                            f.texture = None;
                            f.color = c.color;
                        }
                        faces.push(f);
                    }
                }
                faces
            }
        };
        Some(Surface { faces, images })
    }
}
pub(super) fn draw(
    item: &Item,
    model: &models::Model,
    joints: &[Joint],
    scene: &mut super::super::gpu::Scene,
    origin: [i32; 3],
    out: &mut Vec<Vertex>,
) -> bool {
    let (faces, tiles) = if let Some(asset) = item.asset.as_ref().filter(|a| a.has_quads()) {
        let tiles = asset
            .images()
            .iter()
            .map(|i| scene.image(i.width, i.height, &i.rgba))
            .collect::<Vec<_>>();
        let faces = asset
            .quads()
            .map(|q| Face {
                bone: q.bone,
                positions: q.positions,
                uv: q.uv,
                texture: q.texture,
                color: q.color,
            })
            .collect::<Vec<_>>();
        (faces, tiles)
    } else if let Some(surface) = item.surface(scene.atlas(), model) {
        let tiles = surface
            .images
            .iter()
            .map(|(_, _, buf)| {
                scene
                    .atlas()
                    .images
                    .values()
                    .find(|t| std::ptr::eq(&t.rgba[..], *buf))
                    .map_or([0; 4], |t| t.rect)
            })
            .collect();
        (surface.faces, tiles)
    } else {
        return false;
    };
    for face in faces {
        let joint = joints[face.bone];
        let pivot = model.bones[face.bone].pivot;
        let points: [V; 4] = face.positions.map(|p| {
            let wp = joint.point(std::array::from_fn(|n| p[n] - pivot[n]));
            std::array::from_fn(|n| (wp[n] - f64::from(origin[n])) as f32)
        });
        let rect: Rect = face.texture.map_or([0; 4], |i| tiles[i]);
        let a: V = std::array::from_fn(|i| points[1][i] - points[0][i]);
        let b: V = std::array::from_fn(|i| points[2][i] - points[0][i]);
        let [x, y, z] = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let light = (0.86
            + (x * 0.08 + y * 0.15 + z * 0.05) / (x * x + y * y + z * z).sqrt().max(0.000001))
        .min(1.);
        let rgb = if item.asset.is_some() && rect[2] != 0 {
            [255; 3]
        } else {
            face.color
        };
        let [r, g, b] = rgb.map(|c| (c as f32 * light).round() as u8);
        for i in [0, 1, 2, 0, 2, 3] {
            out.push(Vertex {
                position: points[i],
                color: [r, g, b, 255],
                rect,
                uv: face.uv[i],
            });
        }
    }
    true
}

// Fit the evaluated geometry, including attachments and mesh-only actors.
impl Cast {
    pub(super) fn framing_view(
        &self,
        item: &Item,
        frame: u32,
        preview: Option<RootPreview<'_>>,
        atlas: &Atlas,
        mut view: View,
    ) -> Option<(View, f32)> {
        let (model, joints) = self.evaluate_preview(item, frame, preview);
        let aspect = view.aspect;
        let axes = motion::basis(view);
        let origin = joints.first()?.p;
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        let mut include = |bone: usize, local: V| {
            let world = joints[bone].point(std::array::from_fn(|i| {
                local[i] - model.bones[bone].pivot[i]
            }));
            for (i, axis) in axes.iter().enumerate() {
                let v = (0..3)
                    .map(|a| (world[a] - origin[a]) * f64::from(axis[a]))
                    .sum::<f64>();
                min[i] = min[i].min(v);
                max[i] = max[i].max(v);
            }
        };
        if let Some(surface) = item.surface(atlas, &model) {
            for face in surface.faces {
                for point in face.positions {
                    include(face.bone, point);
                }
            }
        } else {
            for cube in &model.cubes {
                for n in 0..8 {
                    include(
                        cube.bone,
                        std::array::from_fn(|a| {
                            cube.center[a]
                                + cube.size[a] * if n & (1 << a) == 0 { -0.5 } else { 0.5 }
                        }),
                    );
                }
            }
        }
        let half: Point = std::array::from_fn(|a| (max[a] - min[a]) * 0.5);
        let radius = 1.38 * half[1].max(half[0] / f64::from(aspect));
        let distance = if view.ortho {
            view.scale = (radius as f32 * 2.).clamp(0.05, 4096.);
            half[2] + radius.max(2.)
        } else {
            half[2] + radius / f64::from((view.fov.to_radians() * 0.5).tan())
        }
        .max(0.4);
        view.eye = std::array::from_fn(|a| {
            origin[a]
                + (0..3)
                    .map(|i| (min[i] + half[i]) * f64::from(axes[i][a]))
                    .sum::<f64>()
                - distance * f64::from(axes[2][a])
        });
        view.validate().ok()?;
        Some((view, distance as f32))
    }
}
#[cfg(test)]
mod framing_tests {
    use super::*;
    #[test]
    fn animated_selection_fits_both_frames() {
        let cast = super::super::tests::valley();
        for aspect in [16. / 9., 9. / 16.] {
            for item in &cast.items {
                for frame in [0, 156, 288] {
                    let (view, _) = cast
                        .framing_view(
                            item,
                            frame,
                            None,
                            &Atlas::default(),
                            View {
                                aspect,
                                yaw: 17.,
                                pitch: 13.,
                                ..View::default()
                            },
                        )
                        .unwrap();
                    assert_eq!((view.yaw, view.pitch), (17., 13.));
                    let rect = egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(800. * aspect, 800.),
                    );
                    let (model, joints) = cast.evaluate(item, frame);
                    for cube in &model.cubes {
                        for n in 0..8 {
                            let point = joints[cube.bone].point(std::array::from_fn(|a| {
                                cube.center[a] - model.bones[cube.bone].pivot[a]
                                    + cube.size[a] * if n & (1 << a) == 0 { -0.5 } else { 0.5 }
                            }));
                            assert!(
                                rect.shrink(5.)
                                    .contains(motion::project(view, point, rect).unwrap())
                            );
                        }
                    }
                }
            }
        }
    }
}
