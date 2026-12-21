//! Project landing page. Opening a project is an explicit desktop action.
mod actions;
mod cards;
mod catalog;
mod covers;
mod details;
mod duplicate;
pub(super) mod resume;
pub(super) mod worlds;

use crate::{
    WARN,
    project::{Project, State, canonical},
};
use cards::CardAction;
pub(crate) use catalog::profile;
use catalog::{Catalog, Entry};
use covers::Covers;
use eframe::egui::{self, RichText, Ui};
use rfd::FileDialog;
use std::{
    collections::HashMap,
    path::PathBuf,
    time::{Duration, Instant},
};

pub(crate) enum Action {
    Open(PathBuf),
    Create,
    World,
    Worlds,
    ResumeWorld(PathBuf),
    ProjectFrom(PathBuf),
}

#[derive(Default, PartialEq, Eq)]
enum Filter {
    #[default]
    All,
    Recent,
    Pinned,
    Archived,
}

#[derive(Default)]
pub(crate) struct Home {
    profile: Option<PathBuf>,
    book: Catalog,
    worlds: worlds::Shelf,
    reveal_world: bool,
    stamp: Option<String>,
    pub(super) create_from: Option<PathBuf>,
    demos: Vec<Entry>,
    availability: HashMap<PathBuf, bool>,
    next_check: Option<Instant>,
    loaded: bool,
    covers: Covers,
    filter: Filter,
    query: String,
    cursor: Option<PathBuf>,
    relocate: Option<(Entry, PathBuf)>,
    details: Option<details::Details>,
    duplicate: Option<duplicate::Dialog>,
    identity: Option<(Entry, Option<Entry>)>,
    notice: Option<String>,
    pending: Option<actions::Pending>,
}

impl Home {
    fn init(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        self.profile = profile();
        if let Some(profile) = &self.profile {
            self.worlds.reload(profile);
            match Catalog::read(profile) {
                Ok(book) => self.book = book,
                Err(_) => {
                    self.notice =
                        Some("Le catalogue local est illisible. Ouvre un dossier de projet.".into())
                }
            }
        }
        self.demos = catalog::demos();
    }

    fn edit(&mut self, update: impl Fn(&mut Catalog)) {
        if let Some(profile) = &self.profile {
            match Catalog::edit(profile, &update) {
                Ok(book) => {
                    self.book = book;
                    self.notice = None;
                    return;
                }
                Err(error) => {
                    self.notice = Some(format!("Catalogue conservé pour cette fenêtre · {error}"));
                }
            }
        }
        update(&mut self.book);
    }

    pub(crate) fn remember(&mut self, project: &Project, state: &State, opened: bool) {
        self.init();
        let mut fallback = Entry::from_state(
            project.root.clone(),
            project.binding.world_id.clone(),
            state,
            catalog::clock(),
        );
        if let Some(demo) = self.demos.iter().find(|e| e.root == project.root) {
            fallback.title.clone_from(&demo.title);
        }
        let relocated = self
            .relocate
            .take()
            .filter(|(_, chosen)| *chosen == project.root)
            .map(|(old, _)| old);
        if !fallback.available() {
            self.notice = Some("Identité du projet indisponible.".into());
            return;
        }
        let mut conflict = false;
        let Some(profile) = &self.profile else { return };
        match Catalog::edit(profile, |book| {
            conflict = !book.register(fallback, relocated.as_ref(), opened);
        }) {
            Ok(book) => {
                self.book = book;
                self.notice=conflict.then(|| "Carte inchangée · identité ou dossier déjà utilisé. Rouvre depuis la bibliothèque.".into());
            }
            Err(error) => self.notice = Some(format!("Bibliothèque non actualisée · {error}")),
        }
        self.next_check = None;
    }

    fn entries(&mut self) -> Vec<Entry> {
        let mut entries = self.book.entries.clone();
        let demos = self.demos.iter().filter(|demo| {
            !self.book.hidden_demos.contains(&demo.root)
                && !self.book.entries.iter().any(|e| e.root == demo.root)
        });
        entries.extend(demos.cloned());
        let now = Instant::now();
        if self.next_check.is_none_or(|next| next <= now) {
            self.availability = entries
                .iter()
                .map(|e| (e.root.clone(), e.available()))
                .collect();
            self.next_check = Some(now + Duration::from_secs(3));
        }
        entries.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then(b.opened.cmp(&a.opened))
                .then(a.title.cmp(&b.title))
        });
        entries
    }

    fn open(&mut self, entry: &Entry) -> Option<Action> {
        if entry.available() {
            return Some(Action::Open(entry.root.clone()));
        }
        let folder = FileDialog::new()
            .set_title("Localiser le dossier de ce projet")
            .pick_folder()?;
        let root = canonical(&folder).ok()?;
        self.choose(root, Some(entry))
    }

    fn choose(&mut self, root: PathBuf, old: Option<&Entry>) -> Option<Action> {
        let Ok(binding) = catalog::binding(&root) else {
            self.notice = Some("Ce dossier ne contient pas de projet.".into());
            return None;
        };
        let Ok(id) = crate::project::identity::load(&root) else {
            self.notice = Some("Identité illisible. Aucun changement.".into());
            return None;
        };
        let candidate = Entry {
            root: root.clone(),
            world_id: binding.world_id,
            project_id: id,
            title: crate::display_name(&root),
            subtitle: String::new(),
            opened: 0,
            image: None,
            pinned: false,
            archived: false,
        };
        if let Some(old) = old
            && !old.matches_move(&candidate)
        {
            self.notice=Some("Identité absente ou différente. Pour un ancien projet, utilise Ouvrir un projet… puis Identité du projet…".into());
            return None;
        }
        if let Some(entry) = self.book.entries.iter().find(|e| e.root == root)
            && (old.is_some() || !entry.available())
        {
            self.notice = Some("Dossier déjà enregistré. Vérifie sa carte.".into());
            return None;
        }
        if let Some(source) = old.or_else(|| {
            self.book
                .entries
                .iter()
                .find(|e| e.root != root && e.matches_move(&candidate))
        }) {
            self.identity = Some((candidate, Some(source.clone())));
            return None;
        }
        Some(Action::Open(root))
    }

    pub(super) fn toolbar(&mut self, ui: &mut Ui) -> Option<Action> {
        self.init();
        let mut action = None;
        if ui
            .add(egui::Button::new("Créer un projet…").fill(ui.visuals().selection.bg_fill))
            .clicked()
        {
            action = Some(Action::Create);
        }
        if ui.button("Ouvrir un projet…").clicked()
            && let Some(root) = FileDialog::new()
                .set_title("Dossier d’un projet Animatic Studio")
                .pick_folder()
        {
            action = canonical(&root)
                .ok()
                .and_then(|path| self.choose(path, None));
        }
        if ui.button("Ouvrir un monde…").clicked() {
            action = Some(Action::World);
        }
        if ui.button("Bibliothèque de mondes").clicked() {
            action = Some(Action::Worlds);
        }

        action
    }

    pub(crate) fn show(&mut self, ui: &mut Ui) -> Option<Action> {
        self.init();
        let browsing = !super::theme::settings_open(ui.ctx())
            && self.pending.is_none()
            && self.identity.is_none()
            && self.details.is_none()
            && self.duplicate.is_none()
            && !egui::Popup::is_any_open(ui.ctx());
        if browsing && let Some(profile) = &self.profile {
            ui.ctx().request_repaint_after(Duration::from_secs(3));
            if self.next_check.is_none_or(|t| t <= Instant::now())
                && let Ok(book) = Catalog::read(profile)
            {
                if self.book.entries != book.entries {
                    self.covers = Default::default();
                }
                self.book = book;
                self.worlds.reload(profile);
            }
        }
        self.covers.pump(ui.ctx());
        let mut action = None;
        let entries = self.entries();
        let featured = entries
            .iter()
            .filter(|e| !e.archived && self.availability.get(&e.root) == Some(&true))
            .max_by_key(|e| e.opened);
        ui.add_space(6.);
        let mut scroll = egui::ScrollArea::vertical().id_salt("projects-home");
        if std::mem::take(&mut self.reveal_world) {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        scroll.show(ui, |ui| {
            ui.label(RichText::new("Bibliothèque de projets").size(21.).strong());

            if let Some(message) = &self.notice {
                ui.colored_label(WARN, message);
            }

            let any_world = self.filter != Filter::Archived
                && self.worlds.show(
                    ui,
                    self.profile.as_deref(),
                    &self.query.trim().to_lowercase(),
                    self.filter == Filter::Pinned,
                    &mut action,
                );
            ui.add_space(10.);
            if let Some(e) = featured
                && ui.available_width() >= 640.
                && ui.ctx().content_rect().height() >= 590.
                && self.query.trim().is_empty()
                && self.filter == Filter::All
            {
                let picked = ui
                    .push_id(("featured", &e.root), |ui| self.feature(ui, e))
                    .inner;
                action = self.handle(ui.ctx(), e, picked).or(action.take());
                ui.add_space(18.);
            }

            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.filter, Filter::All, "Tous");
                ui.selectable_value(&mut self.filter, Filter::Recent, "Récents");
                ui.selectable_value(&mut self.filter, Filter::Pinned, "Épinglés");
                if entries.iter().any(|e| e.archived) || self.filter == Filter::Archived {
                    ui.selectable_value(&mut self.filter, Filter::Archived, "Archives");
                }
                if !self.book.hidden_demos.is_empty() && ui.button("Réafficher les démos").clicked()
                {
                    self.edit(|book| book.hidden_demos.clear());
                    self.next_check = None;
                }
                ui.separator();
                let search = ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                        .desired_width(234.)
                        .char_limit(90)
                        .hint_text("Rechercher · Ctrl+F"),
                );
                if browsing
                    && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F))
                {
                    search.request_focus();
                    self.cursor = None;
                }
                if search.changed() {
                    self.cursor = None;
                }
                if browsing
                    && (search.has_focus() || search.lost_focus())
                    && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
                {
                    self.query.clear();
                    self.cursor = None;
                    search.surrender_focus();
                }
                search.on_hover_text("Flèches · Entrée ouvrir · F2 renommer · F4 détails");
            });
            ui.separator();
            let query = self.query.trim().to_lowercase();
            let mut visible: Vec<_> = entries
                .iter()
                .filter(|e| e.archived == (self.filter == Filter::Archived))
                .filter(|e| match self.filter {
                    Filter::Archived => true,
                    Filter::All => true,
                    Filter::Pinned => e.pinned,
                    Filter::Recent => e.opened != 0,
                })
                .filter(|e| {
                    e.title.to_lowercase().contains(&query)
                        || e.subtitle.to_lowercase().contains(&query)
                })
                .collect();
            if self.filter == Filter::Recent {
                visible.sort_by_key(|e| std::cmp::Reverse(e.opened));
                visible.truncate(12);
            }
            if any_world && visible.is_empty() {
                return;
            }
            if visible.is_empty() {
                ui.add_space(16.);
                ui.weak(match (entries.is_empty(), self.filter == Filter::Pinned) {
                    (true, _) => "Ouvre ou crée un projet pour le retrouver ici.",
                    (_, true) if query.is_empty() => {
                        "Épingle un projet pour le garder sous la main."
                    }
                    _ => "Aucun projet correspondant.",
                });
                return;
            }

            let gap = 12.;
            let available = ui.available_width();
            let columns = ((available + gap) / 230.).floor().clamp(1., 4.) as usize;
            let width =
                ((available - gap * (columns.saturating_sub(1)) as f32) / columns as f32).min(350.);
            let mut scroll = false;
            if browsing {
                let ctx = ui.ctx();
                let active = ctx.memory(|m| m.focused()).is_none();
                let key = |k| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
                let mut at = visible
                    .iter()
                    .position(|e| Some(&e.root) == self.cursor.as_ref());
                use egui::Key;
                if active || ctx.egui_wants_keyboard_input() {
                    let shift = if key(Key::ArrowDown) {
                        columns as isize
                    } else if key(Key::ArrowUp) {
                        -(columns as isize)
                    } else if active && key(Key::ArrowRight) {
                        1
                    } else if active && key(Key::ArrowLeft) {
                        -1
                    } else {
                        0
                    };
                    if shift != 0 {
                        ctx.memory_mut(|m| m.stop_text_input());
                        at =
                            Some(at.map_or(0, |i| {
                                i.saturating_add_signed(shift).min(visible.len() - 1)
                            }));
                        self.cursor = at.map(|i| visible[i].root.clone());
                        scroll = true;
                    }
                }
                if active && let Some(i) = at {
                    let op = if key(Key::F2) {
                        CardAction::Rename
                    } else if key(Key::F4) {
                        CardAction::Details
                    } else if key(Key::Enter) {
                        CardAction::Open
                    } else {
                        CardAction::None
                    };
                    action = self.handle(ctx, visible[i], op).or(action.take());
                }
            }
            for row in visible.chunks(columns) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for e in row {
                        let found = self.availability.get(&e.root) == Some(&true);
                        let selected = self.cursor.as_ref() == Some(&e.root);
                        let picked = self.card(ui, e, width, found);
                        if selected && scroll {
                            ui.scroll_to_cursor(Some(egui::Align::Max));
                        }
                        if !matches!(picked, CardAction::None) {
                            self.cursor = Some(e.root.clone());
                        }
                        action = self.handle(ui.ctx(), e, picked).or(action.take());
                    }
                });
                ui.add_space(8.);
            }
        });
        self.dialog(ui.ctx());
        if let Some(dialog) = &mut self.duplicate
            && let Some(result) = dialog.show(ui.ctx())
        {
            self.duplicate = None;
            if let Some(root) = result {
                action = Some(Action::Open(root));
            }
        }
        if self.details.as_mut().is_some_and(|d| d.show(ui.ctx())) {
            self.details = None;
            self.covers = Default::default();
        }
        action = self.identity_dialog(ui.ctx()).or(action);
        action
    }
}
