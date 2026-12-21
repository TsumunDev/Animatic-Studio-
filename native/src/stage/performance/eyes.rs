//! An inspection lens follows the evaluated rig without editing it or a camera.
use super::{super::View, *};

impl Cast {
    pub(in crate::stage) fn actor_eye(&self, id: u64, frame: u32, lens: View) -> Option<View> {
        let actor = self
            .items
            .iter()
            .find(|a| a.id == id && a.actor() && a.visible_in(self, frame))?;
        let (model, joints) = self.evaluate(actor, frame);
        let name = |n: &str| n.to_lowercase().replace([' ', '_', '.'], "");
        let eyes = model
            .bones
            .iter()
            .position(|b| matches!(name(&b.name).as_str(), "eyes" | "eye" | "yeux"));
        let head = eyes.or_else(|| {
            model
                .bones
                .iter()
                .position(|b| matches!(name(&b.name).as_str(), "head" | "tête" | "tete"))
        })?;
        let joint = joints[head];
        let anchor = if eyes.is_some() {
            [0.; 3]
        } else {
            let mut height = 0.16_f32;
            let mut front = 0.30_f32;
            for cube in model.cubes.iter().filter(|c| c.bone == head) {
                height =
                    height.max(cube.center[1] - model.bones[head].pivot[1] + cube.size[1] * 0.22);
                front = front
                    .max(cube.center[2] - model.bones[head].pivot[2] + cube.size[2] * 0.5 + 0.03);
            }
            [0., height, front]
        };
        let direction = joint.axes[2];
        let horizontal = direction[0].hypot(direction[2]);
        if horizontal.hypot(direction[1]) < 1e-5 {
            return None;
        }
        let view = View {
            eye: joint.point(anchor),
            yaw: (-direction[0]).atan2(direction[2]).to_degrees(),
            pitch: (-direction[1])
                .atan2(horizontal)
                .to_degrees()
                .clamp(-89.95, 89.95),
            ortho: false,
            ..lens
        };
        view.validate().ok().map(|_| view)
    }
}
