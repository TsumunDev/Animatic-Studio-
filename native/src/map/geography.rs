use super::{Camera, Rect, selection::Unit};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, PointerButton, Pos2, Stroke, StrokeKind,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pick {
    Spawn,
    Waypoint(u64),
    Relief,
}

#[derive(Clone, Copy)]
pub(crate) enum Action {
    Insert(Pick, [i32; 2]),
    Move(u64, u64, [i32; 2]),
}

pub(crate) struct Footprint {
    pub bounds: [i32; 4],
    pub label: String,
    pub delivered: bool,
}

pub(crate) struct Path {
    pub id: u64,
    pub color: Color32,
    pub points: Vec<(u64, [i32; 2], String)>,
    pub leading: bool,
}

#[derive(Default)]
pub(crate) struct Overlay {
    pub spawn: Option<([i32; 2], String)>,
    pub footprints: Vec<Footprint>,
    pub routes: Vec<Path>,
    pub pick: Option<Pick>,
    pub editing: Option<u64>,
    pub relief: Vec<([i32; 2], bool)>,
}

#[derive(Default)]
pub(super) struct Geography {
    overlay: Overlay,
    drag: Option<(u64, u64)>,
    place: Option<Action>,
}

fn screen(camera: Camera, rect: Rect, [x, z]: [i32; 2]) -> Pos2 {
    camera.world_to_screen(
        rect,
        [(f64::from(x) + 0.5) / 16., (f64::from(z) + 0.5) / 16.],
    )
}

fn block(camera: Camera, rect: Rect, pos: Pos2) -> [i32; 2] {
    camera
        .screen_to_world(rect, pos)
        .map(|p| (p * 16.).floor() as i32)
}

impl Geography {
    pub(super) fn set(&mut self, overlay: Overlay) {
        if self.overlay.editing != overlay.editing || self.overlay.pick != overlay.pick {
            self.drag = None;
        }
        self.overlay = overlay;
    }

    pub(super) fn take(&mut self) -> Option<Action> {
        self.place.take()
    }

    pub(super) fn input(&mut self, camera: Camera, rect: Rect, response: &egui::Response) -> bool {
        if let Some(pick) = self.overlay.pick {
            if let Some(pos) = response
                .interact_pointer_pos()
                .filter(|pos| response.clicked_by(PointerButton::Primary) && rect.contains(*pos))
            {
                self.place = Some(Action::Insert(pick, block(camera, rect, pos)));
            }
            response.clone().on_hover_cursor(CursorIcon::Crosshair);
            return true;
        }
        if self.drag.is_none()
            && response.drag_started_by(PointerButton::Primary)
            && let Some(origin) = response.ctx.input(|i| i.pointer.press_origin())
            && let Some(route) = self
                .overlay
                .routes
                .iter()
                .find(|r| Some(r.id) == self.overlay.editing)
            && let Some(&(id, _, _)) = route
                .points
                .iter()
                .rev()
                .find(|(_, p, _)| screen(camera, rect, *p).distance(origin) <= 11.)
        {
            self.drag = Some((route.id, id));
        }
        if let Some((route, point)) = self.drag {
            response.clone().on_hover_cursor(CursorIcon::Grabbing);
            if response.drag_stopped_by(PointerButton::Primary) {
                if let Some(pos) = response
                    .interact_pointer_pos()
                    .filter(|pos| rect.contains(*pos))
                {
                    self.place = Some(Action::Move(route, point, block(camera, rect, pos)));
                }
                self.drag = None;
            }
            return true;
        }
        false
    }

    pub(super) fn paint(&self, camera: Camera, rect: Rect, ui: &egui::Ui) {
        let painter = ui.painter_at(rect);
        for &([x, z], pending) in &self.overlay.relief {
            let frame = Unit::Block.screen_rect(camera, rect, [x, z, x, z]);
            if rect.intersects(frame) {
                let fill = if pending {
                    Color32::from_rgba_unmultiplied(255, 190, 85, 160)
                } else {
                    Color32::from_rgba_unmultiplied(105, 202, 242, 125)
                };
                painter.rect_filled(frame.expand(0.35), 0., fill);
            }
        }
        for f in &self.overlay.footprints {
            let frame = Unit::Block.screen_rect(camera, rect, f.bounds);
            if !rect.intersects(frame) {
                continue;
            }
            let color = if f.delivered {
                Color32::from_rgb(112, 221, 175)
            } else {
                Color32::from_rgb(255, 190, 96)
            };
            painter.rect_stroke(
                frame,
                0.,
                Stroke::new(if f.delivered { 2.4 } else { 1.5 }, color),
                StrokeKind::Inside,
            );
            if frame.width() > 19. {
                painter.text(
                    frame.left_top() + egui::vec2(4., 3.),
                    Align2::LEFT_TOP,
                    &f.label,
                    FontId::monospace(11.),
                    color,
                );
            }
        }
        for r in &self.overlay.routes {
            let live = |id, coords| {
                if self.drag == Some((r.id, id)) {
                    ui.input(|i| i.pointer.interact_pos()).map_or_else(
                        || screen(camera, rect, coords),
                        |p| {
                            egui::pos2(
                                p.x.clamp(rect.min.x, rect.max.x),
                                p.y.clamp(rect.min.y, rect.max.y),
                            )
                        },
                    )
                } else {
                    screen(camera, rect, coords)
                }
            };
            let color = if r.leading {
                r.color
            } else {
                r.color.gamma_multiply(0.52)
            };
            let mut last = None;
            for (id, point, note) in &r.points {
                let p = live(*id, *point);
                if let Some(last) = last {
                    painter.line_segment(
                        [last, p],
                        Stroke::new(if r.leading { 2.7 } else { 1.5 }, color),
                    );
                }
                if rect.contains(p) {
                    painter.circle_filled(p, if r.leading { 4.5 } else { 3.2 }, color);
                    if !note.is_empty()
                        && ui
                            .input(|i| i.pointer.hover_pos())
                            .is_some_and(|pointer| pointer.distance(p) <= 12.)
                    {
                        painter.text(
                            p + egui::vec2(8., -3.),
                            Align2::LEFT_BOTTOM,
                            note,
                            FontId::monospace(12.),
                            Color32::WHITE,
                        );
                    }
                }
                last = Some(p);
            }
        }
        if let Some((point, title)) = &self.overlay.spawn {
            let p = screen(camera, rect, *point);
            if rect.contains(p) {
                let fill = Color32::from_rgb(183, 221, 255);
                painter.circle_stroke(p, 8., Stroke::new(1.7, fill));
                painter.circle_filled(p, 2.4, fill);
                painter.text(
                    p + egui::vec2(11., 0.),
                    Align2::LEFT_CENTER,
                    title,
                    FontId::monospace(12.),
                    fill,
                );
            }
        }
    }
}
