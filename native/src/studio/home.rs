//! Project landing page. Opening a project is an explicit desktop action.
mod actions;
mod cards;
pub(super) mod catalog;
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
use catalog::{Catalog, Entry};
pub(crate) use catalog::{profile, profile_override};
use covers::Covers;
use eframe::egui::{self, RichText, Ui};
use rfd::FileDialog;
use std::{
    collections::HashMap,
    path::PathBuf,
    time::{Duration, Instant},
};

pub(crate) enum Action {
    Session,
    Shot(PathBuf),
    Open(PathBuf),
    Create,
    World,
    Worlds,
    Folder,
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
    focus_search: bool,
    pub(super) stamp: Option<String>,
    pub(super) session_count: usize,
    pub(super) compact: bool,
    pub(super) alphabetical: bool,
    help: bool,
    world_query: String,
    pub(super) create_from: Option<PathBuf>,
    demos: Vec<Entry>,
    shots: HashMap<PathBuf, String>,
    pub(super) last_plan: Option<(PathBuf, Option<String>, String)>,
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
    pub(super) fn take_relinked_map(&mut self) -> Option<(PathBuf, PathBuf, String)> {
        self.worlds.moved.take()
    }
    pub(super) fn resolve_project(
        &self,
        root: &std::path::Path,
        id: &Option<String>,
    ) -> Option<PathBuf> {
        let e = self
            .book
            .entries
            .iter()
            .find(|e| e.project_id == *id && (id.is_some() || e.root == root))?;
        (e.available() && catalog::binding(&e.root).is_ok_and(|b| b.world.is_dir()))
            .then(|| e.root.clone())
    }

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
                if opened
                    && !conflict
                    && let Some(f) = &state.draft
                    && let Some(e) = self.book.entries.iter().find(|e| e.root == project.root)
                {
                    self.covers.prepare(e, project, f);
                }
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
            // The first eligible production owns the shortcut. Never read every shot registry per frame.
            self.shots.clear();
            if let Some((root, id, caption)) = &self.last_plan
                && caption.len() <= 1024
                && let Some(path) = self.resolve_project(root, id)
                && entries.iter().any(|e| e.root == path && !e.archived)
            {
                self.shots.insert(path, caption.clone());
            }
            let mut candidates = entries
                .iter()
                .filter(|e| {
                    !e.archived && e.opened > 0 && self.availability.get(&e.root) == Some(&true)
                })
                .collect::<Vec<_>>();
            candidates.sort_by_key(|e| std::cmp::Reverse(e.opened));
            for e in candidates {
                if !self.shots.is_empty() {
                    break;
                }
                if catalog::binding(&e.root).is_ok_and(|b| b.world.is_dir())
                    && let Ok(s) =
                        catalog::read_json::<State>(&e.root.join("locations.json"), 8 * 1024 * 1024)
                    && let Some(f) = s.draft
                {
                    self.shots.insert(
                        e.root.clone(),
                        format!("{} / {}", f.slate.scene, f.slate.shot),
                    );
                    break;
                }
            }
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
            .add(
                egui::Button::new(crate::studio::theme::label(
                    ui.ctx(),
                    "Créer un projet…",
                    "Create project…",
                ))
                .fill(ui.visuals().selection.bg_fill),
            )
            .clicked()
        {
            action = Some(Action::Create);
        }
        if ui
            .button(crate::studio::theme::label(
                ui.ctx(),
                "Ouvrir un projet…",
                "Open project…",
            ))
            .clicked()
            && let Some(root) = FileDialog::new()
                .set_title("Dossier d’un projet Animatic Studio")
                .pick_folder()
        {
            action = canonical(&root)
                .ok()
                .and_then(|path| self.choose(path, None));
        }
        if ui
            .button(crate::studio::theme::label(
                ui.ctx(),
                "Ouvrir un monde…",
                "Open world…",
            ))
            .clicked()
        {
            action = Some(Action::World);
        }
        if ui
            .button(crate::studio::theme::label(
                ui.ctx(),
                "Bibliothèque de mondes",
                "World library",
            ))
            .clicked()
        {
            action = Some(Action::Worlds);
        }

        if ui
            .button(crate::studio::theme::label(
                ui.ctx(),
                "Ouvrir un dossier…",
                "Open folder…",
            ))
            .clicked()
        {
            action = Some(Action::Folder);
        }
        if super::theme::search_button(ui, "Rechercher un projet").clicked() {
            self.focus_search = true;
        }
        ui.separator();
        ui.menu_button(
            crate::studio::theme::label(ui.ctx(), "Affichage", "View"),
            |ui| {
                ui.checkbox(
                    &mut self.compact,
                    crate::studio::theme::label(
                        ui.ctx(),
                        "Vignettes compactes",
                        "Compact thumbnails",
                    ),
                );
                ui.checkbox(
                    &mut self.alphabetical,
                    crate::studio::theme::label(ui.ctx(), "Ordre alphabétique", "Sort by name"),
                );
            },
        );
        action
    }

    pub(super) fn help_button(&mut self, ui: &mut Ui, align_right: bool) {
        let title = crate::studio::theme::label(ui.ctx(), "Premiers pas", "Getting started");
        let remaining = ui.available_rect_before_wrap().width();
        if align_right && remaining >= 165. {
            let width = ui.fonts_mut(|f| {
                f.layout_no_wrap(
                    title.into(),
                    egui::TextStyle::Body.resolve(ui.style()),
                    ui.visuals().hyperlink_color,
                )
                .size()
                .x
            });
            ui.add_space((remaining - width - 18.).max(0.));
        }
        self.help |= ui.link(title).clicked();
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
            .filter(|e| {
                !e.archived
                    && e.opened > 0
                    && self.availability.get(&e.root) == Some(&true)
                    && self.shots.contains_key(&e.root)
            })
            .max_by_key(|e| e.opened);
        ui.add_space(8.);
        let count = usize::from(featured.is_some())
            + usize::from(self.worlds.latest().is_some())
            + usize::from(self.session_count > 0);
        if count > 0 {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.x = 12.;
                let ctx = ui.ctx().clone();
                ui.columns(count, |cols| {
                    let mut panels = cols.iter_mut();
                    if let Some(e) = featured {
                        let picked = self.feature(panels.next().unwrap(), e);
                        action = if matches!(picked, CardAction::Open) {
                            Some(Action::Shot(e.root.clone()))
                        } else {
                            self.handle(&ctx, e, picked)
                        };
                    }
                    if let Some(path) = self.worlds.latest() {
                        let detail = self.worlds.views.get(path).map_or("Carte Java", |view| {
                            match view.dimension.as_str() {
                                "minecraft:overworld" => "Surface",
                                "minecraft:the_nether" => "Nether",
                                "minecraft:the_end" => "End",
                                other => other,
                            }
                        });
                        if cards::shortcut(
                            panels.next().unwrap(),
                            crate::studio::theme::label(&ctx, "Dernière carte", "Last map"),
                            &crate::display_name(path),
                            detail,
                            featured.is_none(),
                        )
                        .clicked()
                        {
                            action = Some(Action::ResumeWorld(path.to_owned()));
                        }
                    }
                    if self.session_count > 0 {
                        let title = if self.session_count == 1 {
                            crate::studio::theme::label(&ctx, "1 onglet", "1 tab").to_owned()
                        } else {
                            format!(
                                "{} {}",
                                self.session_count,
                                super::theme::label(&ctx, "onglets", "tabs")
                            )
                        };
                        if cards::shortcut(
                            panels.next().unwrap(),
                            crate::studio::theme::label(
                                &ctx,
                                "Reprendre la session",
                                "Resume session",
                            ),
                            &title,
                            crate::studio::theme::label(&ctx, "Espace de travail", "Workspace"),
                            false,
                        )
                        .clicked()
                        {
                            action = Some(Action::Session);
                        }
                    }
                });
            });
            ui.add_space(8.);
        }
        if self.help {
            egui::Window::new("Premiers pas").open(&mut self.help).show(ui.ctx(),|ui|{
                ui.set_max_width(360.);
                ui.strong("Explorer un monde");
                ui.label("Ouvre une sauvegarde Java fermée. Trace un rectangle avec le bouton gauche, puis clique sur Plateau 3D pour créer ton projet.");
                ui.strong("Reprendre un plan");
                ui.label("Ouvre un projet pour retrouver son espace de travail. Dernière carte reprend le repérage indépendant.");
                ui.strong("Retrouver les autres onglets");
                ui.label("Reprendre la session rouvre les cartes et projets. Retour parcourt les vues sans annuler les modifications.");
            });
        }
        let mut scroll = egui::ScrollArea::vertical().id_salt("projects-home");
        if std::mem::take(&mut self.reveal_world) {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        scroll.show(ui, |ui| {
            if let Some(message) = &self.notice {
                ui.colored_label(WARN, message);
            }
            ui.add_space(8.);
            let mut world_focus = false;
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(crate::studio::theme::label(ui.ctx(), "Mondes", "Worlds"))
                        .size(21.)
                        .strong(),
                );
                let search = ui.add(
                    egui::TextEdit::singleline(&mut self.world_query)
                        .desired_width(200.)
                        .char_limit(90)
                        .hint_text(crate::studio::theme::label(
                            ui.ctx(),
                            "Rechercher un monde",
                            "Search worlds",
                        )),
                );
                world_focus = search.has_focus() || search.lost_focus();
                if (world_focus
                    && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)))
                    || (!self.world_query.is_empty() && ui.small_button("Effacer").clicked())
                {
                    self.world_query.clear();
                }
            });
            if !self.worlds.show(
                ui,
                self.profile.as_deref(),
                &self.world_query.trim().to_lowercase(),
                self.alphabetical,
                &mut action,
            ) {
                ui.weak(if self.world_query.is_empty() {
                    "Ouvre un monde Java pour commencer le repérage."
                } else {
                    "Aucun monde correspondant."
                });
            }
            ui.add_space(10.);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(crate::studio::theme::label(ui.ctx(), "Projets", "Projects"))
                        .size(21.)
                        .strong(),
                );
                ui.add_space(8.);
                ui.selectable_value(
                    &mut self.filter,
                    Filter::All,
                    crate::studio::theme::label(ui.ctx(), "Tous", "All"),
                );
                ui.selectable_value(
                    &mut self.filter,
                    Filter::Recent,
                    crate::studio::theme::label(ui.ctx(), "Récents", "Recent"),
                );
                ui.selectable_value(
                    &mut self.filter,
                    Filter::Pinned,
                    crate::studio::theme::label(ui.ctx(), "Épinglés", "Pinned"),
                );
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
                        .hint_text(crate::studio::theme::label(
                            ui.ctx(),
                            "Rechercher un projet · Ctrl+F",
                            "Search projects · Ctrl+F",
                        )),
                );
                if std::mem::take(&mut self.focus_search)
                    || browsing
                        && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F))
                {
                    search.request_focus();
                    self.cursor = None;
                }
                if !self.query.is_empty() && ui.small_button("Effacer").clicked() {
                    self.query.clear();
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
            if self.alphabetical {
                visible.sort_by_key(|e| e.title.to_lowercase());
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
            let unit = if self.compact { 168. } else { 230. };
            let columns = ((available + gap) / unit).floor().clamp(1., 6.) as usize;
            let width =
                ((available - gap * (columns.saturating_sub(1)) as f32) / columns as f32).min(350.);
            let mut scroll = false;
            if browsing && !world_focus {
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
                ui.horizontal_top(|ui| {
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
