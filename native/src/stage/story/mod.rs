//! One edit and playhead for scouting, the storyboard and the animatic.
use super::*;
use crate::{WARN, studio::theme};
use egui::{Align2, Button, Color32 as C, FontId, Key, Rect, RichText, Stroke, Ui, pos2, vec2};
mod actions;
mod audio;
pub(crate) use audio::{ResourceAudio, resource_wave};
pub(crate) use renders::resource_png;
mod audition;
pub(in crate::stage) use audition::Audition;
mod board_view;
mod cards;
mod directing;
mod episode;
pub(crate) use episode::episode_source;
mod gestures;
mod key_edit;
mod mixdesk;
mod model;
mod panels;
mod profiles;
pub(crate) mod projection;
mod render_prep;
mod renders;
pub(crate) mod rescue;
mod resource_drop;
mod retime;
mod review;
mod shot_edit;
mod storage;
#[cfg(test)]
mod tests;
mod timeline;
mod transport;
#[cfg(test)]
pub(super) use model::Cue as TestCue;
pub(in crate::stage) use model::Cut;
pub(crate) use model::Mode;
pub(super) use model::{CameraKey, Follow, Interpolation, MAX_KEYS, Tracking, tc};
use model::{Cue, MAX_SHOTS, Mark, Position, Shot};
pub(in crate::stage) use model::{FPS, MAX_LEN};
pub(super) use shot_edit::{CameraMove, ShotEdit};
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
    desk: cards::Desk,
    directing: directing::Desk,
    recenter: bool,
    cinema: panels::cinema::Session,
    undo: Vec<(Cut, Position)>,
    redo: Vec<(Cut, Position)>,
    pub(super) pending: bool,
    review: Option<PathBuf>,
    batch: Option<review::Batch>,
    image_board: review::BoardImage,
    delivery_issue: Option<(u32, String)>,
    exchange: review::Exchange,
    changed: Option<Instant>,
    group: Option<Instant>,
    conflict: bool,
    notice: String,
    pub(super) playing: Option<(Instant, u32)>,
    cut: Option<usize>,
    rolling: Option<gestures::Drag>,
    confirm: Option<u64>,
    timeline_target: Option<(u64, u32)>,
    duration_draft: Option<(u64, u32)>,
    retiming: Option<Box<retime::Review>>,
    tracks: bool,
    key_edit: key_edit::Selection,
    mix: mixdesk::Desk,
    muted: [bool; 3],
    audio: audio::Audio,
    renders: renders::Renders,
    blender_return: renders::ReturnDesk,
    audio_error: String,
    zoom: u32,
    pub(super) reveal_lane: Option<usize>,
    pub(super) pick_actor: Option<u64>,
}
impl Board {
    pub(super) fn saving_media(&self) -> bool {
        self.batch.is_some() || self.renders.sequence_busy()
    }
    #[cfg(test)]
    pub(super) fn mute_for_test(&mut self, track: usize) {
        self.muted[track] = true;
    }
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
        c.view = self.doc.cut.shot_view(i, t);
        c.name = format!("P{:02}   {}", shot.id, c.name);
        Some(c)
    }
    fn current(&self) -> Option<(usize, u32)> {
        self.doc.cut.locate(self.doc.pos.head)
    }
    pub(super) fn remember_actor(&mut self, selected: Option<u64>) {
        if let Some(id) = selected
            && self.doc.pos.focus != Some(id)
            && self.doc.cut.cast.items.iter().any(|a| a.id == id)
        {
            self.doc.pos.focus = Some(id);
            self.touch();
        }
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
        if (next.alternate.is_some() || next.cast.items.iter().any(|i| i.imported()))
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
        self.duration_draft = None;
        self.retiming = None;
        self.desk.cast = None;
        self.doc.cut = next;
        self.doc.pos = pos;
        self.cut = self.cut.filter(|&i| i > 0 && i < self.doc.cut.shots.len());
        if !self.conflict {
            self.notice.clear();
        }
    }
    pub(super) fn undo(&mut self, redo: bool) {
        self.desk.cast = None;
        let action = if redo {
            self.redo.pop()
        } else {
            self.undo.pop()
        };
        if let Some((mut c, mut p)) = action {
            self.pause();
            self.group = None;
            self.confirm = None;
            self.duration_draft = None;
            self.retiming = None;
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
        self.move_shot(i, j, false);
    }
    fn move_shot(&mut self, i: usize, j: usize, with_action: bool) {
        if i == j {
            return;
        }
        self.cut = None;
        self.edit(false, |cut, pos| {
            if i >= cut.shots.len() || j >= cut.shots.len() {
                return Err("Plan introuvable.".into());
            }
            let local = pos
                .head
                .saturating_sub(cut.start(i))
                .min(cut.shots[i].frames - 1);
            if with_action {
                let actors = cut
                    .cast
                    .items
                    .iter()
                    .filter(|a| a.actor())
                    .map(|a| a.id)
                    .collect();
                retime::check_links(cut, &actors)?;
                let first = cut.start(i.min(j));
                let split = cut.start(if i < j { i + 1 } else { i });
                let end = cut.start(i.max(j) + 1);
                cut.cast.move_performance(first, split, end, cut.total())?;
            }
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
    pub(super) fn switch(&mut self, mode: Mode) {
        if mode == self.mode() {
            return;
        }
        self.confirm = None;
        self.duration_draft = None;
        self.retiming = None;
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
