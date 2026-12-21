//! Episode screening binds immutable cuts to native views and a separate review ledger.
mod panel;
use crate::{
    WARN,
    project::{
        Project, R, episode,
        projection::{Book, Scope, Version},
    },
    stage::projection::{Monitor, RATE, Sound},
};
use eframe::{egui, egui_wgpu::RenderState};
use std::{
    path::Path,
    sync::Arc,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

enum Outcome {
    Browse(Book, Vec<episode::Pass>, Option<Version>),
    Added(Book, Version),
    Select(Version, bool),
}

pub(crate) struct Desk {
    project: Project,
    scope: Scope,
    book: Option<Book>,
    pass: Vec<episode::Pass>,
    selected_pass: usize,
    version: Option<Arc<Version>>,
    alternate: Option<Arc<Version>>,
    task: Option<JoinHandle<R<Outcome>>>,
    monitor: Monitor,
    comparison: Monitor,
    next: Monitor,
    sound: Sound,
    playing: bool,
    waiting_audio: bool,
    clock: Option<(Instant, u32)>,
    head: u32,
    review_notes: bool,
    note_focus: Option<u32>,
    note_text: String,
    note_event: bool,
    new_title: String,
    intent: String,
    message: Option<String>,
}

impl Desk {
    pub(super) fn open(project: Project, scope: Scope) -> Self {
        let task = Self::browse(&project, &scope);
        Self {
            project,
            scope,
            task: Some(task),
            book: None,
            pass: vec![],
            selected_pass: 0,
            version: None,
            alternate: None,
            monitor: Monitor::default(),
            comparison: Monitor::default(),
            next: Monitor::default(),
            sound: Sound::default(),
            playing: false,
            waiting_audio: false,
            clock: None,
            head: 0,
            review_notes: false,
            note_focus: None,
            note_text: String::new(),
            note_event: false,
            new_title: String::new(),
            intent: String::new(),
            message: None,
        }
    }

    pub(super) fn belongs_to(&self, root: &Path) -> bool {
        self.project.root == root
    }

    fn browse(project: &Project, scope: &Scope) -> JoinHandle<R<Outcome>> {
        let p = project.clone();
        let scope = scope.clone();
        thread::spawn(move || {
            let book = Book::read(&p, &scope)?;
            let passes = episode::list(&p)?
                .into_iter()
                .filter(|v| {
                    v.matches_episode(&scope.dimension, &scope.series, &scope.episode)
                        && v.status == episode::Status::Ready
                        && v.results.iter().all(|r| {
                            matches!(r, episode::ResultScene::Review { sketch: false, .. })
                        })
                })
                .collect();
            let id = book
                .approved
                .as_deref()
                .or_else(|| book.entries.last().map(|e| e.id.as_str()));
            let version = id.map(|id| Version::read(&p, &scope, id)).transpose()?;
            Ok(Outcome::Browse(book, passes, version))
        })
    }

    fn add(&mut self) {
        let Some(pass) = self.pass.get(self.selected_pass).cloned() else {
            return;
        };
        let p = self.project.clone();
        let scope = self.scope.clone();
        let title = if self.new_title.trim().is_empty() {
            format!(
                "Version {}",
                self.book.as_ref().map_or(1, |b| b.entries.len() + 1)
            )
        } else {
            self.new_title.clone()
        };
        let intent = self.intent.clone();
        self.message = None;
        self.pause();
        self.task = Some(thread::spawn(move || {
            Book::add(&p, &scope, &pass, &title, &intent).map(|(book, v)| Outcome::Added(book, v))
        }));
    }

    fn load(&mut self, id: String, compare: bool) {
        let p = self.project.clone();
        let scope = self.scope.clone();
        self.pause();
        self.message = None;
        self.task = Some(thread::spawn(move || {
            Version::read(&p, &scope, &id).map(|v| Outcome::Select(v, compare))
        }));
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let Some(task) = &self.task else { return };
        if !task.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(32));
            return;
        }
        let result = self
            .task
            .take()
            .unwrap()
            .join()
            .unwrap_or_else(|_| Err("Projection interrompue.".into()));
        match result {
            Ok(Outcome::Browse(book, passes, version)) => {
                self.book = Some(book);
                self.pass = passes;
                self.selected_pass = 0;
                if let Some(v) = version {
                    self.set_version(v);
                }
            }
            Ok(Outcome::Added(book, version)) => {
                self.book = Some(book);
                self.set_version(version);
                self.new_title.clear();
                self.intent.clear();
            }
            Ok(Outcome::Select(version, false)) => self.set_version(version),
            Ok(Outcome::Select(version, true)) => self.alternate = Some(Arc::new(version)),
            Err(e) => self.message = Some(e),
        }
    }

    fn set_version(&mut self, version: Version) {
        self.pause();
        self.head = self
            .version
            .as_ref()
            .and_then(|previous| previous.compare_frame(&version, self.head))
            .unwrap_or_else(|| self.head.min(version.duration().saturating_sub(1)));
        if self.alternate.as_ref().is_some_and(|v| v.id == version.id) {
            self.alternate = None;
        }
        self.next = Monitor::default();
        self.version = Some(Arc::new(version));
        self.note_focus = None;
    }

    fn change(&mut self, op: impl FnOnce(&mut Book) -> R<()>) {
        let Some(book) = &self.book else { return };
        match book.change(&self.project, op) {
            Ok(book) => {
                self.book = Some(book);
                self.message = None;
            }
            Err(error) => self.message = Some(error),
        }
    }

    fn pause(&mut self) {
        self.playing = false;
        self.reset_clock();
    }

    fn reset_clock(&mut self) {
        self.waiting_audio = false;
        self.clock = None;
        self.sound.stop();
    }

    fn seek(&mut self, frame: u32) {
        self.pause();
        self.head = frame;
        self.note_focus = None;
    }

    fn toggle(&mut self) {
        if self.playing {
            self.pause();
            return;
        }
        let Some(v) = &self.version else { return };
        if self.head == v.duration() - 1 {
            self.head = 0;
        }
        self.note_focus = None;
        self.playing = true;
    }

    fn tick(&mut self, ctx: &egui::Context, v: &Version) {
        if !self.playing {
            return;
        }
        if self.monitor.error().is_some() {
            self.pause();
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(12));
        if !self.monitor.ready() {
            if self.waiting_audio || self.clock.is_some() {
                self.reset_clock();
            }
            return;
        }
        if self.waiting_audio {
            let Some(status) = self.sound.ready() else {
                return;
            };
            self.waiting_audio = false;
            let anchor = status.unwrap_or_else(|message| {
                self.message = Some(format!("Piste témoin indisponible · {message}"));
                Instant::now()
            });
            self.clock = Some((anchor, self.head));
        }
        let Some((scene, local)) = v.locate(self.head) else {
            self.pause();
            return;
        };
        let Some((epoch, start)) = self.clock else {
            match self.sound.start(&self.project, &scene.image, local) {
                Ok(true) => self.waiting_audio = true,
                Ok(false) => self.clock = Some((Instant::now(), self.head)),
                Err(message) => {
                    self.message = Some(format!("Piste témoin indisponible · {message}"));
                    self.clock = Some((Instant::now(), self.head));
                }
            }
            return;
        };
        let cut_end = self.head - local + scene.image.duration();
        let ticks = (epoch.elapsed().as_nanos() * u128::from(RATE) / 1_000_000_000)
            .min(u128::from(u32::MAX));
        let next = start
            .saturating_add(ticks as u32)
            .min(cut_end)
            .min(v.duration() - 1);
        let note = self
            .review_notes
            .then(|| {
                self.book
                    .as_ref()?
                    .notes
                    .iter()
                    .filter(|n| !n.resolved)
                    .filter_map(|n| v.resolve(n).at())
                    .filter(|&frame| self.head < frame && frame <= next)
                    .min()
            })
            .flatten();
        if let Some(at) = note {
            self.head = at;
            self.note_focus = Some(at);
            self.pause();
        } else {
            self.head = next;
            if self.head == v.duration() - 1 {
                self.pause();
            } else if self.head == cut_end || next.saturating_sub(start) >= RATE * 120 {
                self.reset_clock();
            }
        }
    }

    fn preload(&mut self, ctx: &egui::Context, version: &Version, render: Option<RenderState>) {
        if !self.playing || self.alternate.is_some() || !self.monitor.ready() {
            return;
        }
        let Some((scene, _)) = version.locate(self.head) else {
            return;
        };
        let following = version
            .scenes
            .iter()
            .skip_while(|candidate| candidate.id != scene.id)
            .nth(1);
        if let Some(next) = following {
            self.next
                .prepare(ctx, &self.project, (&version.id, next, 0), render);
        }
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, render: Option<RenderState>) -> bool {
        self.poll(ui.ctx());
        let mut leave = false;
        egui::Panel::top("screening-toolbar").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                leave = ui.button("Retour à la carte").clicked();
                ui.heading("Projection");
                ui.weak(format!("{} · {}", self.scope.series, self.scope.episode));
                if ui
                    .add_enabled(self.task.is_none(), egui::Button::new("Actualiser"))
                    .clicked()
                {
                    self.pause();
                    self.task = Some(Self::browse(&self.project, &self.scope));
                }
            });
        });
        if leave {
            return true;
        }
        egui::Panel::left("screening-versions")
            .resizable(true)
            .default_size(245.)
            .show(ui, |ui| self.versions(ui));
        let Some(v) = self.version.clone() else {
            egui::CentralPanel::default().show(ui, |ui| {
                if self.task.is_some() {
                    ui.spinner();
                } else if self.pass.is_empty() {
                    ui.label("Prépare un passage complet dans Agents · Épisode.");
                } else {
                    ui.label("Prépare une version depuis un passage d’Orchestre.");
                }
                if let Some(message) = &self.message {
                    ui.colored_label(WARN, message);
                }
            });
            return false;
        };
        self.preload(ui.ctx(), &v, render.clone());
        if let Some((scene, local)) = v.locate(self.head) {
            if self.next.belongs_to(&v.id, scene.id) {
                std::mem::swap(&mut self.monitor, &mut self.next);
            }
            self.monitor.prepare(
                ui.ctx(),
                &self.project,
                (&v.id, scene, local),
                render.clone(),
            );
        }
        self.tick(ui.ctx(), &v);
        self.timeline(ui, &v);
        egui::CentralPanel::default().show(ui, |ui| {
            if let Some((scene, local)) = v.locate(self.head) {
                if self.next.belongs_to(&v.id, scene.id) {
                    std::mem::swap(&mut self.monitor, &mut self.next);
                }
                self.monitor.prepare(
                    ui.ctx(),
                    &self.project,
                    (&v.id, scene, local),
                    render.clone(),
                );
            }
            if let Some(message) = &self.message {
                ui.colored_label(WARN, message);
            }
            if let Some(alt) = self.alternate.clone() {
                ui.columns(2, |cols| {
                    Self::screen(&mut self.monitor, &mut cols[0], &v, self.head);
                    let Some(at) = v.compare_frame(&alt, self.head) else {
                        cols[1].strong(&alt.title);
                        cols[1].label("Plan correspondant indisponible.");
                        return;
                    };
                    if let Some((scene, local)) = alt.locate(at) {
                        self.comparison.prepare(
                            cols[1].ctx(),
                            &self.project,
                            (&alt.id, scene, local),
                            render,
                        );
                    }
                    Self::screen(&mut self.comparison, &mut cols[1], &alt, at);
                });
            } else {
                Self::screen(&mut self.monitor, ui, &v, self.head);
            }
        });
        false
    }
}

#[cfg(test)]
impl Desk {
    pub(super) fn ready_for_review(&self) -> bool {
        self.monitor.ready()
    }
    pub(super) fn working(&self) -> bool {
        self.task.is_some()
    }
    pub(super) fn reviewing_at(&self, frame: u32) -> bool {
        self.head == frame && !self.playing
    }
    pub(super) fn approved(&self) -> bool {
        self.book.as_ref().and_then(|b| b.approved.as_deref())
            == self.version.as_ref().map(|v| v.id.as_str())
    }
    pub(super) fn cue_test_position(&mut self, at: u32) {
        self.seek(at);
    }
    pub(super) fn test_note(&mut self, note: &str) {
        self.note_text = note.into();
    }
    pub(super) fn compare_ready(&self) -> bool {
        self.comparison.ready()
    }
    pub(super) fn witness(&mut self, ctx: &egui::Context, alternate: bool) -> R<Vec<u8>> {
        let v = self.version.as_ref().ok_or("Version absente.")?;
        if alternate {
            let other = self.alternate.as_ref().ok_or("Comparaison absente.")?;
            let at = v
                .compare_frame(other, self.head)
                .ok_or("Image de comparaison absente.")?;
            let (scene, local) = other.locate(at).ok_or("Image absente.")?;
            self.comparison.witness(ctx, scene, local)
        } else {
            let (scene, local) = v.locate(self.head).ok_or("Image absente.")?;
            self.monitor.witness(ctx, scene, local)
        }
    }
}
