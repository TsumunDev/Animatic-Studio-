//! Draw root transform handles in the fitted free view.
use super::{Handle, Handles, Live, drag::Support, projection::RING_RADIUS};
use crate::{WARN, stage::motion};
use eframe::egui::{self, Color32, CursorIcon, Rect, Response, Stroke, Ui};

const AXES: [&str; 3] = ["X", "Y", "Z"];
const COLORS: [Color32; 3] = [
    Color32::from_rgb(255, 114, 110),
    Color32::from_rgb(147, 222, 125),
    Color32::from_rgb(112, 172, 255),
];
const SCALE: Color32 = Color32::from_rgb(180, 218, 243);
const YAW: Color32 = Color32::from_rgb(255, 207, 106);

impl Live {
    pub(in crate::stage) fn gizmo_paint(&self, ui: &Ui, rect: Rect, response: &Response) {
        let Some(item) = self.gizmo_item() else {
            return;
        };
        let gizmo = &self.editor.gizmo;
        let drag = gizmo.drag.as_ref();
        let base = item.sample(self.board.doc.pos.head);
        let root = drag.map_or(base.pos, super::Drag::position);
        let yaw = drag.map_or(base.yaw, super::Drag::yaw);
        let handles = Handles::new(self.rig.free, rect, root, yaw, gizmo.local);
        let hovered = response
            .hover_pos()
            .and_then(|pointer| handles.hit(rect, pointer));
        let active = drag.map(|drag| drag.handle).or(hovered);
        if hovered.is_some() && drag.is_none() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        let painter = ui.painter_at(rect);
        for (axis, guide) in handles.axes.into_iter().enumerate() {
            if let Some(guide) = guide {
                let highlight = matches!(active, Some(Handle::Axis(a, _)) if a == axis);
                let width = if highlight { 3. } else { 2. };
                let stem = guide.tip - guide.center;
                painter.arrow(guide.center, stem, Stroke::new(width + 2.5, Color32::BLACK));
                painter.arrow(guide.center, stem, Stroke::new(width, COLORS[axis]));
                let label = guide.tip + stem.normalized() * 10.;
                painter.text(
                    label,
                    egui::Align2::CENTER_CENTER,
                    AXES[axis],
                    egui::FontId::monospace(13.),
                    COLORS[axis],
                );
            }
        }
        if let Some(ring) = handles.ring {
            let scaling = matches!(active, Some(Handle::Scale));
            let size = if scaling { 15. } else { 12. };
            let square = Rect::from_center_size(ring.center, egui::Vec2::splat(size));
            painter.rect_filled(square.expand(1.5), 2., Color32::BLACK);
            painter.rect_filled(square, 1., SCALE);
            painter.rect_filled(
                square.shrink(2.5),
                0.,
                if scaling {
                    YAW
                } else {
                    Color32::from_rgb(27, 42, 59)
                },
            );
            if scaling && drag.is_none() {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
                response.clone().on_hover_text("Échelle de toute la séquence · glisse vers le haut ou le bas. Maj · pas de 0,1×.");
            }
            let width = if matches!(active, Some(Handle::Yaw(_))) {
                3.
            } else {
                1.5
            };
            painter.circle_stroke(
                ring.center,
                RING_RADIUS,
                Stroke::new(width + 2., Color32::BLACK),
            );
            painter.circle_stroke(ring.center, RING_RADIUS, Stroke::new(width, YAW));
            let label =
                if rect.contains(ring.point(-std::f32::consts::FRAC_PI_2) - egui::vec2(0., 10.)) {
                    ring.point(-std::f32::consts::FRAC_PI_2) - egui::vec2(0., 9.)
                } else {
                    ring.point(std::f32::consts::FRAC_PI_2) + egui::vec2(0., 9.)
                };
            painter.text(
                label,
                egui::Align2::CENTER_CENTER,
                "Lacet",
                egui::FontId::monospace(12.),
                YAW,
            );
        }
        if let Some(drag) = drag {
            let snap = ui.input(|input| input.modifiers.shift);
            let delta = drag.delta();
            let (mut caption, color) = match drag.handle {
                Handle::Axis(axis, guide) => {
                    if let Some(to) = motion::project(self.rig.free, root, rect) {
                        painter.line_segment([guide.center, to], Stroke::new(1.5, COLORS[axis]));
                        painter.circle_stroke(guide.center, 4., Stroke::new(1.5, COLORS[axis]));
                    }
                    let grid = if snap { "   ·   Grille" } else { "" };
                    (
                        format!("{} {delta:+.2} blocs{grid}", AXES[axis]),
                        COLORS[axis],
                    )
                }
                Handle::Scale => (
                    format!("Échelle {:.2}×   ·   Toute la séquence", drag.scale()),
                    SCALE,
                ),
                Handle::Yaw(ring) => {
                    if let Some(angle) = ring.angle(drag.pointer()) {
                        painter.circle_filled(ring.point(angle), 5., YAW);
                    }
                    let step = if snap { "   ·   Pas de 15°" } else { "" };
                    (
                        format!("Lacet {:.1}°   ·   {delta:+.1}°{step}", drag.yaw()),
                        YAW,
                    )
                }
            };
            caption.push_str("   ·   Échap pour annuler");
            let color = match drag.support {
                Support::Missing => {
                    caption.push_str("   ·   Aucun sol, relâcher annule");
                    WARN
                }
                Support::Found(top) => {
                    caption.push_str(&format!("   ·   Sol Y {top:.2}"));
                    color
                }
                Support::Free
                    if matches!(drag.handle, Handle::Axis(_, _))
                        && self.floor.ground(root[0], root[2]).is_none() =>
                {
                    caption.push_str("   ·   Aucun sol dans cette colonne");
                    WARN
                }
                Support::Free => color,
            };
            let galley = painter.layout_no_wrap(caption, egui::FontId::monospace(13.), color);
            let at = rect.center_top() + egui::vec2(-galley.size().x * 0.5, 12.);
            painter.rect_filled(
                Rect::from_min_size(at, galley.size()).expand(4.),
                3.,
                Color32::from_black_alpha(195),
            );
            painter.galley(at, galley, color);
        }
    }
}
