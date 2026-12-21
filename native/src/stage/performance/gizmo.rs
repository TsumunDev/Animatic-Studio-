//! A viewport-only preview that commits one board edit on release.
mod drag;
mod paint;
mod projection;
#[cfg(test)]
mod tests;

use super::{Item, Keyframe, Live, Point, ROOT_LIMITS, View};
use crate::stage::{Mode, story::Board};
use drag::Drag;
use eframe::egui::{CursorIcon, Event, Key, PointerButton, Rect, Response};
use projection::{Handle, Handles};

#[derive(Default)]
pub(super) struct Gizmo {
    drag: Option<Drag>,
    swallow_release: bool,
    pub(super) local: bool,
}

impl Live {
    fn gizmo_item(&self) -> Option<&Item> {
        if self.brush.mode != 0 || self.pose_preview().is_some() {
            return None;
        }
        self.editor.movable(&self.board)
    }
    pub(in crate::stage) fn gizmo_active(&self) -> bool {
        self.editor.gizmo.drag.is_some()
    }

    pub(in crate::stage) fn cancel_gizmo(&mut self) {
        self.editor.gizmo.swallow_release |= self.editor.gizmo.drag.take().is_some();
    }

    pub(in crate::stage) fn gizmo_input(&mut self, rect: Rect, response: &Response) -> bool {
        let selected = self.gizmo_item().map(|item| item.id);
        self.editor.gizmo.input(
            &mut self.board,
            selected,
            self.rig.free,
            rect,
            response,
            |x, z| self.floor.ground(x, z),
        )
    }

    pub(in crate::stage) fn stage_gizmo_frame(&mut self) {
        let reviewed = self
            .pose_preview()
            .or_else(|| self.saved_pose_preview())
            .map(|root| (root.id, root.pos, root.yaw, root.rotations.to_vec()));
        let preview = self
            .editor
            .gizmo
            .drag
            .as_ref()
            .map(|drag| super::RootPreview {
                id: drag.id,
                pos: drag.position(),
                yaw: drag.yaw(),
                rotations: &[],
                scale: Some(drag.scale()),
            })
            .or_else(|| {
                reviewed
                    .as_ref()
                    .map(|(id, pos, yaw, rotations)| super::RootPreview {
                        id: *id,
                        pos: *pos,
                        yaw: *yaw,
                        rotations,
                        scale: None,
                    })
            });
        self.board.doc.cut.cast.draw_with_preview(
            &mut self.scene,
            self.floor.origin,
            self.board.doc.pos.head,
            preview,
        );
    }
}

impl super::Editor {
    fn movable<'a>(&self, board: &'a Board) -> Option<&'a Item> {
        if !self.open
            || self.poses.comparing()
            || self.place
            || self.bones
            || board.mode() != Mode::Stage
            || board.playing.is_some()
        {
            return None;
        }
        board
            .doc
            .cut
            .cast
            .items
            .iter()
            .find(|item| Some(item.id) == self.selected && item.can_move_root())
    }
}

impl Gizmo {
    fn input(
        &mut self,
        board: &mut Board,
        selected: Option<u64>,
        view: View,
        rect: Rect,
        response: &Response,
        ground: impl FnOnce(f64, f64) -> Option<f64>,
    ) -> bool {
        let ctx = &response.ctx;
        let (down, primary, pointer, cancelled, snap) = ctx.input(|i| {
            let primary = i.events.iter().rev().find_map(|event| match event {
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    ..
                } => Some((*pos, *pressed)),
                _ => None,
            });
            (
                i.pointer.primary_down(),
                primary,
                i.pointer.interact_pos(),
                !i.focused
                    || i.key_pressed(Key::Escape)
                    || i.pointer.secondary_pressed()
                    || i.viewport().close_requested(),
                i.modifiers.shift,
            )
        });
        if self.swallow_release {
            self.swallow_release = down;
            return true;
        }

        let frame = board.doc.pos.head;
        let item = selected.and_then(|id| board.doc.cut.cast.items.iter().find(|i| i.id == id));
        if let Some(mut drag) = self.drag.take() {
            let release = primary.filter(|(_, pressed)| !pressed).map(|(pos, _)| pos);
            if cancelled {
                board.error("Transformation annulée.".into());
            } else if drag.view != view {
                board.error("Transformation annulée · la caméra libre a changé.".into());
            } else if !item.is_some_and(|item| drag.matches(item, frame)) {
                board.error("Transformation annulée · la sélection ou la pose a changé.".into());
            } else if let Some(pointer) = release.or(pointer) {
                let projected = drag.update(rect, pointer, snap);
                drag.follow_ground(ctx.input(|i| i.modifiers.ctrl), ground);
                if release.is_some() {
                    if projected
                        && rect.contains(pointer)
                        && response.interact_rect.contains(pointer)
                        && ctx.layer_id_at(pointer) == Some(response.layer_id)
                    {
                        drag.commit(board);
                    } else {
                        board.error("Relâche la poignée dans le cadre de la vue libre.".into());
                    }
                } else if down {
                    self.drag = Some(drag);
                    ctx.set_cursor_icon(CursorIcon::Grabbing);
                } else {
                    board.error(
                        "Transformation annulée · bouton relâché hors de la fenêtre.".into(),
                    );
                }
            } else {
                board.error("Transformation annulée · pointeur indisponible.".into());
            }
            self.swallow_release = down && self.drag.is_none();
            ctx.request_repaint();
            return true;
        }

        if !cancelled
            && down
            && response.is_pointer_button_down_on()
            && let Some((press, true)) = primary
            && let Some(item) = item
            && let Some(drag) = Drag::start(item, frame, view, rect, self.local, press)
        {
            self.drag = Some(drag);
            ctx.set_cursor_icon(CursorIcon::Grabbing);
            ctx.request_repaint();
            return true;
        }
        false
    }
}
