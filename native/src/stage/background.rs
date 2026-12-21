use super::*;
use crate::{project::background, studio::theme::label};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Checkpoint {
    pub project: Option<String>,
    pub world: String,
    pub scope: String,
    pub map_revision: u64,
    pub revision: u64,
    pub rig_revision: u64,
    pub draft_digest: [u8; 32],
    pub shots: usize,
    pub frames: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relief: Option<[u8; 32]>,
}

pub(crate) fn checkpoint(project: &Project) -> R<Checkpoint> {
    let state = project.state()?;
    let frame = state
        .draft
        .ok_or("Enregistre une scène avant de lancer un calcul.")?;
    let rig = Rig::open(project, &frame, View::default())?;
    let board = story::Board::open(project, &rig, None)?;
    let doc = &board.doc;
    let frames = doc.cut.duration();
    if doc.revision == 0 || frames == 0 {
        return Err("Le projet doit avoir un montage enregistré et lisible.".into());
    }
    let bytes = serde_json::to_vec(&doc.cut).map_err(|_| "Montage illisible.")?;
    let terrain = crate::project::relief::Terrain::read(project, &frame.dimension)?;
    let footprint = frame.footprint();
    let cells: Vec<_> = terrain
        .accepted
        .cells
        .iter()
        .filter(|cell| crate::project::relief::inside(footprint, cell.position))
        .collect();
    let relief = (!cells.is_empty())
        .then(|| {
            serde_json::to_vec(&cells)
                .map(|data| Sha256::digest(data).into())
                .map_err(|_| "Relief illisible.")
        })
        .transpose()?;
    Ok(Checkpoint {
        project: crate::project::identity::load(&project.root)?,
        world: project.binding.world_id.clone(),
        scope: doc.scope.clone(),
        map_revision: state.revision,
        revision: doc.revision,
        rig_revision: rig.revision(),
        draft_digest: Sha256::digest(bytes).into(),
        shots: doc.cut.shots.len(),
        frames,
        relief,
    })
}

#[derive(Default)]
pub(super) struct Panel {
    open: bool,
    rows: Vec<background::Record>,
    polling: Option<JoinHandle<R<Vec<background::Record>>>>,
    action: Option<JoinHandle<R<background::Record>>>,
    at: Option<Instant>,
    message: Option<String>,
}

enum Action {
    Start(String),
    Cancel(String),
    Retry(String),
}

impl Panel {
    pub(super) fn button(&mut self, ui: &mut egui::Ui) {
        if ui.button(label(ui.ctx(), "Tâches", "Jobs")).clicked() {
            self.open = true;
            self.at = None;
        }
    }

    fn perform(&mut self, project: &Project, action: Action) {
        let project = project.clone();
        self.message = None;
        self.action = Some(std::thread::spawn(move || match action {
            Action::Start(request) => background::start(&project, &request),
            Action::Cancel(id) => background::cancel(&project, &id),
            Action::Retry(id) => background::restart(&project, &id),
        }));
    }

    fn pump(&mut self, project: &Project, ctx: &egui::Context) {
        if self.action.as_ref().is_some_and(|job| job.is_finished()) {
            match self
                .action
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Tâche indisponible.".into()))
            {
                Ok(record) => self.message = Some(record.status.label().into()),
                Err(error) => self.message = Some(error),
            }
            self.at = None;
        }
        if self.polling.as_ref().is_some_and(|job| job.is_finished()) {
            match self
                .polling
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Historique indisponible.".into()))
            {
                Ok(rows) => self.rows = rows,
                Err(error) => self.message = Some(error),
            }
        }
        if self.polling.is_none() && self.at.is_none_or(|at| Instant::now() >= at) {
            let project = project.clone();
            self.polling = Some(std::thread::spawn(move || background::list(&project)));
            self.at = Some(Instant::now() + Duration::from_millis(650));
        }
        ctx.request_repaint_after(Duration::from_millis(
            if self.polling.is_some() || self.action.is_some() {
                40
            } else {
                650
            },
        ));
    }

    pub(super) fn show(&mut self, ctx: &egui::Context, project: &Project, doc: (&str, u64)) {
        if !self.open {
            return;
        }
        self.pump(project, ctx);
        let mut action = None;
        let idle = self.action.is_none();
        egui::Window::new(label(ctx, "Calculs de la scène", "Scene jobs"))
            .open(&mut self.open)
            .default_width(430.)
            .show(ctx, |ui| {
                ui.weak(label(
                    ctx,
                    "Vérifie le dernier montage enregistré et les sources de son décor.",
                    "Check the last saved cut and its terrain sources.",
                ));
                if ui
                    .add_enabled(
                        idle,
                        egui::Button::new(label(
                            ctx,
                            "Vérifier en arrière-plan",
                            "Check in background",
                        )),
                    )
                    .clicked()
                {
                    let request = format!("audit-{}-{}", doc.1, &doc.0[..doc.0.len().min(20)]);
                    action = Some(Action::Start(request));
                }
                if let Some(message) = &self.message {
                    ui.weak(message);
                }
                if self.rows.is_empty() && self.polling.is_none() {
                    ui.weak("Aucun calcul pour ce projet.");
                }
                egui::ScrollArea::vertical()
                    .max_height(280.)
                    .show(ui, |ui| {
                        for row in &self.rows {
                            ui.group(|ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.strong(row.status.label());
                                    ui.weak(format!(
                                        "r{} · {} plans · {} i",
                                        row.checkpoint.revision,
                                        row.checkpoint.shots,
                                        row.checkpoint.frames
                                    ));
                                });
                                ui.weak(format!("#{}", &row.id[..12]))
                                    .on_hover_text(&row.id);
                                if row.checkpoint.scope != doc.0 || row.checkpoint.revision != doc.1
                                {
                                    ui.weak("Autre version de la scène");
                                }
                                if matches!(
                                    row.status,
                                    background::Status::Queued | background::Status::Running
                                ) && ui.add_enabled(idle, egui::Button::new("Annuler")).clicked()
                                {
                                    action = Some(Action::Cancel(row.id.clone()));
                                }
                                if matches!(
                                    row.status,
                                    background::Status::Queued
                                        | background::Status::Interrupted
                                        | background::Status::Failed
                                        | background::Status::Cancelled
                                ) && ui
                                    .add_enabled(idle, egui::Button::new("Relancer"))
                                    .clicked()
                                {
                                    action = Some(Action::Retry(row.id.clone()));
                                }
                            });
                        }
                    });
            });
        if let Some(action) = action {
            self.perform(project, action);
        }
    }
}
