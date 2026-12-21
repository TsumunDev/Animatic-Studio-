//! Interactive terrain preview. The map owns the crop and a scene owns its camera rig.
mod at_shot;
mod background;
pub(crate) use background::{Checkpoint, checkpoint};
mod brush;
mod camera_keys;
mod cameras;
pub(crate) mod context;
mod controls;
mod gpu;
mod layout;
mod motion;
mod performance;
pub(crate) mod projection;
mod recovery;
pub(crate) use recovery::checked_take;
#[cfg(test)]
mod rehearsal;
#[cfg(test)]
pub(crate) fn test_stage() -> Stage {
    Stage::new(Some(gpu::test_support::renderer()), None)
}
mod situation;
pub(crate) mod smoke;
mod story;
mod terrain;
mod textures;
pub(crate) use performance::{ResourceModel, drag_media, local_resource_path, reveal_resource};
pub(crate) use story::{Mode, ResourceAudio, episode_source, rescue, resource_png, resource_wave};
mod transfer;
use crate::{
    map::MaterialColors,
    project::{Frame, Project, R},
    studio::home,
};
use cameras::{Camera, Rig, View};
use eframe::{egui, egui_wgpu::RenderState};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

fn marker(path: &Path) -> Option<PathBuf> {
    let root = home::profile()?;
    let id = Sha256::digest(path.as_os_str().as_encoded_bytes());
    Some(root.join(format!("stage-{id:x}.active")))
}
pub(crate) fn resume(path: &Path) -> bool {
    marker(path).is_some_and(|p| {
        p.symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() == 0)
    })
}
pub(crate) fn remember(path: &Path, stage: bool) {
    if let Some(file) = marker(path) {
        if stage {
            if let Some(parent) = file.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::File::create_new(file);
        } else if resume(path) {
            let _ = std::fs::remove_file(file);
        }
    }
}

type Loaded = (terrain::Source, terrain::Mesh, story::Board, Rig, View, f32);
struct Pending {
    colors: MaterialColors,
    project: Project,
    frame: Frame,
    origin: [i32; 3],
    cancel: Arc<AtomicBool>,
    work: Option<JoinHandle<R<Loaded>>>,
}
impl Drop for Pending {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
pub(crate) struct Stage {
    start_mode: Option<Mode>,
    state: Option<RenderState>,
    pending: Option<Pending>,
    live: Option<Live>,
    error: Option<String>,
}
enum Destination {
    Map,
    Projects,
}
struct Live {
    light: gpu::Light,
    cast_shadow: u8,
    layout: layout::Layout,
    layout_note: String,
    review: context::proposals::Review,
    stream: Option<context::Stream>,
    recovery: recovery::Recovery,
    brush: brush::Brush,
    floor: performance::Floor,
    editor: performance::Editor,
    board: story::Board,
    scene: gpu::Scene,
    rig: Rig,
    project: Project,
    frame: Frame,
    home: View,
    distance: f32,
    home_distance: f32,
    speed: f32,
    quads: usize,
    missing: usize,
    focus: bool,
    monitor: bool,
    detached: bool,
    solo: bool,
    eye_subject: Option<u64>,
    camera_keys: camera_keys::CameraKeys,
    situation: Option<situation::Review>,
    safe: bool,
    guides: bool,
    markers: bool,
    edit: Option<Camera>,
    delete: bool,
    notice: String,
    last_copy: Option<PathBuf>,
    failed: bool,
    last_input: Option<Instant>,
    smoke: smoke::Capture,
    transfer: Option<JoinHandle<R<at_shot::Done>>>,
    receipt: Option<at_shot::Receipt>,
    background: background::Panel,
}
impl Stage {
    pub(crate) fn new(state: Option<RenderState>, start_mode: Option<Mode>) -> Self {
        Self {
            start_mode,
            state,
            pending: None,
            live: None,
            error: None,
        }
    }
    pub(crate) fn render_state(&self) -> Option<RenderState> {
        self.state.clone()
    }

    pub(crate) fn active(&self) -> bool {
        self.live.is_some() || self.pending.is_some() || self.error.is_some()
    }
    pub(crate) fn pause_for_file(&mut self) {
        if let Some(scene) = &mut self.live {
            scene.board.pause();
        }
    }
    pub(crate) fn tab_mode(&self) -> Option<Mode> {
        self.live.as_ref().map(|s| s.board.mode())
    }
    pub(crate) fn shot_caption(&self) -> Option<String> {
        let s = self.live.as_ref()?;
        let doc = &s.board.doc;
        let shot = doc.cut.locate(doc.pos.head).map_or_else(
            || s.frame.slate.shot.clone(),
            |(i, _)| format!("P{:02}", i + 1),
        );
        Some(format!(
            "{} / {shot} · image {}",
            s.frame.slate.scene, doc.pos.head
        ))
    }
    #[cfg(test)]
    pub(crate) fn failed_for_test(&self) -> bool {
        self.error.is_some()
    }
    pub(crate) fn can_navigate(&self) -> bool {
        self.pending.is_none()
            && self.error.is_none()
            && self.live.as_ref().is_none_or(|s| {
                !s.dirty()
                    && !s.brush.busy()
                    && !s.gizmo_active()
                    && s.transfer.is_none()
                    && !s.exchange_busy()
                    && !s.board.saving_media()
                    && !s.shot_compare_open()
                    && !s.board.shot_dialog_open()
                    && s.situation.is_none()
            })
    }
    pub(crate) fn navigate(&mut self, mode: Option<Mode>) -> bool {
        if !self.can_navigate() {
            return false;
        }
        if let Some(scene) = &mut self.live {
            if let Some(mode) = mode {
                scene.board.switch(mode);
                scene.solo = false;
                scene.eye_subject = None;
                scene.monitor = true;
                return true;
            }
            scene.board.pause();
            if !scene.board.flush(&scene.project) {
                return false;
            }
            if scene.last_input.is_some() && scene.rig.save().is_err() {
                return false;
            }
            scene.last_input = None;
        }
        self.live = None;
        self.start_mode = mode;
        true
    }
    pub(crate) fn enter(
        &mut self,
        project: &Project,
        frame: &Frame,
        colors: MaterialColors,
    ) -> R<()> {
        if self.active() {
            return Err("Un plateau est déjà ouvert.".into());
        }
        let path = project.region(&frame.dimension)?.to_path_buf();
        let b = frame.bounds();
        let block = frame.preset.block_bounds;
        let y = frame
            .preset
            .y_bounds
            .filter(|_| frame.preset.crop_y == Some(true));
        let origin = frame
            .preset
            .filters
            .as_ref()
            .and_then(|f| f.origin)
            .ok_or("Origine absente.")?;
        let cancel = Arc::new(AtomicBool::new(false));
        let token = cancel.clone();
        let p = project.clone();
        let f = frame.clone();
        let start = self.start_mode.take();
        let palette = colors.clone();
        let work = thread::spawn(move || {
            let mut source = terrain::read(&path, b, block, y, origin, &colors, &token)?;
            source.load(&p);
            let relief = crate::project::relief::Terrain::read(&p, &f.dimension)?;
            source.apply_relief(&relief.accepted)?;
            let mut mesh = source.mesh(&[], &token)?;
            let (home, distance) = motion::overview(&mesh, origin);
            let rig = Rig::open(&p, &f, home)?;
            let mut board = story::Board::open(&p, &rig, start)?;
            if !board.doc.cut.cast.changes.is_empty() {
                match source.mesh(&board.doc.cut.cast.changes, &token) {
                    Ok(edited) => mesh = edited,
                    Err(message) if !token.load(Ordering::Relaxed) => board.error(format!(
                        "Terrain original affiché. {message} Restaure les retouches dans Terrain."
                    )),
                    Err(e) => return Err(e),
                }
            }
            Ok((source, mesh, board, rig, home, distance))
        });
        self.pending = Some(Pending {
            colors: palette,
            project: project.clone(),
            frame: frame.clone(),
            origin,
            cancel,
            work: Some(work),
        });
        Ok(())
    }
    fn finish(&mut self, mut pending: Pending) -> R<()> {
        let (source, mesh, board, rig, home, distance) = pending
            .work
            .take()
            .unwrap()
            .join()
            .map_err(|_| "Lecture du terrain interrompue.")??;
        let state = self.state.clone().ok_or("Rendu GPU indisponible.")?;
        let scene = gpu::Scene::upload(state, &mesh, pending.origin)?;
        let layout = layout::Layout::load().unwrap_or_default();
        let mut live = Live {
            layout,
            light: smoke::preview_light(),
            cast_shadow: gpu::DEFAULT_CAST_SHADOW,
            layout_note: String::new(),
            review: Default::default(),
            stream: context::Stream::start(&pending.project),
            recovery: recovery::Recovery::new(&pending.frame, pending.colors.clone()),
            brush: brush::Brush::new(source, board.doc.cut.cast.changes.clone()),
            floor: performance::Floor::new(&mesh, pending.origin),
            editor: {
                let mut editor = performance::Editor::open(&board.doc.cut.cast);
                if let Some(id) = board
                    .doc
                    .pos
                    .focus
                    .filter(|id| board.doc.cut.cast.items.iter().any(|a| a.id == *id))
                {
                    editor.select(id);
                }
                editor.last_selection = editor.selected;
                editor
            },
            board,
            scene,
            camera_keys: camera_keys::CameraKeys::load(&rig),
            situation: None,
            rig,
            project: pending.project.clone(),
            frame: pending.frame.clone(),
            home,
            distance,
            home_distance: distance,
            speed: 14.,
            quads: mesh.indices.len() / 6,
            missing: mesh.missing,
            focus: false,
            monitor: layout.show,
            detached: false,
            solo: false,
            eye_subject: None,
            safe: false,
            guides: layout.guides,
            markers: layout.markers,
            edit: None,
            delete: false,
            notice: String::new(),
            last_copy: None,
            failed: false,
            last_input: None,
            smoke: Default::default(),
            transfer: None,
            receipt: None,
            background: Default::default(),
        };
        live.sync();
        remember(&live.project.root, true);
        self.live = Some(live);
        Ok(())
    }
    pub(crate) fn show(&mut self, ui: &mut egui::Ui) -> bool {
        if self
            .pending
            .as_ref()
            .is_some_and(|p| p.work.as_ref().is_some_and(|w| w.is_finished()))
        {
            let pending = self.pending.take().unwrap();
            if let Err(e) = self.finish(pending) {
                self.error = Some(e)
            }
        }
        if let Some(scene) = &mut self.live {
            scene.refresh_ground(ui, self.state.as_ref());
            scene.poll_recovery(ui, self.state.as_ref());
            scene.publish_context(ui.ctx());
            if let Some(destination) = scene.ui(ui) {
                let projects = matches!(destination, Destination::Projects);
                remember(&scene.project.root, projects);
                self.live = None;
                ui.ctx().request_repaint();
                return projects;
            }
            return false;
        }
        ui.ctx().request_repaint_after(Duration::from_millis(80));
        egui::CentralPanel::default().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.38);
                ui.label(
                    egui::RichText::new("Animatic Studio   /   PLATEAU 3D")
                        .monospace()
                        .size(19.)
                        .color(crate::studio::theme::accent(ui)),
                );
                if let Some(e) = &self.error {
                    ui.label("Projet enregistré · le plateau n’a pas pu être chargé.");
                    ui.label("Reviens à la carte pour vérifier la sélection et réessayer avec ce projet.");
                    ui.colored_label(crate::WARN, e);
                    smoke::fail(ui.ctx(), e);
                } else {
                    ui.spinner();
                    ui.label("Construction du décor à partir des blocs Java…");
                }
                if ui.button("Retour à la carte").clicked() {
                    self.error = None;
                    self.pending = None;
                    ui.ctx().request_repaint();
                }
            });
        });
        false
    }
}
impl Live {
    fn sync(&mut self) {
        self.end_audition();
        self.edit = self
            .rig
            .cameras
            .iter()
            .find(|c| Some(c.id) == self.rig.selected)
            .cloned();
        self.delete = false;
        if self.edit.is_none() {
            self.solo = false;
        }
    }
    fn message(&mut self, result: R<()>) {
        self.last_copy = None;
        self.receipt = None;
        self.failed = result.is_err();
        self.notice = result.err().unwrap_or_default();
    }
    fn change(&mut self, edit: impl FnOnce(&mut Rig) -> R<()>) -> bool {
        let mut next = self.rig.clone();
        if let Err(e) = edit(&mut next).and_then(|_| next.save()) {
            self.message(Err(e));
            return false;
        }
        self.rig = next;
        self.sync();
        self.last_input = None;
        self.message(Ok(()));
        true
    }
    fn add(&mut self) {
        self.board.detach();
        if self.change(|r| r.add(r.free).map(drop)) {
            self.monitor = true;
        }
    }
    fn flush(&mut self) {
        self.last_input = None;
        if let Err(e) = self.rig.save() {
            self.message(Err(e))
        }
    }
}
impl Drop for Live {
    fn drop(&mut self) {
        let _ = self.board.save(&self.project);
        if self.last_input.is_some() {
            self.flush()
        }
    }
}

#[cfg(test)]
impl Stage {
    pub(crate) fn relief_test_at(&self, position: [i32; 3]) -> Option<(u64, u8)> {
        let source = &self.live.as_ref()?.brush.source;
        Some((
            source.relief_revision?,
            crate::project::relief::material(source.original_cell(position)?.1)?,
        ))
    }
}
