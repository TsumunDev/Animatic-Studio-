use super::{
    Handle, Item, Keyframe, Point, ROOT_LIMITS, View,
    projection::{Guide, Handles, Ring},
};
use crate::stage::story::Board;
use eframe::egui::{Pos2, Rect};

#[derive(Default, Clone, Copy)]
pub(super) enum Support {
    #[default]
    Free,
    Found(f64),
    Missing,
}

pub(super) struct Drag {
    pub support: Support,
    initial_scale: f32,
    scale: f32,
    pub id: u64,
    frame: u32,
    key: Keyframe,
    pub view: View,
    rect: Rect,
    local: bool,
    pub handle: Handle,
    press: Pos2,
    anchor: Pos2,
    previous: Pos2,
    moved: bool,
    travel: f64,
    base_travel: f64,
    delta: f64,
}

impl Drag {
    pub fn start(
        item: &Item,
        frame: u32,
        view: View,
        rect: Rect,
        local: bool,
        press: Pos2,
    ) -> Option<Self> {
        let key = item.sample(frame);
        let handle = Handles::new(view, rect, key.pos, key.yaw, local).hit(rect, press)?;
        Some(Self {
            support: Support::Free,
            initial_scale: item.scale,
            scale: item.scale,
            id: item.id,
            frame,
            key,
            view,
            rect,
            local,
            handle,
            press,
            anchor: press,
            previous: press,
            moved: false,
            travel: 0.,
            base_travel: 0.,
            delta: 0.,
        })
    }

    pub fn update(&mut self, rect: Rect, pointer: Pos2, snap: bool) -> bool {
        if (rect.min.distance(self.rect.min) > 1. || rect.max.distance(self.rect.max) > 1.)
            && !self.reframe(rect)
        {
            return false;
        }
        self.moved |= self.press.distance_sq(pointer) >= 9.;
        if !self.moved {
            return true;
        }
        let previous = std::mem::replace(&mut self.previous, pointer);
        match self.handle {
            Handle::Axis(axis, guide) => {
                let Some(travel) = guide.displacement(pointer - self.anchor) else {
                    return false;
                };
                self.travel = self.base_travel + travel;
                let travel = if self.travel.abs() < 0.000_001 {
                    0.
                } else if snap && self.local {
                    self.travel.round()
                } else if snap {
                    (self.key.pos[axis] + self.travel).round() - self.key.pos[axis]
                } else {
                    self.travel
                };
                let (low, high) = self
                    .key
                    .pos
                    .into_iter()
                    .zip(ROOT_LIMITS)
                    .zip(guide.axis)
                    .filter(|(_, dir)| *dir != 0.)
                    .fold(
                        (f64::NEG_INFINITY, f64::INFINITY),
                        |(low, high), ((start, limit), dir)| {
                            let a = (-limit - start) / dir;
                            let b = (limit - start) / dir;
                            (low.max(a.min(b)), high.min(a.max(b)))
                        },
                    );
                self.delta = travel.clamp(low, high);
            }
            Handle::Scale => {
                let pixels = self.press.y - pointer.y;
                let scale = self.initial_scale * (pixels / 110.).exp2();
                self.scale = if pixels.abs() < 0.5 {
                    self.initial_scale
                } else if snap {
                    ((scale * 10.).round() / 10.).clamp(0.05, 10.)
                } else {
                    scale.clamp(0.05, 10.)
                };
            }
            Handle::Yaw(ring) => {
                if let (Some(a), Some(b)) = (ring.angle(previous), ring.angle(pointer)) {
                    let step = (b - a).to_degrees();
                    self.travel += f64::from((step + 180.).rem_euclid(360.) - 180.);
                }
                self.delta = if snap {
                    (self.travel / 15.).round() * 15.
                } else {
                    self.travel
                };
            }
        }
        true
    }

    fn reframe(&mut self, rect: Rect) -> bool {
        // Panel reflow or a resize changes the screen mapping, but should not erase a held pose.
        self.handle = match self.handle {
            Handle::Axis(axis, guide) => {
                let Some(guide) = Guide::from_view(self.view, rect, self.key.pos, guide.axis)
                else {
                    return false;
                };
                self.anchor = self.previous;
                self.base_travel = self.travel;
                Handle::Axis(axis, guide)
            }
            Handle::Scale => Handle::Scale,
            Handle::Yaw(_) => {
                let Some(ring) = Ring::from_view(self.view, rect, self.key.pos) else {
                    return false;
                };
                Handle::Yaw(ring)
            }
        };
        self.rect = rect;
        true
    }

    pub fn matches(&self, item: &Item, frame: u32) -> bool {
        self.id == item.id
            && self.frame == frame
            && self.initial_scale == item.scale
            && item.can_move_root()
            && self.key == item.sample(frame)
    }

    pub fn follow_ground(&mut self, enabled: bool, ground: impl FnOnce(f64, f64) -> Option<f64>) {
        self.support = Support::Free;
        if enabled && matches!(self.handle, Handle::Axis(0 | 2, _)) && self.delta != 0. {
            let [x, _, z] = self.position();
            self.support = ground(x, z).map_or(Support::Missing, Support::Found);
        }
    }

    pub fn position(&self) -> Point {
        let Handle::Axis(_, guide) = self.handle else {
            return self.key.pos;
        };
        std::array::from_fn(|i| {
            if i == 1
                && let Support::Found(top) = self.support
            {
                return top;
            }
            let limit = ROOT_LIMITS[i];
            (self.key.pos[i] + guide.axis[i] * self.delta).clamp(-limit, limit)
        })
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn yaw(&self) -> f32 {
        if !matches!(self.handle, Handle::Yaw(_))
            || ((self.delta + 180.).rem_euclid(360.) - 180.).abs() < 0.0001
        {
            return self.key.yaw;
        }
        super::super::pose::bounded_angle((f64::from(self.key.yaw) + self.delta) as f32)
    }

    pub fn delta(&self) -> f64 {
        self.delta
    }

    pub fn pointer(&self) -> Pos2 {
        self.previous
    }

    pub fn commit(self, board: &mut Board) {
        if matches!(self.support, Support::Missing) {
            board.error("Déplacement annulé · aucun sol à cet endroit.".into());
            return;
        }
        let pos = self.position();
        let yaw = self.yaw();
        if (pos, yaw, self.scale) == (self.key.pos, self.key.yaw, self.initial_scale) {
            return;
        }
        board.edit(false, |cut, cursor| {
            let item = cut
                .cast
                .items
                .iter_mut()
                .find(|item| self.matches(item, cursor.head))
                .ok_or("Transformation annulée · l’élément ou l’image a changé.")?;
            if matches!(self.handle, Handle::Scale) {
                // Scale belongs to the instance. It must not split an animation span.
                item.scale = self.scale;
                Ok(())
            } else {
                item.update_root_at(self.frame, pos, yaw)
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::vec2;

    #[test]
    fn horizontal_snap_checks_support_and_commits_height_in_the_same_key() {
        let mut board = Board::default();
        board.doc.cut.cast.next = 2;
        board.doc.cut.cast.items.push(Item::new(1, 0, [0., 1., 8.]));
        let initial = board.doc.cut.cast.clone();
        let view = View {
            ortho: true,
            scale: 8.,
            ..Default::default()
        };
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(800., 400.));
        let at = Handles::new(view, rect, [0., 1., 8.], 0., false).axes[0]
            .unwrap()
            .tip;
        let start = || Drag::start(&initial.items[0], 0, view, rect, false, at).unwrap();
        let mut drag = start();
        drag.follow_ground(true, |_, _| panic!("A press must not move Y"));
        drag.update(rect, at - vec2(50., 0.), true);
        drag.follow_ground(true, |_, _| None);
        drag.commit(&mut board);
        assert_eq!(board.doc.cut.cast, initial);
        let mut drag = start();
        drag.update(rect, at - vec2(50., 0.), true);
        drag.follow_ground(true, |x, z| {
            assert_eq!([x, z], [1., 8.]);
            Some(1.5)
        });
        assert_eq!(drag.position(), [1., 1.5, 8.]);
        drag.follow_ground(false, |_, _| panic!("Free mode must not query height"));
        assert_eq!(drag.position(), [1., 1., 8.]);
        drag.follow_ground(true, |_, _| Some(2.5));
        drag.commit(&mut board);
        assert_eq!(
            board.doc.cut.cast.items[0].context(0).position,
            [1., 2.5, 8.]
        );
        board.undo(false);
        assert_eq!(board.doc.cut.cast, initial);
    }
}
