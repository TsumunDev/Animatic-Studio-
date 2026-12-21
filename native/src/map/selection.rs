//! Inclusive selection bounds and pointer gestures in chunk or block coordinates.

use super::{Camera, MAX_CHUNK, MIN_CHUNK, normalize};
use eframe::egui::{
    Color32, CursorIcon, Painter, PointerButton, Pos2, Rect, Response, Stroke, StrokeKind, pos2,
    vec2,
};

const CHUNK_SIDE: i32 = 16;

#[derive(Clone, Copy, Default)]
pub(super) enum Unit {
    #[default]
    Chunk,
    Block,
}

impl Unit {
    fn cells_per_chunk(self) -> i32 {
        match self {
            Self::Chunk => 1,
            Self::Block => CHUNK_SIDE,
        }
    }

    fn limits(self) -> (i32, i32) {
        let n = self.cells_per_chunk();
        (MIN_CHUNK * n, (MAX_CHUNK + 1) * n - 1)
    }

    fn cell_at(self, world: [f64; 2]) -> [i32; 2] {
        let (min, max) = self.limits();
        world.map(|p| ((p * f64::from(self.cells_per_chunk())).floor() as i32).clamp(min, max))
    }

    pub(super) fn screen_rect(
        self,
        camera: Camera,
        canvas: Rect,
        [x, z, ex, ez]: [i32; 4],
    ) -> Rect {
        let n = f64::from(self.cells_per_chunk());
        Rect::from_two_pos(
            camera.world_to_screen(canvas, [f64::from(x) / n, f64::from(z) / n]),
            camera.world_to_screen(
                canvas,
                [(f64::from(ex) + 1.0) / n, (f64::from(ez) + 1.0) / n],
            ),
        )
    }
}

fn chunk_envelope(blocks: [i32; 4]) -> [i32; 4] {
    blocks.map(|v| v.div_euclid(CHUNK_SIDE))
}

fn chunk_aligned(blocks: [i32; 4]) -> [i32; 4] {
    let [x, z, ex, ez] = chunk_envelope(blocks);
    [
        x * CHUNK_SIDE,
        z * CHUNK_SIDE,
        (ex + 1) * CHUNK_SIDE - 1,
        (ez + 1) * CHUNK_SIDE - 1,
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditMode {
    Create,
    Move,
    Resize([i8; 2]),
}

impl EditMode {
    fn hit(area: Option<Rect>, pos: Pos2, force_new: bool) -> Self {
        let Some(area) = area.filter(|_| !force_new && pos.is_finite()) else {
            return Self::Create;
        };
        if !area.expand(6.0).contains(pos) {
            return Self::Create;
        }
        fn side(point: f32, min: f32, max: f32) -> i8 {
            let slop = ((max - min) * 0.25).clamp(0.35, 6.0);
            let d0 = (point - min).abs();
            let d1 = (point - max).abs();
            if d0 <= slop && d0 <= d1 {
                -1
            } else if d1 <= slop {
                1
            } else {
                0
            }
        }
        let edges = [
            side(pos.x, area.left(), area.right()),
            side(pos.y, area.top(), area.bottom()),
        ];
        if edges != [0, 0] {
            Self::Resize(edges)
        } else if area.contains(pos) {
            Self::Move
        } else {
            Self::Create
        }
    }

    fn cursor(self) -> CursorIcon {
        match self {
            Self::Create => CursorIcon::Crosshair,
            Self::Move => CursorIcon::Move,
            Self::Resize([0, _]) => CursorIcon::ResizeVertical,
            Self::Resize([_, 0]) => CursorIcon::ResizeHorizontal,
            Self::Resize([x, z]) if x == z => CursorIcon::ResizeNwSe,
            Self::Resize(_) => CursorIcon::ResizeNeSw,
        }
    }
}

#[derive(Clone, Copy)]
struct EditDrag {
    mode: EditMode,
    origin: [f64; 2],
    initial: [i32; 4],
}

impl EditDrag {
    fn update(self, unit: Unit, world: [f64; 2]) -> [i32; 4] {
        if self.mode == EditMode::Create {
            return normalize(unit.cell_at(self.origin), unit.cell_at(world));
        }
        let (min, max) = unit.limits();
        let mut b = self.initial;
        for axis in 0..2 {
            let d = ((world[axis] - self.origin[axis]) * f64::from(unit.cells_per_chunk())).round()
                as i32;
            match self.mode {
                EditMode::Move => {
                    let delta = d.clamp(min - b[axis], max - b[axis + 2]);
                    b[axis] += delta;
                    b[axis + 2] += delta;
                }
                EditMode::Resize(edges) if edges[axis] < 0 => {
                    b[axis] = b[axis].saturating_add(d).clamp(min, b[axis + 2]);
                }
                EditMode::Resize(edges) if edges[axis] > 0 => {
                    b[axis + 2] = b[axis + 2].saturating_add(d).clamp(b[axis], max);
                }
                _ => {}
            }
        }
        b
    }
}

#[derive(Clone, Copy)]
struct Press {
    edit: EditDrag,
    dragging: bool,
    snap: bool,
    foreground: bool,
}

#[derive(Default)]
pub(super) struct SelectionEditor {
    unit: Unit,
    blocks: Option<[i32; 4]>,
    press: Option<Press>,
}

impl SelectionEditor {
    pub(super) fn set_blocks(&mut self, enabled: bool, bounds: Option<[i32; 4]>) {
        self.cancel();
        self.unit = if enabled { Unit::Block } else { Unit::Chunk };
        self.blocks = bounds.filter(|_| enabled).map(|[x, z, ex, ez]| {
            let (min, max) = self.unit.limits();
            normalize([x, z], [ex, ez]).map(|v| v.clamp(min, max))
        });
    }

    pub(super) fn block_bounds(&self) -> Option<[i32; 4]> {
        self.blocks
    }

    pub(super) fn cancel(&mut self) {
        self.press = None;
    }

    pub(super) fn dragging(&self) -> bool {
        self.press.is_some_and(|press| press.dragging)
    }

    fn bounds(&self, chunks: Option<[i32; 4]>) -> Option<[i32; 4]> {
        match self.unit {
            Unit::Chunk => chunks,
            Unit::Block => self.blocks,
        }
    }

    pub(super) fn screen_rect(
        &self,
        camera: Camera,
        rect: Rect,
        chunks: Option<[i32; 4]>,
    ) -> Option<Rect> {
        self.bounds(chunks)
            .map(|bounds| self.unit.screen_rect(camera, rect, bounds))
    }

    fn apply(&mut self, chunks: &mut Option<[i32; 4]>, bounds: [i32; 4], snap: bool) {
        *chunks = Some(match self.unit {
            Unit::Chunk => bounds,
            Unit::Block => {
                let blocks = if snap { chunk_aligned(bounds) } else { bounds };
                self.blocks = Some(blocks);
                chunk_envelope(blocks)
            }
        });
    }

    pub(super) fn interact(
        &mut self,
        camera: Camera,
        rect: Rect,
        response: &Response,
        chunks: &mut Option<[i32; 4]>,
        foreground: bool,
    ) -> Option<[f64; 2]> {
        let primary = PointerButton::Primary;
        let (pos, origin, pressed, down, modifiers) = response.ctx.input(|input| {
            let pointer = &input.pointer;
            (
                pointer.interact_pos(),
                pointer.press_origin(),
                pointer.button_pressed(primary),
                pointer.button_down(primary),
                input.modifiers,
            )
        });
        let clicked = response.clicked_by(primary);
        // A gesture belongs to the view and mode that saw its original press.
        // Clearing the press also invalidates a later drag-start or click.
        if pressed
            && (response.is_pointer_button_down_on() || clicked)
            && let Some(origin) = origin.or(pos)
        {
            let world = camera.screen_to_world(rect, origin);
            let [x, z] = self.unit.cell_at(world);
            self.press = Some(Press {
                edit: EditDrag {
                    mode: EditMode::hit(
                        self.screen_rect(camera, rect, *chunks),
                        origin,
                        modifiers.shift,
                    ),
                    origin: world,
                    initial: self.bounds(*chunks).unwrap_or([x, z, x, z]),
                },
                dragging: false,
                snap: modifiers.alt,
                foreground,
            });
        }
        let mut press = self.press?;
        if foreground != press.foreground {
            self.cancel();
            return None;
        }
        press.dragging |= response.drag_started_by(primary);
        self.press = down.then_some(press);
        if foreground {
            if clicked
                && !press.dragging
                && let Some(pos) = pos
            {
                response.request_focus();
                return Some(camera.screen_to_world(rect, pos));
            }
            return None;
        }
        if press.dragging {
            if let Some(pos) = pos {
                let pos = pos2(
                    pos.x
                        .clamp(rect.left(), (rect.right() - 0.001).max(rect.left())),
                    pos.y
                        .clamp(rect.top(), (rect.bottom() - 0.001).max(rect.top())),
                );
                let bounds = press
                    .edit
                    .update(self.unit, camera.screen_to_world(rect, pos));
                self.apply(chunks, bounds, press.snap);
            }
            response.request_focus();
        } else if clicked && let Some(pos) = pos {
            if press.edit.mode == EditMode::Create {
                let [x, z] = self.unit.cell_at(camera.screen_to_world(rect, pos));
                self.apply(chunks, [x, z, x, z], press.snap);
            }
            response.request_focus();
        }
        None
    }

    pub(super) fn cursor(
        &self,
        camera: Camera,
        rect: Rect,
        response: &Response,
        chunks: Option<[i32; 4]>,
    ) {
        if let Some(press) = self.press.filter(|press| press.dragging) {
            response.ctx.set_cursor_icon(press.edit.mode.cursor());
        } else if let Some(pos) = response.hover_pos() {
            let mode = EditMode::hit(
                self.screen_rect(camera, rect, chunks),
                pos,
                response.ctx.input(|i| i.modifiers.shift),
            );
            response.clone().on_hover_cursor(mode.cursor());
        }
    }
}

pub(super) fn paint_handles(draw: &Painter, area: Rect) {
    if area.width() < 16.0 || area.height() < 16.0 {
        return;
    }
    for pos in [
        area.left_top(),
        area.right_top(),
        area.left_bottom(),
        area.right_bottom(),
        area.center_top(),
        area.center_bottom(),
        area.left_center(),
        area.right_center(),
    ] {
        let handle = Rect::from_center_size(pos, vec2(5., 5.));
        draw.rect_filled(handle, 0., Color32::from_rgb(175, 250, 224));
        draw.rect_stroke(
            handle,
            0.,
            Stroke::new(1.0, Color32::from_rgb(35, 85, 72)),
            StrokeKind::Inside,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MapViewport;
    use eframe::egui::{Context, Event, Modifiers, RawInput};

    #[test]
    fn chunk_selection_moves_resizes_corners_and_shift_restarts_at_negative_coordinates() {
        let camera = Camera::default();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(720.0, 400.0));
        let bounds = [-2, -1, 2, 1];
        let area = Unit::Chunk.screen_rect(camera, rect, bounds);
        let hit = |pos, shift| EditMode::hit(Some(area), pos, shift);
        assert_eq!(hit(area.center(), false), EditMode::Move);
        assert_eq!(hit(area.center(), true), EditMode::Create);
        assert_eq!(hit(area.left_center(), false), EditMode::Resize([-1, 0]));
        assert_eq!(hit(area.right_top(), false), EditMode::Resize([1, -1]));
        assert_eq!(
            hit(area.right_bottom() + vec2(16.0, 16.0), false),
            EditMode::Create
        );
        let drag = EditDrag {
            mode: EditMode::Move,
            origin: [-1.0, -1.0],
            initial: bounds,
        };
        assert_eq!(drag.update(Unit::Chunk, [-4.0, -6.0]), [-5, -6, -1, -4]);
        let grip = EditDrag {
            mode: EditMode::Resize([1, -1]),
            ..drag
        };
        assert_eq!(grip.update(Unit::Chunk, [2.0, -3.0]), [-2, -3, 5, 1]);
        assert_eq!(grip.update(Unit::Chunk, [-80.0, 90.0]), [-2, 1, -2, 1]);
        let edge = EditDrag {
            initial: [MIN_CHUNK + 1, -1, MIN_CHUNK + 4, 2],
            ..drag
        };
        assert_eq!(
            edge.update(Unit::Chunk, [-100.0, -1.0]),
            [MIN_CHUNK, -1, MIN_CHUNK + 3, 2]
        );
    }

    struct MapFrames {
        ctx: Context,
        map: MapViewport,
        screen: Rect,
        canvas: Rect,
        chunks: Option<[i32; 4]>,
        modifiers: Modifiers,
    }

    impl MapFrames {
        fn new() -> Self {
            let mut view = Self {
                ctx: Context::default(),
                map: MapViewport::default(),
                screen: Rect::from_min_size(Pos2::ZERO, vec2(720.0, 400.0)),
                canvas: Rect::NOTHING,
                chunks: None,
                modifiers: Modifiers::NONE,
            };
            view.map.set_block_selection(true, None);
            view.frame(Vec::new());
            view
        }

        fn frame(&mut self, events: Vec<Event>) -> Option<[i32; 2]> {
            let mut clicked = None;
            self.ctx
                .run_ui(
                    RawInput {
                        screen_rect: Some(self.screen),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        self.canvas = Rect::from_min_size(ui.cursor().min, ui.available_size());
                        clicked = self.map.show(ui, &mut self.chunks);
                    },
                )
                .drop_without_applying_deltas();
            clicked
        }

        fn block_center(&self, x: i32, z: i32) -> Pos2 {
            self.map
                .camera
                .world_to_screen(self.canvas, [x, z].map(|b| (f64::from(b) + 0.5) / 16.0))
        }

        fn button(&mut self, pos: Pos2, pressed: bool) -> Option<[i32; 2]> {
            self.frame(vec![
                Event::ModifiersChanged(self.modifiers),
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: self.modifiers,
                },
            ])
        }

        fn drag(&mut self, from: Pos2, to: Pos2) {
            self.button(from, true);
            self.frame(vec![Event::PointerMoved(to)]);
            self.button(to, false);
        }
    }

    #[test]
    fn egui_block_selection_draws_resizes_moves_and_snaps_across_zero() {
        let mut frames = MapFrames::new();
        frames.drag(frames.block_center(-18, -3), frames.block_center(-5, 9));
        assert_eq!(frames.map.block_bounds(), Some([-18, -3, -5, 9]));
        assert_eq!(frames.chunks, Some([-2, -1, -1, 0]));

        let area = Unit::Block.screen_rect(frames.map.camera, frames.canvas, [-18, -3, -5, 9]);
        let six_blocks = (frames.map.camera.scale(frames.canvas) / 16.0 * 6.0) as f32;
        frames.drag(
            area.right_bottom(),
            area.right_bottom() + vec2(six_blocks, -six_blocks),
        );
        assert_eq!(frames.map.block_bounds(), Some([-18, -3, 1, 3]));
        assert_eq!(frames.chunks, Some([-2, -1, 0, 0]));

        frames.drag(frames.block_center(-8, 0), frames.block_center(-4, 4));
        assert_eq!(frames.map.block_bounds(), Some([-14, 1, 5, 7]));
        assert_eq!(frames.chunks, Some([-1, 0, 0, 0]));

        frames.modifiers.shift = true;
        frames.modifiers.alt = true;
        frames.drag(frames.block_center(3, 4), frames.block_center(-18, -3));
        assert_eq!(frames.map.block_bounds(), Some([-32, -16, 15, 15]));
        assert_eq!(frames.chunks, Some([-2, -1, 0, 0]));
    }

    #[test]
    fn egui_block_selection_reset_invalidates_pending_press_and_active_drag() {
        for start_drag in [false, true] {
            let mut frames = MapFrames::new();
            let from = frames.block_center(-11, -9);
            let to = frames.block_center(-5, 6);
            frames.button(from, true);
            if start_drag {
                frames.frame(vec![Event::PointerMoved(to)]);
                assert!(frames.map.block_bounds().is_some());
            }
            frames.map.clear_preview();
            frames.map.set_block_selection(true, None);
            frames.chunks = None;
            let end = frames.block_center(11, 12);
            frames.frame(vec![Event::PointerMoved(end)]);
            frames.button(end, false);
            assert_eq!(frames.map.block_bounds(), None);
            assert_eq!(frames.chunks, None);

            frames.button(from, true);
            frames.button(from, false);
            assert_eq!(frames.map.block_bounds(), Some([-11, -9, -11, -9]));
            assert_eq!(frames.chunks, Some([-1, -1, -1, -1]));
        }
    }

    #[test]
    fn egui_foreground_click_keeps_exact_bounds_and_returns_chunk() {
        let mut frames = MapFrames::new();
        frames
            .map
            .set_block_selection(true, Some([-21, 2, -11, 14]));
        frames.chunks = Some([-2, 0, -1, 0]);
        frames
            .map
            .set_foreground_overlay(2, true, &Default::default());
        let pos = frames.block_center(-17, 7);
        frames.button(pos, true);
        assert_eq!(frames.button(pos, false), Some([-2, 0]));
        assert_eq!(frames.map.block_bounds(), Some([-21, 2, -11, 14]));
        assert_eq!(frames.chunks, Some([-2, 0, -1, 0]));
    }
}
