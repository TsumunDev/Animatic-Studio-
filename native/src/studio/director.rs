//! The desktop and the stdio server share the same versioned project and job services.
mod controls;
mod entry;
mod episode_work;
mod geography;
mod preview;
mod terrain_edit;

mod search;
use crate::{
    Studio, parse_y_bounds, presets,
    project::{Bounds, Frame, Job, Plan, Project, R, Slate, State},
    welt,
};
use eframe::egui;
use preview::{Preview, Rendered};
use std::{
    path::PathBuf,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

enum ResultData {
    Launched,
    Opened(Box<(Project, State, bool)>),
    Preview(Box<Rendered>),
    Saved(Option<Box<Job>>),
    Ranked(Box<search::Ranking>),
}
#[derive(Default)]
pub(crate) struct Desk {
    entry: Option<entry::Creation>,
    pub(super) open: bool,
    pub(super) welt_open: bool,
    pub(super) inspector: bool,
    welt: welt::Panel,
    pub(super) project: Option<Project>,
    state: State,
    revision: u64,
    slate: Slate,
    iso: bool,
    overlap: u32,
    query: search::Query,
    ranking: Option<Box<search::Ranking>>,
    observed: Option<Frame>,
    pending_edit: bool,
    restore: Option<(PathBuf, Option<Bounds>)>,
    worker: Option<JoinHandle<R<ResultData>>>,
    job: Option<Box<Job>>,
    preview: Option<Preview>,
    next_read: Option<Instant>,
    message: String,
    failed: bool,
    capture: Option<PathBuf>,
    capture_at: Option<Instant>,
    geography: geography::Geography,
    pub(in crate::studio) relief: terrain_edit::Panel,
    episode: episode_work::Panel,
}
impl Studio {
    pub(super) fn director(&mut self, ui: &mut egui::Ui) {
        let mut desk = std::mem::take(&mut self.desk);
        let ctx = ui.ctx().clone();
        if let Some(path) = self.args.project.take() {
            desk.open = true;
            desk.inspector = ui.ctx().content_rect().width() >= 920.;
            desk.load(self, path, false);
        }
        if let Err(e) = desk.update(self, &ctx) {
            self.args.stage = false;
            if let Some(entry) = &mut desk.entry {
                entry.error = Some(e.clone());
            }
            desk.error(e)
        }
        desk.creation_dialog(self, &ctx);
        if !self.world_loading
            && let Some((world, root)) = self.create_at.take()
            && self.world.is_some()
            && self.world_root.as_ref() == Some(&world)
            && !desk.busy()
        {
            desk.load(self, root, true);
        }
        if self.args.stage && !self.world_loading && !desk.busy() && desk.restore.is_none() {
            self.args.stage = false;
            if let Err(e) = desk.launch(self) {
                desk.open = true;
                desk.error(e)
            }
        }
        if desk.open
            && (!desk.inspector || ui.ctx().content_rect().width() >= 920.)
            && !self.stage.active()
            && !self.session.explorer.visible()
        {
            egui::Panel::left("director")
                .default_size(286.)
                .min_size(254.)
                .resizable(true)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong("Lieux et prises");
                        if super::theme::panel_close(ui) {
                            desk.open = false;
                        }
                    });
                    egui::ScrollArea::vertical()
                        .id_salt("studio-desk")
                        .show(ui, |ui| desk.controls(self, ui));
                });
        }
        if self.world.is_some()
            && !self.session.explorer.visible()
            && (!desk.open || desk.inspector && ui.ctx().content_rect().width() < 920.)
            && self.map_rail(ui, false)
        {
            desk.open = true;
            if ui.ctx().content_rect().width() < 920. {
                desk.inspector = false;
            }
        }
        let overlay = self
            .dimensions
            .get(self.active_dimension)
            .map(|d| desk.map_overlay(&d.id))
            .unwrap_or_default();
        self.viewport.set_geography(overlay);
        self.desk = desk;
    }

    pub(super) fn map_rail(&self, ui: &mut egui::Ui, export: bool) -> bool {
        let (id, name, english, tip) = if export {
            (
                "map-export-rail",
                "Réglages",
                "Settings",
                "Réglages d’export · F7",
            )
        } else {
            ("map-places-rail", "Lieux", "Places", "Lieux et prises · F6")
        };
        let panel = if export {
            egui::Panel::right(id)
        } else {
            egui::Panel::left(id)
        };
        panel
            .resizable(false)
            .exact_size(76.)
            .show(ui, |ui| {
                ui.add(egui::Button::new(super::theme::label(ui.ctx(), name, english)).truncate())
                    .on_hover_text(tip)
                    .clicked()
            })
            .inner
    }
}
impl Desk {
    pub(super) fn switching_blocked(&self) -> bool {
        self.entry.is_some() || self.busy() || self.restore.is_some() || self.pending_edit
    }
    pub(super) fn launch(&mut self, app: &mut Studio) -> R<()> {
        let f = self.frame(app)?;
        let p = self.project.as_ref().ok_or("Projet absent.")?;
        if p.region(&f.dimension)?
            != crate::project::canonical(app.world.as_deref().ok_or("Monde fermé.")?)?
        {
            return Err("Le projet et la dimension ouverte diffèrent.".into());
        }
        // The dock can be collapsed while a selection is being changed.
        // Persist the exact frame to which the stage resume marker will refer.
        if (self.pending_edit || self.observed.as_ref() != Some(&f))
            && self.state.draft.as_ref() != Some(&f)
        {
            self.state = p.draft(self.revision, f.clone())?;
            self.revision = self.state.revision;
            self.observed = Some(f.clone());
            self.pending_edit = false;
            app.home.remember(p, &self.state, false);
        }
        app.stage.enter(p, &f, app.palette_colors.clone())
    }
    pub(crate) fn start() -> Self {
        Self {
            open: true,
            inspector: true,
            iso: true,
            capture: std::env::var_os("GEONEXIS_NATIVE_SMOKE_STUDIO_PNG").map(PathBuf::from),
            ..Default::default()
        }
    }
    fn error(&mut self, e: impl Into<String>) {
        self.failed = true;
        self.message = e.into();
    }
    fn note(&mut self, s: impl Into<String>) {
        self.failed = false;
        self.message = s.into();
    }
    pub(super) fn busy(&self) -> bool {
        self.worker.is_some() || self.job.is_some()
    }
    pub(super) fn load(&mut self, app: &Studio, path: PathBuf, create: bool) {
        let Some(tools) = app.tools.clone() else {
            self.error("Choisis un moteur dans Outils.");
            return;
        };
        let world = app.world_root.clone();
        let assets = app.assets.clone();
        let packs = app.first_wins_packs.clone();
        self.note("Lecture du projet…");
        self.worker = Some(thread::spawn(move || {
            let p = if create {
                Project::create(
                    &path,
                    world.as_deref().ok_or("Monde absent.")?,
                    assets.as_deref(),
                    &packs,
                    tools,
                )?
            } else {
                Project::open(&path, tools)?
            };
            let s = p.state()?;
            Ok(ResultData::Opened(Box::new((p, s, create))))
        }));
    }
    pub(super) fn frame(&self, app: &Studio) -> R<Frame> {
        let p = self.project.as_ref().ok_or("Ouvre un projet.")?;
        if app.world_root.as_ref() != Some(&p.binding.world) {
            return Err("Monde différent. Rouvre le projet ou crée un nouveau dossier.".into());
        }
        if app.assets != p.binding.assets || app.first_wins_packs != p.binding.packs {
            return Err("Pour reprendre le plateau, rétablis les ressources du projet dans Export et conflits (F7) · Client et packs.".into());
        }
        self.selected_frame(app)
    }
    fn selected_frame(&self, app: &Studio) -> R<Frame> {
        let d = app
            .dimensions
            .get(app.active_dimension)
            .ok_or("Dimension absente.")?;
        let preset = app.make_preset();
        if app.crop_y {
            parse_y_bounds(&app.min_y, &app.max_y)?;
        }
        presets::fusion::exceptions(&app.no_fusion)?;
        let mut f = Frame {
            slate: self.slate.clone(),
            dimension: d.id.clone(),
            preset,
        };
        f.normalize()?;
        Ok(f)
    }
    fn apply(&mut self, app: &mut Studio, ctx: &egui::Context, frame: &Frame) -> R<()> {
        let p = self.project.as_ref().ok_or("Projet absent.")?;
        let i = app
            .dimensions
            .iter()
            .position(|d| d.id == frame.dimension)
            .ok_or("Dimension absente.")?;
        if crate::project::canonical(&app.dimensions[i].region_dir)?
            != p.region(&frame.dimension)?
        {
            return Err("Le projet appartient à un autre monde.".into());
        }
        if i != app.active_dimension {
            app.set_dimension(i, ctx)
        }
        self.slate = frame.slate.clone();
        let mut preset = frame.preset.clone();
        // Missing fields in a connector frame must use the compact planner defaults.
        preset.crop_y.get_or_insert(false);
        preset.merge_faces.get_or_insert(true);
        preset.instances.get_or_insert(true);
        preset.focus.get_or_insert(false);
        preset.dense.get_or_insert(false);
        preset.appearance.get_or_insert_default();
        preset.ray_partition.get_or_insert(false);
        preset.face_fusion.get_or_insert(true);
        preset.no_fusion.get_or_insert_default();
        preset.scene_preset.get_or_insert_default();
        app.foreground.clear();
        app.apply_preset(preset);
        app.viewport.fit_selection(frame.bounds());
        self.preview = None;
        Ok(())
    }
    fn accept(&mut self, app: &mut Studio, ctx: &egui::Context, r: ResultData) -> R<()> {
        match r {
            ResultData::Launched => self.note("Prise vérifiée · ouverture dans Blender."),
            ResultData::Opened(opened) => {
                let (p, s, create) = *opened;
                if create && self.entry.take().is_some() {
                    app.args.stage = true;
                    crate::stage::remember(&p.root, true);
                }
                self.revision = s.revision;
                self.state = s;
                self.preview = None;
                self.slate = self
                    .state
                    .draft
                    .as_ref()
                    .map(|f| f.slate.clone())
                    .unwrap_or_default();
                self.observed = None;
                self.ranking = None;
                self.pending_edit = false;
                let world = p.binding.world.clone();
                app.assets = p.binding.assets.clone();
                app.assets_pinned = true;
                app.first_wins_packs = p.binding.packs.clone();
                app.home.remember(&p, &self.state, true);
                self.geography.open(&p);
                self.project = Some(p);
                if create
                    && app
                        .world_root
                        .as_deref()
                        .and_then(|path| crate::project::canonical(path).ok())
                        == Some(world.clone())
                {
                    app.world_root = Some(world.clone());
                    self.observed = None;
                }
                if !create || app.world_root.as_ref() != Some(&world) {
                    app.use_world(world.clone(), ctx);
                    self.restore = Some((world, None));
                }
                self.note("");
            }
            ResultData::Preview(r) => {
                self.revision = r.plan.revision;
                self.preview = Some(Preview::load(ctx, *r)?);
                self.note("");
            }
            ResultData::Ranked(r) => {
                self.ranking = Some(r);
                self.note("");
            }
            ResultData::Saved(job) => {
                self.job = job;
                self.note(if self.job.is_none() {
                    "Lieu enregistré."
                } else {
                    "Export en cours…"
                });
            }
        }
        self.next_read = None;
        Ok(())
    }
    fn update(&mut self, app: &mut Studio, ctx: &egui::Context) -> R<()> {
        app.viewport.footprints.clear();
        if self.busy() || self.restore.is_some() {
            ctx.request_repaint_after(Duration::from_millis(70))
        }
        if self.worker.as_ref().is_some_and(|w| w.is_finished()) {
            let r = self
                .worker
                .take()
                .unwrap()
                .join()
                .map_err(|_| "Lecture interrompue.")??;
            self.accept(app, ctx, r)?;
        }
        if let Some(done) = self.job.as_mut().and_then(|j| j.poll()) {
            self.job = None;
            self.next_read = None;
            self.note(format!("Prise {} validée dans Blender.", done?["take"]));
        }
        if let Some(world) = self.welt.show(
            ctx,
            &mut self.welt_open,
            self.project
                .as_ref()
                .filter(|p| app.world_root.as_ref() == Some(&p.binding.world))
                .map(|p| p.root.as_path()),
            &self.slate,
            app.selected.unwrap_or([0, 0, -1, -1]),
        ) {
            self.restore = Some((world.clone(), self.welt.take_open_bounds()));
            self.preview = None;
            app.use_world(world, ctx);
        }
        if self.episode.open
            && let Some(project) = self.project.clone()
            && let Some(dimension) = app
                .dimensions
                .get(app.active_dimension)
                .map(|d| d.id.clone())
            && app.world_root.as_ref() == Some(&project.binding.world)
            && let Some(frame) = self.episode.show(
                ctx,
                &project,
                &dimension,
                &self.slate.series,
                &self.slate.episode,
            )
        {
            self.apply(app, ctx, &frame)?;
        }
        if !app.world_loading
            && let Some((path, crop)) = self.restore.take()
            && app.world_root.as_ref() == Some(&path)
            && app.world.is_some()
        {
            if let Some(b) = crop {
                app.set_selection(Some(b), None);
                app.viewport.fit_selection(b);
                self.note("Instantané Welt ouvert. Crée un nouveau projet pour ses prises.");
            } else if let Some(f) = self.state.draft.clone() {
                self.apply(app, ctx, &f)?;
                self.observed = self.frame(app).ok();
                if !app.args.stage {
                    self.render(app, false)?;
                }
            }
        }
        let Some(p) = &self.project else {
            return Ok(());
        };
        ctx.request_repaint_after(Duration::from_millis(600));
        if self.next_read.is_none_or(|t| Instant::now() >= t) {
            let previous = (self.state.locations.len(), self.state.history.len());
            self.next_read = Some(Instant::now() + Duration::from_millis(550));
            self.state = p.state()?;
            if previous != (self.state.locations.len(), self.state.history.len()) {
                app.home.remember(p, &self.state, false);
            }
        }
        if self.open
            && app.world_root.as_ref() == Some(&p.binding.world)
            && let Some(d) = app.dimensions.get(app.active_dimension)
        {
            for t in self
                .state
                .history
                .iter()
                .rev()
                .map(|t| &t.plan)
                .chain(self.state.locations.iter().rev())
                .filter(|t| t.frame.dimension == d.id && t.frame.slate.series == self.slate.series)
                .take(8)
            {
                let b = t.frame.bounds();
                if Some(b) != app.selected && !app.viewport.footprints.contains(&(b, false)) {
                    app.viewport.footprints.push((b, false))
                }
            }
            if let Some(q) = &self.state.proposal
                && q.revision == self.state.revision
                && q.frame.dimension == d.id
            {
                app.viewport.footprints.push((q.frame.bounds(), true))
            }
        }
        if self.open
            && !app.world_loading
            && self.revision == self.state.revision
            && let Ok(local) = self.frame(app)
        {
            if self.observed.as_ref() != Some(&local) {
                self.observed = Some(local.clone());
                self.pending_edit = true;
            }
            // Commit a drag only on release. The revision check also covers a second desktop.
            if self.pending_edit
                && !self.busy()
                && !ctx.input(|i| i.pointer.any_down())
                && !ctx.egui_wants_keyboard_input()
            {
                self.pending_edit = false;
                self.state = p.draft(self.revision, local)?;
                app.home.remember(p, &self.state, false);
                self.revision = self.state.revision;
            }
        }
        self.capture(ctx);
        Ok(())
    }
}

#[cfg(test)]
impl Desk {
    pub(in crate::studio) fn test_scene_name(&mut self, scene: &str) {
        self.slate.scene = scene.to_owned();
    }
}
