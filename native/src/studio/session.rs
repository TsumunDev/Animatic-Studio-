//! Personal navigation only. Scene, playhead and scout data keep their existing owners.
use super::{
    Desk,
    home::{self, catalog},
};
use crate::{
    Studio, display_name,
    stage::{self, Mode},
};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    io,
    path::{Path, PathBuf},
};

const NAME: &str = "workspace-v1.json";
const MAX: usize = 48;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Tab {
    root: PathBuf,
    project: bool,
    id: Option<String>,
    history: Vec<Option<Mode>>,
}
impl Tab {
    fn view(&self) -> Option<Mode> {
        self.history.last().copied().flatten()
    }
    fn visit(&mut self, view: Option<Mode>) {
        if self.history.last() != Some(&view) {
            self.history.push(view);
            if self.history.len() > 32 {
                self.history.remove(0);
            }
        }
    }
    fn matches(&self, other: &Self) -> bool {
        self.project == other.project
            && self.id == other.id
            && (self.root == other.root || self.project && self.id.is_some())
    }
    fn resolve(&self, h: &home::Home) -> Option<PathBuf> {
        if self.project {
            h.resolve_project(&self.root, &self.id)
        } else {
            h.resolve_map(&self.root, &self.id)
        }
    }
}
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Workspace {
    #[serde(default)]
    last_plan: Option<(PathBuf, Option<String>, String)>,
    tabs: Vec<Tab>,
    active: usize,
    retained: Vec<Tab>,
    keep: Option<bool>,
    compact: bool,
    alphabetical: bool,
}
impl Workspace {
    fn read(profile: &Path) -> io::Result<Self> {
        match catalog::read_json::<Self>(&profile.join(NAME), 512 * 1024) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Ok(w)
                if w.tabs.len() > MAX
                    || w.retained.len() > MAX
                    || w.active >= w.tabs.len().max(1)
                    || w.tabs.iter().chain(&w.retained).any(|t| {
                        !t.root.is_absolute()
                            || t.history.is_empty()
                            || t.history.len() > 32
                            || (!t.project && t.history != [None])
                    }) =>
            {
                Err(io::Error::other("Session invalide."))
            }
            r => r,
        }
    }
    fn save(&self, profile: &Path) -> io::Result<Self> {
        catalog::edit_profile(profile, NAME, "workspace-v1.lock", Self::read, |current| {
            current.clone_from(self);
            Ok(())
        })
    }
    fn remember(&mut self, tab: Tab, keep: bool) {
        self.retained.retain(|t| !t.matches(&tab));
        if keep && tab.project {
            self.retained.insert(0, tab);
            self.retained.truncate(MAX);
        }
    }
}
#[derive(Default)]
pub(crate) struct Session {
    loaded: bool,
    started: bool,
    was_live: bool,
    changed: bool,
    saved: Workspace,
    tabs: Vec<Tab>,
    active: usize,
    closing: Option<usize>,
    keep: bool,
    always: bool,
    warning: Option<String>,
}
impl Session {
    fn track(&mut self, mut tab: Tab, view: Option<Mode>) {
        if let Some(i) = self.tabs.iter().position(|t| t.matches(&tab)) {
            if self.active == i && self.tabs[i].view() == view && self.tabs[i].root == tab.root {
                return;
            }
            self.tabs[i].root = tab.root;
            self.tabs[i].visit(view);
            self.active = i;
        } else {
            if let Some(t) = self
                .saved
                .tabs
                .iter()
                .chain(&self.saved.retained)
                .find(|t| t.matches(&tab))
            {
                tab.history.clone_from(&t.history);
            }
            tab.visit(view);
            if self.tabs.len() >= MAX {
                self.tabs.remove(0);
            }
            self.active = self.tabs.len();
            self.tabs.push(tab);
        }
        self.started = true;
        self.changed = true;
    }
    fn context(&self, root: &Path) -> Option<&Tab> {
        self.tabs
            .iter()
            .chain(&self.saved.tabs)
            .chain(&self.saved.retained)
            .find(|t| t.project && t.root == root)
    }
    fn persist(&mut self) {
        if !self.changed {
            return;
        }
        self.changed = false;
        if self.started {
            let previous = std::mem::take(&mut self.saved.tabs);
            for t in previous {
                if !self.tabs.iter().any(|a| a.matches(&t)) {
                    self.saved.remember(t, true);
                }
            }
            self.saved.tabs.clone_from(&self.tabs);
            self.saved.active = self.active;
        }
        if let Some(profile) = home::profile()
            && self.saved.save(&profile).is_err()
        {
            self.warning = Some("Session non enregistrée. Vérifie le profil local.".into());
        }
    }
}
impl Studio {
    pub(super) fn open_tab_project(&mut self, root: PathBuf, shot: bool) {
        self.persist_scout();
        let context = self
            .session
            .context(&root)
            .filter(|t| t.resolve(&self.home).as_ref() == Some(&root));
        let mode = context.and_then(Tab::view);
        self.stage.navigate(mode);
        self.args.stage = shot || context.map_or_else(|| stage::resume(&root), |_| mode.is_some());
        self.args.project = Some(root);
        self.world = None;
        self.world_root = None;
        self.desk = Desk::start();
        self.at_home = false;
    }
    fn activate_tab(&mut self, i: usize, ctx: &egui::Context) {
        let tab = &self.session.tabs[i];
        let Some(root) = tab.resolve(&self.home) else {
            self.session.warning = Some(format!(
                "{} indisponible · relie la source dans l’accueil.",
                display_name(&tab.root)
            ));
            return;
        };
        let project = tab.project;
        self.session.warning = None;
        if !self.stage.navigate(None) {
            self.session.warning = Some("Termine la modification en cours.".into());
            return;
        }
        self.session.tabs[i].root = root.clone();
        if project {
            self.open_tab_project(root, false);
        } else {
            self.open_map(root, ctx);
            self.at_home = false;
        }
        self.session.active = i;
        self.session.changed = true;
    }
    pub(super) fn restore_tabs(&mut self, ctx: &egui::Context) {
        if !self.session.started {
            self.session.tabs.clone_from(&self.session.saved.tabs);
            self.session.active = self.session.saved.active;
            self.session.started = true;
        }
        let count = self.session.tabs.len();
        if let Some(i) = (0..count)
            .map(|k| (self.session.active + k) % count)
            .find(|&i| self.session.tabs[i].resolve(&self.home).is_some())
        {
            self.activate_tab(i, ctx);
        } else {
            self.home
                .problem("Sources indisponibles. Relie les dossiers depuis l’accueil.");
        }
    }
    fn close_tab(&mut self, i: usize, keep: bool) {
        let current = i == self.session.active;
        if current {
            if !self.stage.navigate(None) {
                return;
            }
            self.persist_scout();
            self.at_home = true;
            self.desk = Desk::start();
            self.world = None;
            self.world_root = None;
        }
        let t = self.session.tabs.remove(i);
        self.session.warning = None;
        if t.project && !keep {
            stage::remember(&t.root, false);
        }
        self.session.saved.tabs.retain(|a| !a.matches(&t));
        self.session.saved.remember(t, keep);
        if i <= self.session.active {
            self.session.active = self.session.active.saturating_sub(1);
        }
        self.session.changed = true;
    }
    fn back(&mut self) {
        let tab = &mut self.session.tabs[self.session.active];
        let view = tab.history[tab.history.len() - 2];
        if self.stage.navigate(view) {
            tab.history.pop();
            self.args.stage = view.is_some() && !self.stage.active();
            stage::remember(&tab.root, view.is_some());
            self.session.changed = true;
        }
    }
    pub(super) fn session_bar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let s = &mut self.session;
        if !s.loaded {
            s.loaded = true;
            if let Some(profile) = home::profile() {
                match Workspace::read(&profile) {
                    Ok(w) => s.saved = w,
                    Err(_) => {
                        s.warning =
                            Some("Session illisible · les projets restent disponibles.".into())
                    }
                }
            }
            self.home.compact = s.saved.compact;
            self.home.last_plan.clone_from(&s.saved.last_plan);
            self.home.alphabetical = s.saved.alphabetical;
        }
        if (self.home.compact, self.home.alphabetical) != (s.saved.compact, s.saved.alphabetical) {
            s.saved.compact = self.home.compact;
            s.saved.alphabetical = self.home.alphabetical;
            s.changed = true;
        }
        let ready = !self.world_loading
            && !self.exporting
            && self.create_at.is_none()
            && !self.desk.switching_blocked()
            && self.args.project.is_none()
            && !self.args.stage;
        if let Some((old, new, id)) = self.home.take_relinked_map() {
            for t in s.tabs.iter_mut().chain(&mut s.saved.tabs) {
                if !t.project && t.root == old && t.id.as_ref() == Some(&id) {
                    t.root.clone_from(&new);
                    s.changed = true;
                }
            }
        }
        if ready
            && !self.at_home
            && self.world.is_some()
            && (!self.stage.active() || self.stage.tab_mode().is_some())
            && let Some(root) = &self.world_root
        {
            let key = if let Some(p) = &self.desk.project {
                let id = s
                    .tabs
                    .iter()
                    .find(|t| t.project && t.root == p.root)
                    .map(|t| t.id.clone())
                    .unwrap_or_else(|| crate::project::identity::load(&p.root).ok().flatten());
                Tab {
                    root: p.root.clone(),
                    id,
                    project: true,
                    history: vec![],
                }
            } else {
                Tab {
                    root: root.clone(),
                    id: self.home.stamp.clone(),
                    project: false,
                    history: vec![],
                }
            };
            if let Some(label) = self.stage.shot_caption() {
                s.saved.last_plan = Some((key.root.clone(), key.id.clone(), label));
                s.was_live = true;
                if ctx.input(|i| i.viewport().close_requested()) {
                    s.changed = true;
                }
            }
            s.track(key, self.stage.tab_mode());
        }
        if s.was_live && !self.stage.active() {
            self.home.last_plan.clone_from(&s.saved.last_plan);
            s.was_live = false;
            s.changed = true;
        }
        self.home.session_count = s.saved.tabs.len();
        let mut switch = None;
        let mut back = false;
        let mut new_tab = false;
        let mut close = None;
        if !s.tabs.is_empty() || s.warning.is_some() {
            egui::Panel::top("session").show(ui, |ui| {
                if let Some(message) = &s.warning
                    && ui.button(message).clicked()
                {
                    s.warning = None;
                }
                ui.add_enabled_ui(ready && self.stage.can_navigate(), |ui| {
                    ui.horizontal(|ui| {
                        back = ui
                            .add_enabled(
                                !self.at_home
                                    && s.tabs.get(s.active).is_some_and(|t| t.history.len() > 1),
                                egui::Button::new(crate::studio::theme::label(
                                    ui.ctx(),
                                    "Retour",
                                    "Back",
                                )),
                            )
                            .on_hover_text("Vue précédente de cet onglet")
                            .clicked();
                        egui::ScrollArea::horizontal()
                            .id_salt("tabs")
                            .max_width((ui.available_width() - 42.).max(40.))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    for (i, t) in s.tabs.iter().enumerate() {
                                        ui.push_id(i, |ui| {
                                            let active = i == s.active && !self.at_home;
                                            let label = format!(
                                                "{} · {}",
                                                if t.project { "Projet" } else { "Carte" },
                                                display_name(&t.root)
                                            );
                                            if ui
                                                .selectable_label(active, label)
                                                .on_hover_text(t.root.display().to_string())
                                                .clicked()
                                                && !active
                                            {
                                                switch = Some(i);
                                            }
                                            if ui
                                                .scope(|ui| {
                                                    ui.visuals_mut()
                                                        .widgets
                                                        .hovered
                                                        .fg_stroke
                                                        .color =
                                                        egui::Color32::from_rgb(255, 104, 104);
                                                    ui.visuals_mut()
                                                        .widgets
                                                        .active
                                                        .fg_stroke
                                                        .color =
                                                        egui::Color32::from_rgb(255, 104, 104);
                                                    ui.small_button("×")
                                                })
                                                .inner
                                                .on_hover_text("Fermer l’onglet")
                                                .clicked()
                                            {
                                                if !t.project {
                                                    close = Some((i, false));
                                                } else if let Some(k) = s.saved.keep {
                                                    close = Some((i, k));
                                                } else {
                                                    s.closing = Some(i);
                                                    s.keep = true;
                                                    s.always = false;
                                                }
                                            }
                                        });
                                    }
                                });
                            });
                        new_tab = ui
                            .add_sized(
                                [28., 23.],
                                egui::Button::selectable(
                                    self.at_home,
                                    egui::RichText::new("+").size(17.).strong(),
                                ),
                            )
                            .on_hover_text(crate::studio::theme::label(
                                ui.ctx(),
                                "Nouvel onglet · ouvrir l’accueil",
                                "New tab · open Home",
                            ))
                            .clicked();
                    });
                });
            });
        }
        if let Some(i) = s.closing {
            let modal = egui::Modal::new(egui::Id::unique("close-tab")).show(&ctx, |ui| {
                ui.heading("Confirmer la fermeture");
                ui.checkbox(&mut s.keep, "Retrouver ces onglets à la réouverture");
                ui.checkbox(&mut s.always, "Mémoriser ce choix");
                ui.weak("Les données du projet sont conservées.");
                if ui.button("Fermer le projet").clicked() {
                    if s.always {
                        s.saved.keep = Some(s.keep);
                    }
                    close = Some((i, s.keep));
                    s.closing = None;
                }
                if ui.button("Annuler").clicked() {
                    s.closing = None;
                }
            });
            if modal.should_close() {
                s.closing = None;
            }
        }
        if let Some((i, k)) = close {
            self.close_tab(i, k);
        } else if let Some(i) = switch {
            self.activate_tab(i, &ctx);
        } else if new_tab && !self.at_home {
            if self.stage.navigate(None) {
                self.return_to_home();
                self.session.warning = None;
                self.session.changed = true;
            } else {
                self.session.warning =
                    Some("Enregistre le plateau avant d’ouvrir un onglet.".into());
            }
        } else if back {
            self.back();
        }
        self.session.persist();
    }
}
