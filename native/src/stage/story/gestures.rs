//! Drag previews never edit the document. Release routes through the inspector's roll.
use super::*;

pub(super) struct Drag {
    pub index: usize,
    right: u64,
    old: u32,
    pub target: u32,
    cancelled: bool,
    previous: Option<usize>,
}
impl Board {
    pub(super) fn snap_frame(&self, ui: &Ui, at: u32, exclude: Option<u32>) -> u32 {
        if !theme::workshop(ui.ctx()).snap || ui.input(|k| k.modifiers.alt) {
            return at;
        }
        let cut = &self.doc.cut;
        let mut start = 0;
        let mut closest = at;
        let mut distance = 3;
        let mut consider = |t: u32| {
            if Some(t) != exclude && t.abs_diff(at) < distance {
                closest = t;
                distance = t.abs_diff(at);
            }
        };
        consider(self.doc.pos.head);
        for m in &cut.marks {
            consider(m.at)
        }
        for s in &cut.shots {
            consider(start);
            for c in &s.cues {
                consider(c.absolute(start))
            }
            start += s.frames;
        }
        closest
    }

    pub(super) fn roll_drag(
        &mut self,
        ui: &Ui,
        r: &egui::Response,
        x: &impl Fn(u32) -> f32,
    ) -> bool {
        let rect = r.rect;
        let on_lane =
            |p: egui::Pos2| rect.contains(p) && (22.0..68.0).contains(&(p.y - rect.top()));
        let cut = &self.doc.cut;
        let boundary = |p: egui::Pos2| {
            if !on_lane(p) {
                return None;
            }
            let mut start = 0;
            cut.shots.iter().enumerate().find_map(|(i, s)| {
                let at = start;
                start += s.frames;
                (i > 0 && (p.x - x(at)).abs() <= 6.).then_some((i, s.id, at))
            })
        };
        if r.hover_pos().and_then(boundary).is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if r.drag_started_by(egui::PointerButton::Primary)
            && let Some((index, right, old)) =
                ui.input(|s| s.pointer.press_origin()).and_then(boundary)
        {
            self.pause();
            self.rolling = Some(Drag {
                index,
                right,
                old,
                target: old,
                previous: self.cut,
                cancelled: false,
            });
            self.cut = Some(index);
        }
        let Some(mut drag) = self.rolling.take() else {
            return false;
        };
        let cut = &self.doc.cut;
        drag.cancelled |= ui.input(|k| k.key_pressed(Key::Escape))
            || cut.shots.get(drag.index).is_none_or(|s| s.id != drag.right)
            || cut.start(drag.index) != drag.old;
        if drag.cancelled || (!r.dragged() && !r.drag_stopped()) {
            self.cut = drag.previous;
            if r.dragged() {
                self.rolling = Some(drag)
            }
            return true;
        }
        let pt = r.interact_pointer_pos().unwrap_or(egui::Pos2::ZERO);
        let at = ((pt.x - rect.left()) / rect.width() * cut.total() as f32).round() as u32;
        let target = self.snap_frame(ui, at.min(cut.total()), Some(drag.old));
        let delta = target as i32 - drag.old as i32;
        let trial = if !on_lane(pt) {
            Err("Vise la piste des plans.".to_owned())
        } else if delta == 0 {
            Err("Coupe inchangée".to_owned())
        } else {
            cut.rolled_pair(drag.index, delta)
        };
        let (color, label) = match &trial {
            Ok((a, b)) => {
                drag.target = target;
                let locked = cut.shots.iter().flat_map(|s| &s.cues).find(|c| {
                    c.locked && (drag.old.min(target)..=drag.old.max(target)).contains(&c.at)
                });
                let note = locked.map_or_else(
                    || "Jeu inchangé".into(),
                    |c| format!("{} fixe à i{}", c.label, c.at),
                );
                (
                    GOLD,
                    format!(
                        "P{:02} i{}  →  P{:02} i{target}   ·   {note}",
                        a.id,
                        target - 1,
                        b.id
                    ),
                )
            }
            Err(e) => {
                drag.target = drag.old;
                (WARN, e.clone())
            }
        };
        let p = ui
            .ctx()
            .layer_painter(egui::LayerId::new(egui::Order::Tooltip, r.id.with("roll")));
        p.vline(x(target), rect.y_range(), Stroke::new(2., color));
        let line = p.layout_no_wrap(label, FontId::monospace(13.), color);
        let screen = ui.ctx().content_rect().shrink(6.);
        let left = (x(target) - line.size().x / 2.).clamp(
            screen.left(),
            (screen.right() - line.size().x).max(screen.left()),
        );
        let pos = pos2(left, rect.top() - 24.);
        p.rect_filled(
            Rect::from_min_size(pos, line.size()).expand(4.),
            3.,
            C::from_rgb(18, 23, 31),
        );
        p.galley(pos, line, color);
        if r.drag_stopped() {
            if trial.is_ok() {
                self.roll(drag.index, delta)
            } else {
                self.cut = drag.previous
            }
        } else {
            self.rolling = Some(drag)
        }
        true
    }

    pub(super) fn preview_roll(&self, i: usize) -> Option<Cut> {
        let drag = self
            .rolling
            .as_ref()
            .filter(|d| d.index == i && !d.cancelled && d.old != d.target)?;
        let mut cut = self.doc.cut.clone();
        cut.roll(i, drag.target as i32 - drag.old as i32).ok()?;
        Some(cut)
    }
}
