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
const FOLDER_ID: &str = "studio-folder-v1";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Tab {
    root: PathBuf,
    project: bool,
    id: Option<String>,
    history: Vec<Option<Mode>>,
    #[serde(skip)]
    forward: Vec<Option<Mode>>,
}
impl Tab {
    fn folder(&self) -> bool {
        !self.project && self.id.as_deref() == Some(FOLDER_ID)
    }

    fn view(&self) -> Option<Mode> {
        self.history.last().copied().flatten()
    }
    fn visit(&mut self, view: Option<Mode>) {
        if self.history.last() != Some(&view) {
            self.history.push(view);
            self.forward.clear();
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
        if self.folder() {
            super::explorer::Explorer::open_folder(&self.root)
        } else if self.project {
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
                            || t.forward.len() > 32
                            || (!t.project && (t.history != [None] || !t.forward.is_empty()))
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
    pub(super) explorer: super::explorer::Explorer,
    pub(super) folder: Option<PathBuf>,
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
                tab.forward.clone_from(&t.forward);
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
        self.session.folder = None;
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
    pub(super) fn open_tab_folder(&mut self, root: PathBuf) {
        if self.world_loading
            || self.exporting
            || self.create_at.is_some()
            || self.desk.switching_blocked()
        {
            self.home
                .problem("Attends la fin du travail en cours avant d’ouvrir un dossier.");
            return;
        }
        let Some(root) = super::explorer::Explorer::open_folder(&root) else {
            self.home.problem("Dossier inaccessible.");
            return;
        };
        if !self.stage.navigate(None) {
            self.home
                .problem("Enregistre le plateau avant d’ouvrir un dossier.");
            return;
        }
        self.persist_scout();
        self.desk = Desk::start();
        self.world = None;
        self.world_root = None;
        self.args.project = None;
        self.args.stage = false;
        self.at_home = false;
        self.session.folder = Some(root.clone());
        self.session.track(
            Tab {
                root,
                project: false,
                id: Some(FOLDER_ID.into()),
                history: vec![],
                forward: vec![],
            },
            None,
        );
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
        let folder = tab.folder();
        self.session.warning = None;
        if !self.stage.navigate(None) {
            self.session.warning = Some("Termine la modification en cours.".into());
            return;
        }
        self.session.tabs[i].root = root.clone();
        if folder {
            self.open_tab_folder(root);
        } else if project {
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
            self.session.folder = None;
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
    fn move_history(&mut self, forward: bool) {
        let Some(tab) = self.session.tabs.get_mut(self.session.active) else {
            return;
        };
        let view = if forward {
            tab.forward.last().copied()
        } else {
            tab.history.len().checked_sub(2).map(|i| tab.history[i])
        };
        if let Some(view) = view
            && self.stage.navigate(view)
        {
            if forward {
                tab.forward.pop();
                tab.history.push(view);
            } else if let Some(current) = tab.history.pop() {
                tab.forward.push(current);
            }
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
                if !t.project && !t.folder() && t.root == old && t.id.as_ref() == Some(&id) {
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
                    forward: vec![],
                }
            } else {
                Tab {
                    root: root.clone(),
                    id: self.home.stamp.clone(),
                    project: false,
                    history: vec![],
                    forward: vec![],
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
        let mut toggle_explorer = false;
        let mut back = false;
        let mut forward = false;
        let mut search = false;
        let mut new_tab = false;
        let mut close = None;
        if !s.tabs.is_empty() || s.warning.is_some() || self.desk.project.is_some() {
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
                                    && (s.explorer.showing_file()
                                        || s.tabs
                                            .get(s.active)
                                            .is_some_and(|t| t.history.len() > 1)),
                                egui::Button::new("←").min_size(egui::vec2(23., 23.)),
                            )
                            .on_hover_text("Retour")
                            .clicked();
                        forward = ui
                            .add_enabled(
                                !self.at_home
                                    && (s.explorer.can_forward()
                                        || s.tabs
                                            .get(s.active)
                                            .is_some_and(|t| !t.forward.is_empty())),
                                egui::Button::new("→").min_size(egui::vec2(23., 23.)),
                            )
                            .on_hover_text("Vue suivante")
                            .clicked();
                        if !self.at_home && (self.desk.project.is_some() || s.folder.is_some()) {
                            search =
                                super::theme::search_button(ui, "Rechercher un fichier").clicked();
                        }
                        if !self.at_home && self.desk.project.is_some() {
                            toggle_explorer = ui
                                .selectable_label(
                                    s.explorer.visible(),
                                    super::theme::label(ui.ctx(), "Fichiers", "Files"),
                                )
                                .on_hover_text(super::theme::label(
                                    ui.ctx(),
                                    "Explorateur du projet",
                                    "Project explorer",
                                ))
                                .clicked();
                        }
                        egui::ScrollArea::horizontal()
                            .id_salt("tabs")
                            .max_width((ui.available_width() - 42.).max(40.))
                            .auto_shrink([true, true])
                            .show(ui, |ui| {
                                ui.with_layout(
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        for (i, t) in s.tabs.iter().enumerate() {
                                            ui.push_id(i, |ui| {
                                                let active = i == s.active
                                                    && !self.at_home
                                                    && !s.explorer.showing_file();
                                                let label = format!(
                                                    "{} · {}",
                                                    if t.folder() {
                                                        "Dossier"
                                                    } else if t.project {
                                                        "Projet"
                                                    } else {
                                                        "Carte"
                                                    },
                                                    display_name(&t.root)
                                                );
                                                let (select, exit) =
                                                    tab_button(ui, &label, &t.root, active);
                                                if select && !active {
                                                    switch = Some(i);
                                                }
                                                if exit {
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
                                        if !self.at_home {
                                            s.explorer.tabs(ui);
                                        }
                                    },
                                );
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
        if search {
            self.session.explorer.request_search();
        }
        if toggle_explorer {
            self.session.explorer.toggle();
            if self.session.explorer.visible() && ui.available_width() < 920. {
                self.desk.inspector = false;
            }
        }
        if let Some((i, k)) = close {
            self.close_tab(i, k);
        } else if let Some(i) = switch {
            let from_file = self.session.explorer.dismiss();
            if i != self.session.active || !from_file || self.at_home {
                self.activate_tab(i, &ctx);
            }
        } else if new_tab && !self.at_home {
            if self.stage.navigate(None) {
                self.return_to_home();
                self.session.warning = None;
                self.session.changed = true;
            } else {
                self.session.warning =
                    Some("Enregistre le plateau avant d’ouvrir un onglet.".into());
            }
        } else if back && !self.session.explorer.back_to_workspace() {
            self.move_history(false);
        } else if forward && !self.session.explorer.forward_to_file() {
            self.move_history(true);
        }
        self.session.persist();
    }
}

pub(super) fn tab_button(ui: &mut egui::Ui, name: &str, path: &Path, active: bool) -> (bool, bool) {
    let fill = if active {
        ui.visuals().selection.bg_fill
    } else {
        ui.visuals().widgets.inactive.bg_fill
    };
    let frame = egui::Frame::new()
        .fill(fill)
        .corner_radius(3.)
        .inner_margin(egui::Margin::symmetric(3, 1));
    frame
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 1.;
            let text = egui::WidgetText::from(name);
            let width = text
                .clone()
                .into_galley(
                    ui,
                    Some(egui::TextWrapMode::Extend),
                    f32::INFINITY,
                    egui::TextStyle::Button,
                )
                .size()
                .x;
            let width = (width + 13.).clamp(38., 173.);
            let select = ui
                .add_sized(
                    [width, 23.],
                    egui::Button::new(text).frame(false).truncate(),
                )
                .on_hover_text(format!("{name}\n{}", path.display()))
                .clicked();
            let close = super::theme::destructive(
                ui,
                egui::Button::new("×")
                    .frame(false)
                    .min_size(egui::vec2(23., 23.)),
            )
            .on_hover_text(super::theme::label(
                ui.ctx(),
                "Fermer l’onglet",
                "Close tab",
            ))
            .clicked();
            (select, close)
        })
        .inner
}
