//! Map interaction for a bounded terrain overlay. The Java world stays mounted.
use crate::{
    WARN,
    map::geography::{Overlay, Pick},
    project::{
        Bounds, Project, R,
        geography::Book,
        relief::{Cell, Terrain},
    },
};
use eframe::egui;
use std::time::Duration;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    thread::JoinHandle,
};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::studio) enum EditMode {
    #[default]
    Normal,
    Edit,
}

enum ResultData {
    Read(Terrain),
    Stroke(Vec<Cell>),
    Publish(Terrain),
}

#[derive(Default)]
pub(in crate::studio) struct Panel {
    pub mode: EditMode,
    target: Option<(PathBuf, String)>,
    terrain: Option<Terrain>,
    draft: Vec<Cell>,
    undo: Vec<Vec<Cell>>,
    brush: Option<bool>,
    radius: i32,
    worker: Option<JoinHandle<R<ResultData>>>,
    message: Option<(String, bool)>,
    affected: Vec<String>,
}

impl Panel {
    fn begin(&mut self, p: &Project, dimension: &str) {
        let target = (p.root.clone(), dimension.into());
        if self.target.as_ref() == Some(&target) {
            return;
        }
        self.worker = None;
        self.target = Some(target);
        self.terrain = None;
        self.draft.clear();
        self.undo.clear();
        self.brush = None;
        self.message = None;
        self.affected.clear();
        let p = p.clone();
        let d = dimension.to_owned();
        self.worker = Some(std::thread::spawn(move || {
            Terrain::read(&p, &d).map(ResultData::Read)
        }));
    }

    fn poll(&mut self, ctx: &egui::Context, p: &Project) {
        let Some(worker) = &self.worker else {
            return;
        };
        if !worker.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(32));
            return;
        }
        let result = self
            .worker
            .take()
            .unwrap()
            .join()
            .unwrap_or_else(|_| Err("Calcul du relief interrompu.".into()));
        match result {
            Ok(ResultData::Read(terrain)) => {
                self.draft = terrain.accepted.cells.clone();
                self.terrain = Some(terrain);
            }
            Ok(ResultData::Stroke(cells)) => {
                self.undo.push(std::mem::replace(&mut self.draft, cells));
                if self.undo.len() > 24 {
                    self.undo.remove(0);
                }
            }
            Ok(ResultData::Publish(terrain)) => {
                self.affected = self.affected(p, &terrain).unwrap_or_default();
                self.message = Some((
                    format!(
                        "Révision {} appliquée · {} scène(s) liée(s)",
                        terrain.accepted.id,
                        self.affected.len()
                    ),
                    false,
                ));
                self.draft = terrain.accepted.cells.clone();
                self.terrain = Some(terrain);
                self.undo.clear();
            }
            Err(error) => self.message = Some((error, true)),
        }
    }

    fn affected(&self, project: &Project, terrain: &Terrain) -> R<Vec<String>> {
        let Some((_, dimension)) = &self.target else {
            return Ok(Vec::new());
        };
        let old: BTreeMap<_, _> = terrain
            .previous
            .iter()
            .flat_map(|r| r.cells.iter())
            .map(|c| (c.position, c.after))
            .collect();
        let new: BTreeMap<_, _> = terrain
            .accepted
            .cells
            .iter()
            .map(|c| (c.position, c.after))
            .collect();
        let delta: BTreeSet<_> = old
            .keys()
            .chain(new.keys())
            .filter(|p| old.get(*p) != new.get(*p))
            .copied()
            .collect();
        let book = Book::read(project)?;
        Ok(book
            .scenes
            .iter()
            .filter(|s| {
                &s.frame.dimension == dimension
                    && delta
                        .iter()
                        .any(|&p| crate::project::relief::inside(s.frame.footprint(), p))
            })
            .map(|s| format!("{} · {}", s.frame.slate.episode, s.frame.slate.scene))
            .collect())
    }

    pub(in crate::studio) fn controls(
        &mut self,
        ui: &mut egui::Ui,
        project: Option<&Project>,
        dimension: Option<&str>,
        bounds: Option<Bounds>,
    ) -> bool {
        let mut world = false;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.mode, EditMode::Normal, "Normal");
            ui.selectable_value(&mut self.mode, EditMode::Edit, "Édition");
        });
        let (Some(p), Some(d)) = (project, dimension) else {
            if self.mode == EditMode::Edit {
                ui.weak("Ouvre un projet lié à cette carte.");
            }
            self.brush = None;
            self.target = None;
            self.terrain = None;
            return false;
        };
        self.begin(p, d);
        self.poll(ui.ctx(), p);
        if self.mode == EditMode::Normal {
            self.brush = None;
            return false;
        }
        ui.horizontal_wrapped(|ui| {
            world = ui.button("Échange .world…").clicked();
            if ui
                .add_enabled(
                    self.worker.is_none(),
                    egui::Button::new("Actualiser le relief"),
                )
                .clicked()
            {
                self.target = None;
                self.begin(p, d);
            }
            if self.worker.is_some() {
                ui.spinner();
            }
        });
        if let Some(terrain) = self.terrain.clone() {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Relief r{}", terrain.accepted.id));
                ui.add_enabled_ui(bounds.is_some() && self.worker.is_none(), |ui| {
                    let rise = ui
                        .selectable_label(self.brush == Some(true), "Monter")
                        .clicked();
                    let lower = ui
                        .selectable_label(self.brush == Some(false), "Abaisser")
                        .clicked();
                    if rise || lower {
                        self.brush = (self.brush != Some(rise)).then_some(rise);
                    }
                    ui.add(
                        egui::DragValue::new(&mut self.radius)
                            .range(0..=4)
                            .prefix("Rayon "),
                    );
                });
                if self.brush.is_some() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.brush = None;
                }
            });
            ui.horizontal_wrapped(|ui| {
                let edited = self.draft != terrain.accepted.cells;
                let idle = self.worker.is_none();
                if ui
                    .add_enabled(
                        idle && !self.undo.is_empty(),
                        egui::Button::new("Annuler le trait"),
                    )
                    .clicked()
                    && let Some(previous) = self.undo.pop()
                {
                    self.draft = previous;
                }
                if ui
                    .add_enabled(idle && edited, egui::Button::new("Appliquer le relief"))
                    .clicked()
                {
                    self.publish(p, terrain.clone(), self.draft.clone());
                }
                if let Some(previous) = &terrain.previous
                    && ui
                        .add_enabled(
                            idle && !edited,
                            egui::Button::new("Rétablir le relief précédent"),
                        )
                        .clicked()
                {
                    self.publish(p, terrain.clone(), previous.cells.clone());
                }
            });
            if bounds.is_none() {
                ui.weak("Sélectionne le cadre en mode Normal avant de peindre.");
            } else if self.brush.is_some() {
                ui.weak("Clique sur le sol naturel dans le cadre. Le trait est préparé avant application.");
            }
        }
        if let Some((message, error)) = &self.message {
            if *error {
                ui.colored_label(WARN, message);
            } else {
                ui.label(message);
            }
        }
        for label in &self.affected {
            ui.weak(label);
        }
        world
    }

    fn publish(&mut self, project: &Project, terrain: Terrain, cells: Vec<Cell>) {
        self.message = None;
        self.brush = None;
        let p = project.clone();
        self.worker = Some(std::thread::spawn(move || {
            terrain.publish(&p, cells).map(ResultData::Publish)
        }));
    }

    pub(super) fn point(
        &mut self,
        project: &Project,
        dimension: &str,
        bounds: Option<Bounds>,
        center: [i32; 2],
    ) {
        let (Some(raise), Some(bounds), true) = (self.brush, bounds, self.worker.is_none()) else {
            return;
        };
        let result = project.region(dimension).map(|p| p.to_path_buf());
        let Ok(path) = result else {
            self.message = Some((result.unwrap_err(), true));
            return;
        };
        self.message = None;
        let previous = self.draft.clone();
        let radius = self.radius;
        self.worker = Some(std::thread::spawn(move || {
            crate::project::relief::stroke(&path, bounds, &previous, center, radius, raise)
                .map(ResultData::Stroke)
        }));
    }

    pub(super) fn overlay(&self, dimension: &str, overlay: &mut Overlay) {
        if self.target.as_ref().is_none_or(|(_, d)| d != dimension) {
            return;
        }
        let Some(terrain) = &self.terrain else {
            return;
        };
        let base: BTreeMap<_, _> = terrain
            .accepted
            .cells
            .iter()
            .map(|c| (c.position, c.after))
            .collect();
        let draft: BTreeMap<_, _> = self.draft.iter().map(|c| (c.position, c.after)).collect();
        let mut columns = BTreeMap::new();
        for p in base.keys().chain(draft.keys()) {
            let [x, _, z] = *p;
            let pending = self.mode == EditMode::Edit && base.get(p) != draft.get(p);
            if self.mode == EditMode::Edit || base.contains_key(p) {
                *columns.entry([x, z]).or_insert(false) |= pending;
            }
        }
        overlay.relief = columns.into_iter().collect();
        if self.mode == EditMode::Edit && self.brush.is_some() {
            overlay.pick = Some(Pick::Relief);
        }
    }
}

#[cfg(test)]
impl Panel {
    pub(in crate::studio) fn has_stroke(&self) -> bool {
        self.terrain
            .as_ref()
            .is_some_and(|t| t.accepted.cells != self.draft)
    }
}
