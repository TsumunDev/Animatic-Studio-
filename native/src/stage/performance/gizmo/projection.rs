use crate::stage::{View, motion};
use eframe::egui::{Pos2, Rect, Vec2, vec2};

use super::Point;

const GAP: f32 = 13.;
const LENGTH: f32 = 54.;
const HIT_WIDTH: f32 = 8.;

#[derive(Clone, Copy)]
pub(super) struct Guide {
    pub center: Pos2,
    pub tip: Pos2,
    pub axis: Point,
    direction: Vec2,
    pixels_per_block: f64,
    depth_per_block: f64,
}

impl Guide {
    pub fn from_view(view: View, rect: Rect, root: Point, axis: Point) -> Option<Self> {
        let center = motion::project(view, root, rect)?;
        let [right, up, forward] = motion::basis(view);
        let dot = |a: Point, b: [f32; 3]| {
            a.into_iter()
                .zip(b)
                .map(|(x, y)| x * f64::from(y))
                .sum::<f64>()
        };
        let depth = dot(std::array::from_fn(|i| root[i] - view.eye[i]), forward);
        let (height, depth_per_block) = if view.ortho {
            (f64::from(view.scale), 0.)
        } else {
            (
                2. * depth * f64::from((view.fov.to_radians() / 2.).tan()),
                dot(axis, forward) / depth,
            )
        };
        let scale = f64::from(rect.height()) / height;
        // The image of a world axis is a line, but depth makes its scale vary along it.
        let tangent = vec2(dot(axis, right) as f32, -dot(axis, up) as f32) * scale as f32
            - (center - rect.center()) * depth_per_block as f32;
        let pixels_per_block = f64::from(tangent.length());
        if !pixels_per_block.is_finite() || pixels_per_block <= scale * 0.035 {
            return None;
        }
        let direction = tangent.normalized();
        let mut length = LENGTH;
        if depth_per_block > 0. {
            let vanishing = pixels_per_block / depth_per_block;
            length = length.min((0.6 * vanishing) as f32);
        }
        (length >= GAP + 12.).then_some(Self {
            center,
            tip: center + direction * length,
            axis,
            direction,
            pixels_per_block,
            depth_per_block,
        })
    }

    fn distance(self, pointer: Pos2) -> Option<f32> {
        let along = (pointer - self.center).dot(self.direction);
        if along < GAP {
            return None;
        }
        let length = self.tip.distance(self.center);
        let nearest = self.center + self.direction * along.min(length);
        let distance = nearest.distance(pointer);
        (distance <= HIT_WIDTH).then_some(distance)
    }

    pub fn displacement(self, travel: Vec2) -> Option<f64> {
        let pixels = f64::from(travel.dot(self.direction));
        let denominator = self.pixels_per_block - pixels * self.depth_per_block;
        (denominator > self.pixels_per_block * 0.025).then_some(pixels / denominator)
    }
}

pub(super) const RING_RADIUS: f32 = 76.;

#[derive(Clone, Copy)]
pub(super) struct Ring {
    pub center: Pos2,
}

impl Ring {
    pub fn from_view(view: View, rect: Rect, root: Point) -> Option<Self> {
        let center = motion::project(view, root, rect)?;
        rect.contains(center).then_some(Self { center })
    }

    pub fn angle(self, pointer: Pos2) -> Option<f32> {
        let offset = pointer - self.center;
        (offset.length_sq() >= (RING_RADIUS * 0.25).powi(2)).then(|| offset.y.atan2(offset.x))
    }

    pub fn point(self, angle: f32) -> Pos2 {
        self.center + vec2(angle.cos(), angle.sin()) * RING_RADIUS
    }
}

#[derive(Clone, Copy)]
pub(super) enum Handle {
    Axis(usize, Guide),
    Yaw(Ring),
    Scale,
}

#[derive(Clone, Copy)]
pub(super) struct Handles {
    pub axes: [Option<Guide>; 3],
    pub ring: Option<Ring>,
}

impl Handles {
    pub fn new(view: View, rect: Rect, root: Point, yaw: f32, local: bool) -> Self {
        let axes = std::array::from_fn(|axis| {
            let mut direction = [0.; 3];
            direction[axis] = 1.;
            if local {
                direction = super::super::pose::rotate(direction, [0., yaw, 0.]);
            }
            Guide::from_view(view, rect, root, direction.map(f64::from))
                .filter(|guide| rect.contains(guide.center))
        });
        Self {
            axes,
            ring: Ring::from_view(view, rect, root),
        }
    }

    pub fn hit(self, rect: Rect, pointer: Pos2) -> Option<Handle> {
        if !rect.contains(pointer) {
            return None;
        }
        if let Some(ring) = self.ring
            && Rect::from_center_size(ring.center, Vec2::splat(16.)).contains(pointer)
        {
            return Some(Handle::Scale);
        }
        if let Some(ring) = self.ring
            && (ring.center.distance(pointer) - RING_RADIUS).abs() <= HIT_WIDTH
        {
            return Some(Handle::Yaw(ring));
        }
        self.axes
            .into_iter()
            .enumerate()
            .filter_map(|(axis, guide)| {
                let guide = guide?;
                Some((axis, guide, guide.distance(pointer)?))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(axis, guide, _)| Handle::Axis(axis, guide))
    }
}
