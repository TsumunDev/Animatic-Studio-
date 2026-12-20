//! One edit and playhead for scouting, the storyboard and the animatic.
use super::*;
use crate::{WARN, studio::theme};
use egui::{Align2, Button, Color32 as C, FontId, Key, Rect, RichText, Stroke, Ui, pos2, vec2};
mod audio;
mod model;
mod panels;
mod renders;
mod review;
mod storage;
#[cfg(test)]
mod tests;
mod timeline;
mod transport;
pub(crate) use model::Mode;
pub(super) use model::tc;
use model::{Cue, Cut, FPS, MAX_LEN, MAX_SHOTS, Mark, Position, Shot};
use storage::Document;
const TRACKS: [&str; 3] = ["Voix", "Effets", "Ambiance"];
const GOLD: C = C::from_rgb(255, 190, 85);
const PALETTE: [C; 5] = [
    C::from_rgb(40, 90, 142),
    C::from_rgb(35, 110, 110),
    C::from_rgb(98, 72, 145),
    C::from_rgb(124, 76, 61),
    C::from_rgb(47, 97, 128),
];
#[derive(Default)]
pub(super) struct Board {
    pub(super) doc: Document,
    undo: Vec<(Cut, Position)>,
    redo: Vec<(Cut, Position)>,
    pub(super) pending: bool,
    review: Option<PathBuf>,
    changed: Option<Instant>,
    group: Option<Instant>,
    conflict: bool,
    notice: String,
    pub(super) playing: Option<(Instant, u32)>,
    cut: Option<usize>,
    confirm: Option<u64>,
    tracks: bool,
    muted: [bool; 3],
    audio: audio::Audio,
    renders: renders::Renders,
    audio_error: String,
    zoom: u32,
    pub(super) lane: usize,
    pub(super) pick_actor: Option<u64>,
}
impl Board {
    pub(super) fn detach(&mut self) {
        if self.doc.pos.follow {
            self.pause();
            self.doc.pos.follow = false;
            self.touch()
        }
    }
    pub(super) fn mode(&self) -> Mode {
        self.doc.pos.mode
    }
    pub(super) fn follows(&self) -> bool {
        self.doc.pos.follow && !self.doc.cut.shots.is_empty()
    }
    pub(super) fn monitor(&self) -> Option<Camera> {
        if !self.follows() {
            return None;
        }
        let (i, t) = self.current()?;
        let shot = &self.doc.cut.shots[i];
        let mut c = shot.camera.clone();
        c.view = shot.view(t);
        c.name = format!("P{:02}   {}", shot.id, c.name);
        Some(c)
    }
    fn current(&self) -> Option<(usize, u32)> {
        self.doc.cut.locate(self.doc.pos.head)
    }
    fn touch(&mut self) {
        self.pending = true;
        self.changed = Some(Instant::now())
    }
    pub(super) fn error(&mut self, e: String) {
        self.notice = e;
    }
    pub(super) fn edit(&mut self, group: bool, f: impl FnOnce(&mut Cut, &mut Position) -> R<()>) {
        match self.prepare_edit(f) {
            Ok(Some((next, pos))) => {
                self.accept_edit(group, next, pos);
                self.touch();
            }
            Ok(None) => {}
            Err(error) => self.error(error),
        }
    }
    fn prepare_edit(
        &self,
        f: impl FnOnce(&mut Cut, &mut Position) -> R<()>,
    ) -> R<Option<(Cut, Position)>> {
        let mut next = self.doc.cut.clone();
        let mut pos = self.doc.pos.clone();
        f(&mut next, &mut pos)?;
        next.validate()?;
        pos.clamp(next.duration());
        if next == self.doc.cut {
            return Ok(None);
        }
        if next.cast.items.iter().any(|i| i.imported())
            && serde_json::to_vec(&next).map_or(true, |v| v.len() > 4 * 1024 * 1024 - 1024)
        {
            return Err("Scène trop lourde pour le registre de 4 Mio. Réduis le nombre ou la taille des textures.".into());
        }
        Ok(Some((next, pos)))
    }
    fn accept_edit(&mut self, group: bool, next: Cut, pos: Position) {
        self.pause();
        if !group
            || self
                .group
                .is_none_or(|t| t.elapsed() > Duration::from_millis(650))
        {
            if self.undo.len() >= 24 {
                self.undo.remove(0);
            }
            self.undo.push((self.doc.cut.clone(), self.doc.pos.clone()));
        }
        self.group = group.then(Instant::now);
        self.redo.clear();
        self.confirm = None;
        self.doc.cut = next;
        self.doc.pos = pos;
        self.cut = self.cut.filter(|&i| i > 0 && i < self.doc.cut.shots.len());
        if !self.conflict {
            self.notice.clear();
        }
    }
    pub(super) fn undo(&mut self, redo: bool) {
        let action = if redo {
            self.redo.pop()
        } else {
            self.undo.pop()
        };
        if let Some((mut c, mut p)) = action {
            self.pause();
            self.group = None;
            self.confirm = None;
            self.cut = None;
            c.cast.next = c.cast.next.max(self.doc.cut.cast.next);
            c.next = c.next.max(self.doc.cut.next);
            p.mode = self.mode();
            let old = (
                std::mem::replace(&mut self.doc.cut, c),
                std::mem::replace(&mut self.doc.pos, p),
            );
            if redo {
                self.undo.push(old)
            } else {
                self.redo.push(old)
            }
            self.touch()
        }
    }
    fn append(&mut self, c: Camera) {
        self.cut = None;
        self.edit(false, |cut, pos| {
            pos.head = cut.total();
            cut.push(c);
            Ok(())
        })
    }
    fn reorder(&mut self, i: usize, j: usize) {
        self.cut = None;
        self.edit(false, |cut, pos| {
            if i >= cut.shots.len() || j >= cut.shots.len() {
                return Err("Plan introuvable.".into());
            }
            let local = pos
                .head
                .saturating_sub(cut.start(i))
                .min(cut.shots[i].frames - 1);
            let s = cut.shots.remove(i);
            cut.shots.insert(j, s);
            pos.head = cut.start(j) + local;
            Ok(())
        })
    }
    fn roll(&mut self, i: usize, step: i32) {
        self.edit(false, |cut, pos| {
            let old = cut.start(i);
            cut.roll(i, step)?;
            let new = cut.start(i);
            if let Some([a, b]) = pos.range
                && a < old
                && old < b
            {
                pos.range = Some([
                    new.saturating_sub(old - a),
                    (new + b - old).min(cut.total()),
                ]);
            }
            pos.head = new;
            Ok(())
        })
    }
    fn switch(&mut self, mode: Mode) {
        if mode == self.mode() {
            return;
        }
        self.confirm = None;
        self.doc.pos.mode = mode;
        if mode == Mode::Board {
            self.pause()
        }
        if mode == Mode::Stage {
            self.doc.pos.follow = !self.doc.cut.shots.is_empty();
        }
        self.touch();
    }
    pub(super) fn flush(&mut self, p: &Project) -> bool {
        if let Err(e) = self.save(p) {
            self.conflict = true;
            self.notice = e;
            return false;
        }
        true
    }
    pub(super) fn finish_frame(&mut self, ctx: &egui::Context, p: &Project) {
        if self.pending && !self.conflict && self.playing.is_none() {
            if self
                .changed
                .is_none_or(|t| t.elapsed() > Duration::from_millis(420))
            {
                self.flush(p);
            } else {
                ctx.request_repaint_after(Duration::from_millis(110));
            }
        }
    }
}
