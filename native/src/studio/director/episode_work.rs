//! Episode handoff and review share the durable project service.
use crate::{
    WARN,
    project::{Frame, Project, R, episode, geography::Book},
};
use eframe::egui;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    thread::JoinHandle,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct Panel {
    pub(super) open: bool,
    target: Option<(PathBuf, String, String, String)>,
    script: Option<PathBuf>,
    instructions: String,
    worker: Option<JoinHandle<R<Vec<episode::Pass>>>>,
    passes: Vec<episode::Pass>,
    at: Option<Instant>,
    chosen: usize,
    scene: usize,
    play: Option<Instant>,
    message: Option<String>,
}

enum Action {
    Submit(PathBuf, String),
    Status(String, bool),
}

fn text_input(path: &Path) -> R<String> {
    let m = path
        .symlink_metadata()
        .map_err(|_| "Scénario inaccessible.")?;
    if !m.is_file() || m.len() > 64 * 1024 {
        return Err("Choisis un fichier texte ordinaire de 64 Kio au maximum.".into());
    }
    let mut buffer = String::new();
    fs::File::open(path)
        .map_err(|_| "Scénario inaccessible.")?
        .take(64 * 1024 + 1)
        .read_to_string(&mut buffer)
        .map_err(|_| "Scénario UTF-8 illisible.")?;
    if buffer.len() > 64 * 1024 {
        return Err("Scénario trop volumineux.".into());
    }
    Ok(buffer.trim_start_matches('\u{feff}').to_owned())
}

impl Panel {
    fn start(&mut self, p: &Project, action: Option<Action>) {
        let Some((_, dimension, series, name)) = self.target.clone() else {
            return;
        };
        let project = p.clone();
        let selection = self.passes.get(self.chosen).map(|p| p.id.clone());
        self.worker = Some(std::thread::spawn(move || {
            let focus = match action {
                Some(Action::Submit(path, instructions)) => {
                    let book = Book::read(&project)?;
                    let script = text_input(&path)?;
                    Some(
                        episode::submit(
                            &project,
                            &dimension,
                            &series,
                            &name,
                            book.revision,
                            script,
                            instructions,
                        )?
                        .id,
                    )
                }
                Some(Action::Status(id, resume)) => {
                    episode::command(&project, &id, resume)?;
                    Some(id)
                }
                None => selection,
            };
            let mut list: Vec<_> = episode::list(&project)?
                .into_iter()
                .filter(|p| p.matches_episode(&dimension, &series, &name))
                .collect();
            // The requested passage appears first; inactive refresh preserves the selection.
            if let Some(position) = list.iter().position(|v| Some(&v.id) == focus.as_ref()) {
                list[..=position].rotate_right(1);
            }
            Ok(list)
        }));
    }

    fn poll(&mut self, p: &Project, ctx: &egui::Context) {
        if self.worker.as_ref().is_some_and(|task| task.is_finished()) {
            match self
                .worker
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Lecture de l’épisode interrompue.".into()))
            {
                Ok(list) => {
                    let selected = self.passes.get(self.chosen).map(|pass| pass.id.as_str());
                    if selected != list.first().map(|pass| pass.id.as_str()) {
                        self.scene = 0;
                        self.play = None;
                    }
                    self.passes = list;
                    self.chosen = 0;
                }
                Err(error) => self.message = Some(error),
            }
            self.at = Some(Instant::now() + Duration::from_millis(650));
        }
        if self.worker.is_none() && self.at.is_none_or(|t| t <= Instant::now()) {
            self.start(p, None);
        }
        ctx.request_repaint_after(Duration::from_millis(if self.worker.is_some() {
            50
        } else {
            650
        }));
    }

    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        p: &Project,
        dimension: &str,
        series: &str,
        episode: &str,
    ) -> Option<Frame> {
        if !self.open {
            return None;
        }
        let target = (
            p.root.clone(),
            dimension.into(),
            series.into(),
            episode.into(),
        );
        if self.target.as_ref() != Some(&target) {
            *self = Self {
                open: true,
                target: Some(target),
                ..Default::default()
            };
        }
        self.poll(p, ctx);
        let mut open = self.open;
        let mut action = None;
        let mut frame = None;
        egui::Window::new("Agents · Épisode")
            .open(&mut open)
            .default_width(485.)
            .show(ctx, |ui| {
                ui.label(format!("{series} · {episode}"));
                ui.collapsing("Transmettre un scénario", |ui| {
                    ui.weak("Un titre ## par scène de Carte, dans l’ordre du scénario.");
                    if ui.button("Choisir un fichier…").clicked() {
                        let picked = rfd::FileDialog::new()
                            .add_filter("Scénario", &["md", "txt"])
                            .pick_file();
                        if picked.is_some() {
                            self.script = picked;
                        }
                    }
                    if let Some(path) = &self.script {
                        ui.label(crate::display_name(path));
                    }
                    ui.add(
                        egui::TextEdit::multiline(&mut self.instructions)
                            .hint_text("Indications de mise en scène")
                            .desired_rows(2)
                            .char_limit(1024),
                    );
                    if ui
                        .add_enabled(
                            self.worker.is_none() && self.script.is_some(),
                            egui::Button::new("Transmettre le scénario"),
                        )
                        .clicked()
                        && let Some(path) = self.script.clone()
                    {
                        action = Some(Action::Submit(path, self.instructions.clone()));
                    }
                });
                if let Some(message) = &self.message {
                    ui.colored_label(WARN, message);
                }
                ui.separator();
                if self.passes.is_empty() {
                    ui.weak("Aucun passage enregistré.");
                    return;
                }
                if self.passes.len() > 1 {
                    egui::ComboBox::from_id_salt("passage-episode")
                        .selected_text(format!("Passage · {}", &self.passes[self.chosen].id[..8]))
                        .show_ui(ui, |ui| {
                            for (i, p) in self.passes.iter().enumerate() {
                                if ui
                                    .selectable_value(
                                        &mut self.chosen,
                                        i,
                                        format!("{} · {}", &p.id[..8], p.status.label()),
                                    )
                                    .changed()
                                {
                                    self.scene = 0;
                                    self.play = None;
                                }
                            }
                        });
                }
                let pass = &self.passes[self.chosen];
                let busy = self.worker.is_some();
                let pending = pass
                    .results
                    .iter()
                    .filter(|r| matches!(r, episode::ResultScene::Pending))
                    .count();
                ui.horizontal_wrapped(|ui| {
                    ui.strong(pass.status.label());
                    ui.weak(format!(
                        "{} / {} scènes préparées",
                        pass.results.len() - pending,
                        pass.results.len()
                    ));
                    if matches!(
                        pass.status,
                        episode::Status::Queued | episode::Status::Running
                    ) {
                        if ui
                            .add_enabled(!busy, egui::Button::new("Arrêter le passage"))
                            .clicked()
                        {
                            action = Some(Action::Status(pass.id.clone(), false));
                        }
                    } else if matches!(
                        pass.status,
                        episode::Status::Cancelled
                            | episode::Status::Interrupted
                            | episode::Status::Failed
                    ) && ui
                        .add_enabled(!busy, egui::Button::new("Reprendre le passage"))
                        .clicked()
                    {
                        action = Some(Action::Status(pass.id.clone(), true));
                    }
                });
                egui::ScrollArea::vertical()
                    .id_salt("episode-scenes")
                    .max_height(280.)
                    .show(ui, |ui| {
                        for (i, (scene, result)) in
                            pass.scenes().iter().zip(&pass.results).enumerate()
                        {
                            if ui
                                .selectable_value(
                                    &mut self.scene,
                                    i,
                                    format!(
                                        "{} · {} · {}",
                                        i + 1,
                                        scene.frame.slate.scene,
                                        result.label()
                                    ),
                                )
                                .changed()
                            {
                                self.play = None;
                            }
                        }
                        let scene = &pass.scenes()[self.scene];
                        let result = &pass.results[self.scene];
                        let [x, z, r, s] = scene.frame.bounds();
                        ui.label(format!(
                            "{} · X{x}–{r} / Z{z}–{s}",
                            scene.frame.slate.location
                        ));
                        if let episode::ResultScene::Blocked { reason, .. } = result {
                            ui.colored_label(WARN, reason);
                        }
                        if ui.button("Ouvrir la scène sur la carte").clicked() {
                            let current = Book::read(p).and_then(|book| {
                                book.scenes
                                    .into_iter()
                                    .find(|row| row.id == scene.id)
                                    .map(|row| row.frame)
                                    .ok_or("Ce cadre n’est plus disponible.".into())
                            });
                            match current {
                                Ok(current) => {
                                    self.play = None;
                                    frame = Some(current);
                                }
                                Err(error) => self.message = Some(error),
                            }
                        }
                        ui.collapsing("Passage transmis et repères", |ui| {
                            ui.label(&scene.excerpt);
                            if !pass.instructions().is_empty() {
                                ui.weak(pass.instructions());
                            }
                            for note in &scene.route_notes {
                                ui.label(note);
                            }
                            if let Ok(source) = &scene.source
                                && source.revision > 0
                            {
                                ui.weak(format!("Montage source r{}", source.revision));
                            }
                        });
                    });
                let has_cards = pass.results.iter().any(|r| !r.beats().is_empty());
                if ui
                    .add_enabled(
                        has_cards,
                        egui::Button::new(if self.play.is_some() {
                            "Arrêter la lecture"
                        } else {
                            "Lire les fiches de l’épisode"
                        }),
                    )
                    .clicked()
                {
                    self.play = if self.play.is_some() {
                        None
                    } else {
                        Some(Instant::now())
                    };
                }
                if let Some(start) = self.play {
                    let frame = (start.elapsed().as_secs_f64() * 24.).floor() as u64;
                    let mut offset = 0;
                    let played =
                        pass.scenes()
                            .iter()
                            .zip(&pass.results)
                            .find_map(|(scene, result)| {
                                result.beats().iter().find_map(|beat| {
                                    let range = offset..offset + u64::from(beat.frames);
                                    offset = range.end;
                                    range.contains(&frame).then_some((scene, beat))
                                })
                            });
                    if let Some((scene, beat)) = played {
                        ui.strong(&scene.frame.slate.scene);
                        ui.label(&beat.title);
                        for cue in &beat.cues {
                            ui.weak(cue);
                        }
                        ui.ctx().request_repaint_after(Duration::from_millis(42));
                    } else {
                        self.play = None;
                    }
                }
            });
        self.open = open;
        if !open {
            self.play = None;
        }
        if let Some(action) = action {
            self.message = None;
            self.start(p, Some(action));
        }
        frame
    }
}
