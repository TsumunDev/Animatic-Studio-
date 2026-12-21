//! Stage markers, click placement, and brush overlay routing.
use super::*;
use crate::{WARN, studio::theme};
use egui::Ui;

impl Live {
    pub(in crate::stage) fn stage_overlay(
        &mut self,
        ui: &Ui,
        rect: egui::Rect,
        response: &egui::Response,
    ) {
        if self.acting_overlay(ui, rect, response) || self.editor.poses.comparing() {
            return;
        }
        if self.editor.place || !self.editor.open {
            self.brush.mode = 0;
        }
        if self.brush.mode != 0 {
            return self.brush_overlay(ui, rect, response);
        }
        self.handoff_overlay(ui, rect);
        let prefs = theme::workshop(ui.ctx());
        let view = self.rig.free;
        let cast = &self.board.doc.cut.cast;
        let t = self.board.doc.pos.head;
        let painter = ui.painter_at(rect);
        let click = response
            .interact_pointer_pos()
            .filter(|p| response.clicked() && rect.contains(*p));
        if self.editor.place {
            painter.text(
                rect.center_top() + egui::vec2(0., 8.),
                egui::Align2::CENTER_TOP,
                "Cliquer sur le sol   /   Échap pour quitter",
                egui::FontId::monospace(14.),
                WARN,
            );
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.editor.place = false;
            }
            if let Some(p) = click {
                let Some(pos) = self
                    .floor
                    .hit(view, (p - rect.center()) * (2. / rect.height()))
                else {
                    self.board.error("Vise la surface du terrain.".into());
                    return;
                };
                self.board.edit(false, |cut, _| {
                    if let Some(s) = cut.cast.items.iter_mut().find(|s| {
                        Some(s.id) == self.editor.selected && !s.locked && s.link.is_none()
                    }) {
                        let mut key = s.sample(t);
                        key.pos = pos;
                        s.insert(key, if s.actor() { t } else { 0 });
                    }
                    Ok(())
                });
                self.editor.place = false;
                return;
            }
        }
        for item in cast.items.iter().filter(|s| s.visible_in(cast, t)) {
            let selected = Some(item.id) == self.editor.selected;
            let (m, j) = cast.evaluate(item, t);
            let project = |i: usize| motion::project(view, j[i].p, rect);
            if selected && self.editor.bones {
                for (i, b) in m.bones.iter().enumerate() {
                    if let Some(p) = project(i) {
                        if let Some(q) = b.parent.and_then(project) {
                            painter.line_segment([q, p], egui::Stroke::new(1.7, theme::accent(ui)));
                        }
                        painter.circle_filled(
                            p,
                            if i == self.editor.bone { 4. } else { 2.6 },
                            WARN,
                        );
                        if !self.editor.place && click.is_some_and(|v| v.distance(p) < 7.) {
                            self.editor.bone = i;
                        }
                    }
                }
            }
            if let Some(p) = project(0)
                && rect.contains(p)
            {
                if !self.editor.place && click.is_some_and(|v| v.distance(p) < 12.) {
                    self.editor.select(item.id);
                }
                if selected {
                    painter.circle_stroke(p, 7., egui::Stroke::new(1.8, WARN));
                    if prefs.details && item.actor() {
                        let key = item.sample(t);
                        let next = item.sample(t.saturating_add(1));
                        let motion: [f64; 3] = std::array::from_fn(|i| next.pos[i] - key.pos[i]);
                        let speed = motion.iter().map(|d| d * d).sum::<f64>().sqrt();
                        let yaw = f64::from(key.yaw).to_radians();
                        let arrow = |v: [f64; 3], color| {
                            if let Some(end) = motion::project(
                                view,
                                std::array::from_fn(|i| j[0].p[i] + v[i] * 1.6),
                                rect,
                            ) {
                                painter.arrow(p, end - p, egui::Stroke::new(2., color));
                            }
                        };
                        if prefs.facing {
                            arrow([-yaw.sin(), 0., -yaw.cos()], theme::accent_over_image(ui));
                        }
                        if prefs.travel && speed > 1e-6 {
                            arrow(motion.map(|v| v / speed), WARN);
                        }
                        painter.text(
                            p + egui::vec2(10., 10.),
                            egui::Align2::LEFT_TOP,
                            format!("{:.0}°   {:.2} blocs/s", key.yaw, speed * 24.),
                            egui::FontId::monospace(13.),
                            egui::Color32::WHITE,
                        );
                    }
                    if item.actor() && prefs.path {
                        for pair in item.keys.windows(2) {
                            if let Some(a) = motion::project(view, pair[0].pos, rect)
                                && let Some(b) = motion::project(view, pair[1].pos, rect)
                            {
                                painter.line_segment([a, b], egui::Stroke::new(1.4, WARN));
                            }
                        }
                    }
                }
            }
        }
    }
}
