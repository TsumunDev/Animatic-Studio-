use super::*;
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Joint {
    pub p: Point,
    pub axes: [V; 3],
}
pub(super) fn bounded_angle(angle: f32) -> f32 {
    if (-720.0..=720.).contains(&angle) {
        angle
    } else {
        (angle + 180.).rem_euclid(360.) - 180.
    }
}

pub(super) fn rotate([x, y, z]: V, [ax, ay, az]: V) -> V {
    let (a, b) = ax.to_radians().sin_cos();
    let (c, d) = ay.to_radians().sin_cos();
    let (e, f) = az.to_radians().sin_cos();
    let (y, z) = (y * b - z * a, z * b + y * a);
    let (x, z) = (x * d + z * c, z * d - x * c);
    [x * f - y * e, y * f + x * e, z]
}
pub(in crate::stage) struct Articulation {
    pub id: usize,
    pub name: String,
    pub parent: Option<usize>,
    pub rotation: V,
}

impl Item {
    pub(in crate::stage) fn articulations(&self, frame: u32) -> Vec<Articulation> {
        let key = self.sample(frame);
        self.rig(0, 0.)
            .bones
            .into_iter()
            .enumerate()
            .map(|(id, bone)| Articulation {
                id,
                name: bone.name,
                parent: bone.parent,
                rotation: key.angle(id),
            })
            .collect()
    }

    pub(in crate::stage) fn set_articulated_pose_at(
        &mut self,
        frame: u32,
        root: Option<(Point, f32)>,
        rotations: &[(usize, V)],
    ) -> R<()> {
        if !self.actor() {
            return Err("Choisis un acteur.".into());
        }
        self.update_pose_at(frame, root, rotations)
    }

    pub(super) fn update_pose_at(
        &mut self,
        frame: u32,
        root: Option<(Point, f32)>,
        rotations: &[(usize, V)],
    ) -> R<()> {
        if !self.can_move_root() {
            return Err("Élément masqué, verrouillé ou attaché.".into());
        }
        if let Some((position, yaw)) = root {
            validate_root_pose(position, yaw)?;
        }
        if !rotations.is_empty() {
            let bones = self.rig(0, 0.).bones.len();
            if rotations.len() > bones
                || rotations.iter().enumerate().any(|(i, (bone, angles))| {
                    *bone >= bones
                        || rotations[..i].iter().any(|(b, _)| b == bone)
                        || angles.iter().any(|x| !(-720.0..=720.).contains(x))
                })
            {
                return Err("Articulations ou angles hors limites.".into());
            }
        }
        let frame = if self.actor() { frame } else { 0 };
        let mut key = self.sample(frame);
        let original = key.clone();
        let (position, yaw) = root.unwrap_or((key.pos, key.yaw));
        key.apply_pose(position, yaw, rotations);
        if key != original {
            self.insert(key, frame);
        }
        Ok(())
    }
}

impl Keyframe {
    fn apply_pose(&mut self, position: Point, yaw: f32, rotations: &[(usize, V)]) {
        self.pos = position;
        self.yaw = yaw;
        for &(bone, angles) in rotations {
            self.set_angle(bone, angles);
        }
    }
}

impl Joint {
    pub(super) fn dir(self, d: V) -> V {
        std::array::from_fn(|i| {
            self.axes[0][i] * d[0] + self.axes[1][i] * d[1] + self.axes[2][i] * d[2]
        })
    }
    pub(super) fn point(self, d: V) -> Point {
        let v = self.dir(d);
        std::array::from_fn(|i| self.p[i] + f64::from(v[i]))
    }
    fn child(self, delta: V, angles: V, scale: f32) -> Self {
        Self {
            p: self.point(delta),
            axes: std::array::from_fn(|i| {
                let mut v = [0.; 3];
                v[i] = scale;
                self.dir(rotate(v, angles))
            }),
        }
    }
    pub fn draw(
        self,
        vertices: &mut Vec<Vertex>,
        origin: [i32; 3],
        center: V,
        size: V,
        rgb: [u8; 3],
    ) {
        let base = self.point(center);
        let points: [V; 8] = std::array::from_fn(|i| {
            let d = self.dir(std::array::from_fn(|j| {
                size[j] * if i & (1 << j) == 0 { -0.5 } else { 0.5 }
            }));
            std::array::from_fn(|a| (base[a] - f64::from(origin[a])) as f32 + d[a])
        });
        for (axis, positive, face) in [
            (0, false, [0, 4, 6, 2]),
            (0, true, [1, 3, 7, 5]),
            (1, false, [0, 1, 5, 4]),
            (1, true, [2, 6, 7, 3]),
            (2, false, [0, 2, 3, 1]),
            (2, true, [4, 5, 7, 6]),
        ] {
            let [x, y, z] = self.axes[axis];
            let length = (x * x + y * y + z * z).sqrt().max(0.001);
            let light = (0.80
                + (if positive { 1. } else { -1. }) * (0.11 * x + 0.20 * y + 0.06 * z) / length)
                .min(1.0);
            let [r, g, b] = rgb.map(|c| (c as f32 * light).round() as u8);
            for i in [0, 1, 2, 0, 2, 3] {
                vertices.push(Vertex {
                    position: points[face[i]],
                    color: [r, g, b, 255],
                    uv: [0.; 2],
                    rect: [0; 4],
                });
            }
        }
    }
}
impl Cast {
    pub(super) fn prop_root(
        &self,
        item: &Item,
        key: &Keyframe,
        scale: f32,
        frame: u32,
        preview: Option<RootPreview<'_>>,
    ) -> Joint {
        if let Some(grip) = item.grip(frame) {
            return grip.world(self, frame, preview);
        }
        let (world, offset) = if let Some(link) = &item.link {
            let parent = self
                .items
                .iter()
                .find(|p| p.id == link.target)
                .expect("validated attachment");
            (
                self.evaluate_preview(parent, frame, preview).1[link.bone],
                link.offset,
            )
        } else {
            (
                Joint {
                    p: key.pos,
                    axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
                },
                [0.; 3],
            )
        };
        world.child(offset, [0., key.yaw, 0.], scale)
    }

    pub(super) fn evaluate(&self, item: &Item, frame: u32) -> (models::Model, Vec<Joint>) {
        self.evaluate_preview(item, frame, None)
    }
    pub(super) fn evaluate_preview(
        &self,
        item: &Item,
        frame: u32,
        preview: Option<RootPreview<'_>>,
    ) -> (models::Model, Vec<Joint>) {
        let mut key = item.sample(frame);
        let mut scale = item.scale;
        if let Some(root) = preview.filter(|p| p.id == item.id) {
            key.apply_pose(root.pos, root.yaw, root.rotations);
            scale = root.scale.unwrap_or(scale);
        }
        let time = (i64::from(frame) - i64::from(key.start)) as f32 * key.speed / 24.;
        let model = item.rig(key.clip, time);
        let root = self.prop_root(item, &key, scale, frame, preview);
        let offsets = item.asset.as_ref().map(|a| a.offsets(key.clip, time));
        let mut joints: Vec<Joint> = Vec::with_capacity(model.bones.len());
        for (i, bone) in model.bones.iter().enumerate() {
            let (parent, base) = bone.parent.map_or((root, [0., -model.lift, 0.]), |p| {
                (joints[p], model.bones[p].pivot)
            });
            let correction = key.angle(i);
            let (delta, scale) = offsets.as_ref().map_or(([0.; 3], [1.; 3]), |a| a[i]);
            let mut joint = parent.child(
                std::array::from_fn(|a| bone.pivot[a] - base[a] + delta[a]),
                std::array::from_fn(|a| bone.rotation[a] + correction[a]),
                1.,
            );
            for (axis, s) in joint.axes.iter_mut().zip(scale) {
                *axis = axis.map(|x| x * s);
            }
            joints.push(joint);
        }
        // Preserve floor contact on the built-in rigs, including the recovery from a jump.
        if item.actor() && item.asset.is_none() {
            let contact = lowest(&model, &joints);
            let delta = key.pos[1] + f64::from(model.lift * scale) - contact;
            for joint in &mut joints {
                joint.p[1] += delta;
            }
        }
        (model, joints)
    }
}

pub(super) fn lowest(model: &models::Model, joints: &[Joint]) -> f64 {
    model
        .cubes
        .iter()
        .map(|cube| {
            let joint = joints[cube.bone];
            let pivot = model.bones[cube.bone].pivot;
            let center = joint.point(std::array::from_fn(|i| cube.center[i] - pivot[i]));
            let extent = (0..3)
                .map(|i| joint.axes[i][1].abs() * cube.size[i] * 0.5)
                .sum::<f32>();
            center[1] - f64::from(extent)
        })
        .fold(f64::INFINITY, f64::min)
}
