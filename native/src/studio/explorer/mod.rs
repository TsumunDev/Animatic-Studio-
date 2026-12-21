mod document;
mod process;
mod repository;
mod source;
mod storage;
mod ui;
mod video;

use super::theme::label;
use crate::stage::ResourceAudio;
use eframe::egui;
use serde::{Deserialize, Serialize};
use source::{Listing, Preview};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Component, Path, PathBuf},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use storage::{Preferences, ProjectFiles};

const MAX_TABS: usize = 12;
const MAX_DIRS: usize = 48;
const MAX_ROWS: usize = 8192;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileKey {
    root: PathBuf,
    path: PathBuf,
}

impl FileKey {
    fn full(&self) -> PathBuf {
        self.root.join(&self.path)
    }
}

fn relative(p: &Path) -> bool {
    !p.as_os_str().is_empty()
        && p.components().count() <= 32
        && p.components().all(|c| matches!(c, Component::Normal(_)))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Preview,
    File(usize),
}

type Task<T> = Option<(PathBuf, JoinHandle<Result<T, String>>)>;

#[derive(Default)]
pub(super) struct Explorer {
    ready: bool,
    pub(super) standalone: bool,
    search: Option<String>,
    focus_search: bool,
    last_file: Option<Tab>,
    doc_back: Vec<document::Place>,
    doc_forward: Vec<document::Place>,
    doc_anchor: Option<String>,
    current_anchor: String,
    prefs: Preferences,
    project: Option<PathBuf>,
    root: PathBuf,
    expanded: BTreeSet<PathBuf>,
    cache: BTreeMap<PathBuf, Result<Listing, String>>,
    listing: Task<Listing>,
    files: Vec<FileKey>,
    preview: Option<FileKey>,
    active: Option<Tab>,
    decoding: Option<(FileKey, JoinHandle<Result<Preview, String>>)>,
    displayed: Option<(FileKey, Result<Preview, String>)>,
    texture: Option<egui::TextureHandle>,
    audio: ResourceAudio,
    video: video::Player,
    repository: Option<(PathBuf, Option<repository::Repository>)>,
    git_scan: Option<(PathBuf, JoinHandle<Option<repository::Repository>>)>,
    due: Option<Instant>,
    message: Option<String>,
    filter: usize,
}

impl Explorer {
    pub(super) fn project(&mut self, project: Option<&Path>, ctx: &egui::Context) {
        self.save(ctx, project != self.project.as_deref());
        if self.project.as_deref() == project {
            return;
        }
        if !self.ready {
            self.prefs = Preferences::load().unwrap_or_default();
            if self.prefs.width < 175. {
                self.prefs.width = 243.;
            }
            self.ready = true;
        }
        self.project = project.map(Path::to_owned);
        self.last_file = None;
        self.clear_document_history();
        self.search = None;
        let saved = project.and_then(|path| self.prefs.projects.iter().find(|p| p.project == path));
        self.root = saved
            .map(|p| p.root.clone())
            .or_else(|| self.project.clone())
            .unwrap_or_default();
        self.expanded = saved.map_or_else(BTreeSet::new, |p| p.expanded.iter().cloned().collect());
        self.files = saved.map_or_else(Vec::new, |p| p.tabs.clone());
        self.preview = None;
        self.cache.clear();
        self.select(None);
    }

    fn record(&self) -> Option<ProjectFiles> {
        Some(ProjectFiles {
            project: self.project.clone()?,
            root: self.root.clone(),
            expanded: self.expanded.iter().cloned().collect(),
            tabs: self.files.clone(),
        })
    }

    fn changed(&mut self) {
        self.due = Some(Instant::now() + Duration::from_millis(450));
    }

    fn save(&mut self, ctx: &egui::Context, force: bool) {
        if let Some(at) = self.due {
            let time = at.saturating_duration_since(Instant::now());
            if force || time.is_zero() || ctx.input(|i| i.viewport().close_requested()) {
                self.due = None;
                if let Some(record) = self.record()
                    && self.prefs.save(record).is_err()
                {
                    self.message = Some("Préférences de l’explorateur non enregistrées.".into());
                }
            } else {
                ctx.request_repaint_after(time);
            }
        }
    }

    pub(super) fn visible(&self) -> bool {
        self.project.is_some() && (self.prefs.visible || self.standalone)
    }

    pub(super) fn request_search(&mut self) {
        if self.project.is_some() {
            if !self.visible() {
                self.toggle();
            }
            self.search.get_or_insert_with(String::new);
            self.focus_search = true;
        }
    }

    fn clear_document_history(&mut self) {
        self.doc_back.clear();
        self.doc_forward.clear();
    }

    fn document_location(&self) -> Option<document::Place> {
        Some(document::Place {
            key: self.key()?.clone(),
            anchor: self.current_anchor.clone(),
        })
    }

    fn visit_document(&mut self, place: document::Place) {
        if self.key() != Some(&place.key) {
            self.open(place.key, false);
        }
        self.current_anchor.clone_from(&place.anchor);
        self.doc_anchor = Some(place.anchor);
    }

    fn follow_document_link(&mut self, place: document::Place) {
        if let Some(from) = self.document_location().filter(|from| from != &place) {
            if self.doc_back.len() == 32 {
                self.doc_back.remove(0);
            }
            self.doc_back.push(from);
            self.doc_forward.clear();
        }
        self.visit_document(place);
    }

    pub(super) fn back_to_workspace(&mut self) -> bool {
        if let Some(place) = self.doc_back.pop() {
            if let Some(from) = self.document_location() {
                self.doc_forward.push(from);
            }
            self.visit_document(place);
            return true;
        }
        self.last_file = self.active;
        self.dismiss()
    }

    pub(super) fn can_forward(&self) -> bool {
        !self.doc_forward.is_empty() || self.active.is_none() && self.last_file.is_some()
    }

    pub(super) fn forward_to_file(&mut self) -> bool {
        if let Some(place) = self.doc_forward.pop() {
            if let Some(from) = self.document_location() {
                self.doc_back.push(from);
            }
            self.visit_document(place);
            return true;
        }
        if self.active.is_none()
            && let Some(target) = self.last_file.take()
        {
            self.select(Some(target));
            return true;
        }
        false
    }

    pub(super) fn toggle(&mut self) {
        self.prefs.visible = !self.prefs.visible;
        self.changed();
    }

    pub(super) fn showing_file(&self) -> bool {
        self.active.is_some()
    }

    pub(super) fn dismiss(&mut self) -> bool {
        let had_file = self.showing_file();
        self.select(None);
        had_file
    }

    fn key(&self) -> Option<&FileKey> {
        match self.active? {
            Tab::Preview => self.preview.as_ref(),
            Tab::File(i) => self.files.get(i),
        }
    }

    fn select(&mut self, tab: Option<Tab>) {
        self.active = tab;
        self.doc_anchor = None;
        self.current_anchor.clear();
        self.displayed = None;
        self.texture = None;
        self.audio.stop();
        self.video = video::Player::default();
        self.message = None;
    }

    fn open(&mut self, key: FileKey, pin: bool) {
        self.last_file = None;
        if let Some(i) = self.files.iter().position(|f| f == &key) {
            self.select(Some(Tab::File(i)));
        } else if pin {
            if self.files.len() >= MAX_TABS {
                self.message = Some("Ferme un onglet de fichier pour en ouvrir un autre.".into());
                return;
            }
            if self.preview.as_ref() == Some(&key) {
                self.preview = None;
            }
            self.files.push(key);
            self.select(Some(Tab::File(self.files.len() - 1)));
            self.changed();
        } else {
            self.preview = Some(key);
            self.select(Some(Tab::Preview));
        }
    }

    fn close(&mut self, tab: Tab) {
        self.last_file = None;
        self.clear_document_history();
        if self.active == Some(tab) {
            self.dismiss();
        }
        match tab {
            Tab::Preview => self.preview = None,
            Tab::File(i) => {
                self.files.remove(i);
                if let Some(Tab::File(current)) = self.active
                    && current > i
                {
                    self.active = Some(Tab::File(current - 1));
                }
                self.changed();
            }
        }
    }

    pub(super) fn tabs(&mut self, ui: &mut egui::Ui) {
        let mut switch = None;
        let mut close = None;
        for (tab, key) in self
            .files
            .iter()
            .enumerate()
            .map(|(i, f)| (Tab::File(i), f))
            .chain(self.preview.iter().map(|f| (Tab::Preview, f)))
        {
            let preview = tab == Tab::Preview;
            let name = crate::display_name(&key.path);
            let name = if preview {
                format!("{} · {name}", label(ui.ctx(), "Aperçu", "Preview"))
            } else {
                name
            };
            let (select, exit) =
                super::session::tab_button(ui, &name, &key.full(), self.active == Some(tab));
            if select {
                switch = Some(tab);
            }
            if exit {
                close = Some(tab);
            }
        }
        if let Some(tab) = close {
            self.close(tab);
        } else if let Some(tab) = switch
            && self.active != Some(tab)
        {
            self.clear_document_history();
            self.select(Some(tab));
        }
    }

    pub(super) fn repository_caption(&self) -> Option<String> {
        self.repository
            .as_ref()?
            .1
            .as_ref()
            .map(repository::Repository::caption)
    }

    pub(super) fn open_folder(path: &Path) -> Option<PathBuf> {
        let path = crate::project::canonical(path).ok()?;
        source::directory(&path).ok()?;
        Some(path)
    }

    fn git(&mut self, ctx: &egui::Context) {
        if self
            .git_scan
            .as_ref()
            .is_some_and(|(_, job)| job.is_finished())
        {
            let (path, job) = self.git_scan.take().unwrap();
            if path == self.root {
                self.repository = Some((path, job.join().ok().flatten()));
            }
        }
        if !self.root.as_os_str().is_empty()
            && self.git_scan.is_none()
            && self
                .repository
                .as_ref()
                .is_none_or(|(path, _)| path != &self.root)
        {
            let path = self.root.clone();
            let folder = path.clone();
            self.git_scan = Some((
                path,
                thread::spawn(move || repository::Repository::read(&folder)),
            ));
        }
        if self.git_scan.is_some() {
            ctx.request_repaint_after(Duration::from_millis(45));
        }
    }

    fn pump(&mut self, ctx: &egui::Context) {
        self.git(ctx);
        if self
            .listing
            .as_ref()
            .is_some_and(|(_, job)| job.is_finished())
        {
            let (path, job) = self.listing.take().unwrap();
            if path.starts_with(&self.root) {
                self.cache.insert(
                    path,
                    job.join()
                        .unwrap_or_else(|_| Err("Dossier illisible.".into())),
                );
            }
        }
        if self
            .decoding
            .as_ref()
            .is_some_and(|(_, job)| job.is_finished())
        {
            let (key, job) = self.decoding.take().unwrap();
            if Some(&key) == self.key() {
                self.displayed = Some((
                    key,
                    job.join()
                        .unwrap_or_else(|_| Err("Aperçu illisible.".into())),
                ));
            }
        }
        if self.decoding.is_none()
            && self.displayed.is_none()
            && let Some(key) = self.key().cloned()
        {
            let load = key.clone();
            self.decoding = Some((key, thread::spawn(move || source::load(&load))));
        }
        if self.visible()
            && self.listing.is_none()
            && let Some(path) = std::iter::once(self.root.clone())
                .chain(self.expanded.iter().map(|p| self.root.join(p)))
                .find(|path| !self.cache.contains_key(path))
        {
            let root = self.root.clone();
            let dir = path.clone();
            self.listing = Some((path, thread::spawn(move || source::scan(&root, &dir))));
        }
        if self.listing.is_some() || self.decoding.is_some() {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
    }

    fn change_root(&mut self, path: PathBuf) {
        self.root = path;
        self.cache.clear();
        self.expanded.clear();
        self.changed();
    }
}

#[cfg(test)]
impl Explorer {
    pub(super) fn video_advancing(&self) -> bool {
        self.video.advancing()
    }
}
