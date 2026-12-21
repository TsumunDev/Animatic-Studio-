use super::{Desk, Studio, egui};
use crate::{
    WARN,
    map::geography::{Action, Footprint, Overlay, Path, Pick},
    project::{
        Project, R, State,
        geography::{Book, Point, Route, Scene},
    },
};
use std::collections::{BTreeSet, VecDeque};

const COLORS: [egui::Color32; 5] = [
    egui::Color32::from_rgb(89, 199, 255),
    egui::Color32::from_rgb(250, 133, 186),
    egui::Color32::from_rgb(208, 192, 106),
    egui::Color32::from_rgb(149, 231, 138),
    egui::Color32::from_rgb(180, 161, 255),
];

#[derive(Default)]
pub(super) struct Geography {
    book: Option<Book>,
    past: VecDeque<Book>,
    pub(super) message: Option<String>,
    visible: bool,
    route: Option<u64>,
    highlighted: BTreeSet<u64>,
    waypoint: Option<u64>,
    pick: Option<Pick>,
    actor_name: String,
}

impl Geography {
    pub(super) fn open(&mut self, project: &Project) {
        *self = Self {
            visible: true,
            ..Self::default()
        };
        match Book::read(project) {
            Ok(book) => self.book = Some(book),
            Err(error) => self.message = Some(error),
        }
    }

    fn edit(&mut self, project: &Project, mutate: impl FnOnce(&mut Book) -> R<()>) {
        let Some(old) = &self.book else { return };
        let mut next = old.clone();
        let result = mutate(&mut next).and_then(|_| next.replace(project, old.revision));
        match result {
            Ok(saved) => {
                self.past.push_back(old.clone());
                if self.past.len() > 24 {
                    self.past.pop_front();
                }
                self.book = Some(saved);
                self.message = None;
            }
            Err(error) => self.message = Some(error),
        }
    }

    fn undo(&mut self, project: &Project) {
        let (Some(old), Some(book)) = (self.past.back(), &self.book) else {
            return;
        };
        match old.clone().replace(project, book.revision) {
            Ok(saved) => {
                self.book = Some(saved);
                self.past.pop_back();
                self.message = None;
            }
            Err(error) => self.message = Some(error),
        }
    }

    fn mark(book: &mut Book, point: &Point, dimension: &str, series: &str, episode: &str) {
        let [x, z] = point.block.map(|b| b.div_euclid(16));
        for scene in book.scenes.iter_mut().filter(|s| {
            s.frame.dimension == dimension
                && s.frame.slate.series == series
                && s.frame.slate.episode == episode
        }) {
            let [a, b, c, d] = scene.frame.bounds();
            if point.scene == Some(scene.id) || ((a..=c).contains(&x) && (b..=d).contains(&z)) {
                scene.review = true;
            }
        }
    }

    pub(super) fn map_action(&mut self, project: &Project, dimension: &str, action: Action) {
        let selected = self.waypoint;
        let mut focused = None;
        self.edit(project, |book| {
            match action {
                Action::Insert(Pick::Relief, _) => return Err("Choisis un outil de relief.".into()),
                Action::Insert(Pick::Spawn, block) => {
                    let id = book
                        .spawn
                        .as_ref()
                        .map(|(_, p)| p.id)
                        .unwrap_or_else(|| book.allocate());
                    let note = book
                        .spawn
                        .as_ref()
                        .map_or_else(|| "Point de départ".into(), |(_, p)| p.note.clone());
                    book.spawn = Some((
                        dimension.into(),
                        Point {
                            id,
                            block,
                            note,
                            scene: None,
                        },
                    ));
                }
                Action::Insert(Pick::Waypoint(route), block) => {
                    let point = Point {
                        id: book.allocate(),
                        block,
                        ..Default::default()
                    };
                    let route = book
                        .routes
                        .iter_mut()
                        .find(|r| r.id == route && r.dimension == dimension)
                        .ok_or("Trajet absent de cette dimension.")?;
                    let i = selected
                        .and_then(|id| route.points.iter().position(|p| p.id == id))
                        .map_or(route.points.len(), |i| i + 1);
                    focused = Some(point.id);
                    route.points.insert(i, point);
                }
                Action::Move(id, waypoint, block) => {
                    let route = book
                        .routes
                        .iter_mut()
                        .find(|r| r.id == id && r.dimension == dimension)
                        .ok_or("Trajet absent de cette dimension.")?;
                    let point = route
                        .points
                        .iter_mut()
                        .find(|p| p.id == waypoint)
                        .ok_or("Point de passage absent.")?;
                    if point.block != block {
                        let old = point.clone();
                        point.block = block;
                        let new = point.clone();
                        let (series, episode) = (route.series.clone(), route.episode.clone());
                        Self::mark(book, &old, dimension, &series, &episode);
                        Self::mark(book, &new, dimension, &series, &episode);
                    }
                    focused = Some(waypoint);
                }
            }
            Ok(())
        });
        if self.message.is_none() {
            self.waypoint = focused.or(self.waypoint);
            self.pick = None;
        }
    }

    fn overlay(&self, dimension: &str, series: &str, episode: &str, state: &State) -> Overlay {
        let mut overlay = Overlay::default();
        let Some(book) = &self.book else {
            return overlay;
        };
        if !self.visible {
            return overlay;
        }
        overlay.pick = self.pick;
        overlay.editing = self.route;
        overlay.spawn = book
            .spawn
            .as_ref()
            .filter(|(d, _)| d == dimension)
            .map(|(_, p)| (p.block, p.note.clone()));
        for (i, scene) in book.scope(dimension, series, episode).enumerate() {
            let take = find_take(state, scene);
            let label = format!("{} · {}", i + 1, scene.frame.slate.scene);
            let bounds = scene.frame.footprint();
            overlay.footprints.push(Footprint {
                bounds,
                label: if scene.review {
                    format!("{label} · À revoir")
                } else {
                    label.clone()
                },
                delivered: take.is_some_and(|take| take.plan.frame.footprint() == bounds)
                    && !scene.review,
            });
            if let Some(take) = take
                && (take.plan.frame.bounds() != bounds || scene.review)
            {
                overlay.footprints.push(Footprint {
                    bounds: take.plan.frame.bounds(),
                    label: format!("{label} · Prise"),
                    delivered: true,
                });
            }
        }
        for (i, route) in book
            .routes
            .iter()
            .filter(|r| r.dimension == dimension && r.series == series && r.episode == episode)
            .enumerate()
        {
            overlay.routes.push(Path {
                id: route.id,
                color: COLORS[i % COLORS.len()],
                leading: self.highlighted.is_empty() || self.highlighted.contains(&route.id),
                points: route
                    .points
                    .iter()
                    .map(|p| (p.id, p.block, p.note.clone()))
                    .collect(),
            });
        }
        overlay
    }
}

fn find_take<'a>(state: &'a State, scene: &Scene) -> Option<&'a crate::project::Take> {
    state.history.iter().rev().find(|take| {
        let frame = &take.plan.frame;
        frame.dimension == scene.frame.dimension
            && frame.slate.series == scene.frame.slate.series
            && frame.slate.episode == scene.frame.slate.episode
            && frame.slate.scene == scene.frame.slate.scene
            && scene.take.as_ref().map_or_else(
                || frame.footprint() == scene.frame.footprint(),
                |id| id == &take.plan.id,
            )
    })
}

impl Desk {
    pub(in crate::studio) fn edit_geography(
        &mut self,
        dimension: &str,
        bounds: Option<[i32; 4]>,
        action: Action,
    ) {
        if let Some(project) = &self.project {
            if let Action::Insert(Pick::Relief, center) = action {
                self.relief.point(project, dimension, bounds, center);
            } else {
                self.geography.map_action(project, dimension, action);
            }
        }
    }

    pub(super) fn map_overlay(&self, dimension: &str) -> Overlay {
        let mut overlay = self.geography.overlay(
            dimension,
            &self.slate.series,
            &self.slate.episode,
            &self.state,
        );
        self.relief.overlay(dimension, &mut overlay);
        overlay
    }

    pub(super) fn geography_panel(&mut self, app: &mut Studio, ui: &mut egui::Ui) {
        let Some(project) = self.project.clone() else {
            return;
        };
        let Some(dimension) = app
            .dimensions
            .get(app.active_dimension)
            .map(|d| d.id.clone())
        else {
            return;
        };
        if app.world_loading || app.world_root.as_ref() != Some(&project.binding.world) {
            return;
        }
        let current = self.selected_frame(app).ok();
        let scope = (&self.slate.series.clone(), &self.slate.episode.clone());
        if ui.button("Agents · Épisode").clicked() {
            self.episode.open = true;
        }
        if ui.button("Projection").clicked() {
            self.episode.open = false;
            app.projection = Some(super::super::projection::Desk::open(
                project.clone(),
                crate::project::projection::Scope {
                    dimension: dimension.clone(),
                    series: scope.0.clone(),
                    episode: scope.1.clone(),
                },
            ));
        }
        let geo = &mut self.geography;
        let mut restore = None;
        let mut open = None;
        ui.collapsing("Itinéraire et scènes", |ui| {
            if let Some(message) = &geo.message {
                ui.colored_label(WARN, message);
            }
            if ui.button("Actualiser la géographie").clicked() {
                geo.open(&project);
            }
            ui.checkbox(&mut geo.visible, "Afficher les scènes et trajets");
            if geo.book.is_none() {
                return;
            }
            ui.label(format!("{} · {}", scope.0, scope.1));
            if ui
                .button("Placer le point de départ sur la carte")
                .clicked()
            {
                geo.pick = Some(Pick::Spawn);
                geo.visible = true;
            }
            if geo.pick.is_some() {
                ui.weak("Clique sur la carte pour placer le repère.");
                if ui.button("Annuler le placement").clicked()
                    || ui.input(|i| i.key_pressed(egui::Key::Escape))
                {
                    geo.pick = None;
                }
            }
            if ui
                .add_enabled(
                    current.is_some(),
                    egui::Button::new("Enregistrer le cadre de cette scène"),
                )
                .clicked()
                && let Some(frame) = current.clone()
            {
                geo.edit(&project, |book| {
                    let same = book.scenes.iter_mut().find(|s| {
                        s.frame.dimension == frame.dimension
                            && s.frame.slate.series == frame.slate.series
                            && s.frame.slate.episode == frame.slate.episode
                            && s.frame.slate.scene == frame.slate.scene
                    });
                    if let Some(scene) = same {
                        if scene.take.is_none() {
                            scene.take = find_take(&self.state, scene).map(|t| t.plan.id.clone());
                        }
                        scene.frame = frame;
                        scene.review = false;
                    } else {
                        let id = book.allocate();
                        let mut scene = Scene {
                            id,
                            frame,
                            take: None,
                            review: false,
                        };
                        scene.take = find_take(&self.state, &scene).map(|t| t.plan.id.clone());
                        book.scenes.push(scene);
                    }
                    Ok(())
                });
            }
            if let Some(book) = &geo.book {
                for (i, scene) in book.scope(&dimension, scope.0, scope.1).enumerate() {
                    let take = find_take(&self.state, scene);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .button(format!("{} · {}", i + 1, scene.frame.slate.scene))
                            .clicked()
                        {
                            restore = Some(scene.frame.clone());
                        }
                        if let Some(take) = take {
                            if ui.small_button("Cadre de la prise").clicked() {
                                restore = Some(take.plan.frame.clone());
                            }
                            if ui.small_button("Ouvrir la prise Blender").clicked() {
                                open = Some(take.clone());
                            }
                        } else {
                            ui.weak("Planifiée");
                        }
                        if scene.review {
                            ui.colored_label(WARN, "À revoir");
                        }
                    });
                }
            }
            ui.separator();
            geo.routes(ui, &project, &dimension, scope.0, scope.1);
            if ui
                .add_enabled(
                    !geo.past.is_empty(),
                    egui::Button::new("Annuler la dernière modification"),
                )
                .clicked()
            {
                geo.undo(&project);
            }
        });
        if let Some(take) = open {
            self.open_take(take);
        }
        if let Some(frame) = restore
            && let Err(error) = self.apply(app, &ui.ctx().clone(), &frame)
        {
            self.error(error);
        }
    }
}

impl Geography {
    fn routes(
        &mut self,
        ui: &mut egui::Ui,
        project: &Project,
        dimension: &str,
        series: &str,
        episode: &str,
    ) {
        let mut create = false;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.actor_name)
                    .char_limit(48)
                    .desired_width(100.)
                    .hint_text("Personnage / groupe"),
            );
            create = ui
                .add_enabled(
                    !self.actor_name.trim().is_empty(),
                    egui::Button::new("Nouveau trajet"),
                )
                .clicked();
        });
        if create {
            let name = self.actor_name.trim().to_owned();
            let mut active = None;
            self.edit(project, |book| {
                let id = book.allocate();
                active = Some(id);
                book.routes.push(Route {
                    id,
                    character: name,
                    dimension: dimension.into(),
                    series: series.into(),
                    episode: episode.into(),
                    points: Vec::new(),
                });
                Ok(())
            });
            if self.message.is_none() {
                self.route = active;
                self.actor_name.clear();
                self.waypoint = None;
            }
        }
        let Some(book) = &self.book else { return };
        for route in book
            .routes
            .iter()
            .filter(|r| r.dimension == dimension && r.series == series && r.episode == episode)
        {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(self.route == Some(route.id), &route.character)
                    .clicked()
                {
                    self.route = Some(route.id);
                    self.waypoint = None;
                }
                let marked = self.highlighted.contains(&route.id);
                if ui.selectable_label(marked, "Accentuer").clicked() {
                    if marked {
                        self.highlighted.remove(&route.id);
                    } else {
                        self.highlighted.insert(route.id);
                    }
                }
            });
        }
        if !self.highlighted.is_empty() && ui.small_button("Réinitialiser les accents").clicked() {
            self.highlighted.clear();
        }
        let Some(route) = book.routes.iter().find(|r| {
            Some(r.id) == self.route
                && r.dimension == dimension
                && r.series == series
                && r.episode == episode
        }) else {
            return;
        };
        let id = route.id;
        if ui
            .add_enabled(
                route.points.len() < 64,
                egui::Button::new("Insérer un point sur la carte"),
            )
            .clicked()
        {
            self.pick = Some(Pick::Waypoint(id));
            self.visible = true;
        }
        for (i, point) in route.points.iter().enumerate() {
            let name = format!("{} · X {} / Z {}", i + 1, point.block[0], point.block[1]);
            if ui
                .selectable_label(self.waypoint == Some(point.id), name)
                .on_hover_text(&point.note)
                .clicked()
            {
                self.waypoint = Some(point.id);
            }
        }
        if let Some(mut point) = route
            .points
            .iter()
            .find(|p| Some(p.id) == self.waypoint)
            .cloned()
        {
            let mut changed = false;
            let stored_note = point.note.clone();
            let note_id =
                ui.make_persistent_id((project.root.as_path(), "route-note-typed", point.id));
            if let Some(typed) = ui.memory(|m| m.data.get_temp::<String>(note_id)) {
                point.note = typed;
            }
            let response = ui.add(
                egui::TextEdit::singleline(&mut point.note)
                    .char_limit(120)
                    .hint_text("Note du point")
                    .id_salt(("route-note", point.id)),
            );
            if response.changed() {
                ui.memory_mut(|m| m.data.insert_temp(note_id, point.note.clone()));
            }
            let save_note = ui.small_button("Enregistrer la note").clicked();
            changed |= (response.lost_focus() || save_note) && point.note != stored_note;
            let scene_name = point
                .scene
                .and_then(|id| book.scenes.iter().find(|s| s.id == id))
                .map_or("Aucune scène", |scene| scene.frame.slate.scene.as_str());
            egui::ComboBox::from_id_salt(("route-scene", point.id))
                .selected_text(scene_name)
                .show_ui(ui, |ui| {
                    changed |= ui
                        .selectable_value(&mut point.scene, None, "Aucune scène")
                        .changed();
                    for s in book.scope(dimension, series, episode) {
                        changed |= ui
                            .selectable_value(&mut point.scene, Some(s.id), &s.frame.slate.scene)
                            .changed();
                    }
                });
            let remove =
                crate::studio::theme::destructive(ui, egui::Button::new("Retirer ce point"))
                    .clicked();
            if changed || remove {
                ui.memory_mut(|m| m.data.remove::<String>(note_id));
                self.edit(project, |book| {
                    let route = book
                        .routes
                        .iter_mut()
                        .find(|r| r.id == id)
                        .ok_or("Itinéraire absent.")?;
                    let i = route
                        .points
                        .iter()
                        .position(|p| p.id == point.id)
                        .ok_or("Point absent.")?;
                    if remove {
                        route.points.remove(i);
                    } else {
                        route.points[i] = point;
                    }
                    Ok(())
                });
            }
        }
    }
}
