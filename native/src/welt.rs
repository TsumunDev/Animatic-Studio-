mod paths;
mod snapshot;

use eframe::egui;
use rfd::FileDialog;
use snapshot::Selection;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};

struct Stage {
    directory: PathBuf,
    selection: Selection,
}

type SnapshotResult = Result<(PathBuf, snapshot::Versions), String>;

struct Check {
    rx: Receiver<SnapshotResult>,
    cancel: Arc<AtomicBool>,
}

#[derive(Default)]
pub(crate) struct Panel {
    project_input: Option<PathBuf>,
    location: String,
    project: Option<PathBuf>,
    world: Option<PathBuf>,
    executable: Option<PathBuf>,
    trusted: bool,
    margin: bool,
    stage: Option<Stage>,
    check: Option<Check>,
    notice: Option<(String, bool)>,
    open_bounds: Option<[i32; 4]>,
}

impl Panel {
    pub fn take_open_bounds(&mut self) -> Option<[i32; 4]> {
        self.open_bounds.take()
    }

    fn set_project(&mut self, input: Option<&Path>, location: &str) {
        if self.project_input.as_deref() == input && self.location == location {
            return;
        }
        self.cancel();
        self.location = location.into();
        self.project_input = input.map(Path::to_owned);
        self.project = None;
        self.world = None;
        self.trusted = false;
        self.notice = None;
        if let Some(input) = input {
            match paths::project_root(input) {
                Ok(project) => {
                    match paths::association(&project, location) {
                        Ok(world) => self.world = world,
                        Err(e) => self.error(e),
                    }
                    self.project = Some(project);
                }
                Err(e) => self.error(e),
            }
        }
    }

    fn error(&mut self, error: String) {
        self.notice = Some((error, true));
    }

    fn cancel(&mut self) {
        if let Some(check) = self.check.as_ref() {
            check.cancel.store(true, Ordering::Relaxed);
        }
        self.stage = None;
    }

    fn load_result(&mut self) -> Option<PathBuf> {
        let check = self.check.as_ref()?;
        let result = match check.rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Disconnected) => Err("Vérification Welt interrompue.".into()),
            Err(TryRecvError::Empty) => return None,
        };
        let cancelled = check.cancel.load(Ordering::Relaxed);
        self.check = None;
        if cancelled {
            return None;
        }
        let stage = self.stage.take()?;
        match result {
            Ok((root, version)) => {
                self.notice = Some((
                    format!(
                        "Snapshot contrôlé · niveau {} · chunks {}",
                        version.level, version.chunks
                    ),
                    false,
                ));
                self.open_bounds = Some(stage.selection.crop);
                Some(root)
            }
            Err(e) => {
                self.error(format!("{e} Prépare un nouveau dossier pour réexporter."));
                None
            }
        }
    }

    fn check_snapshot(&mut self, ctx: &egui::Context) {
        let Some(stage) = &self.stage else { return };
        let directory = stage.directory.clone();
        let selection = stage.selection;
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let token = Arc::clone(&cancel);
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(snapshot::validate(&directory, selection, &token));
            repaint.request_repaint();
        });
        self.notice = None;
        self.check = Some(Check { rx, cancel });
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        open: &mut bool,
        project: Option<&Path>,
        slate: &crate::project::Slate,
        bounds: [i32; 4],
    ) -> Option<PathBuf> {
        if *open {
            let key = format!("{}\0{}", slate.series, slate.location);
            self.set_project(project, &key);
        }
        if !*open {
            self.cancel();
        }
        let result = self.load_result();
        egui::Window::new("Welt / WorldPainter")
            .open(open)
            .default_width(430.0)
            .show(ctx, |ui| {
                if self.project.is_some() {
                    ui.strong(format!("{}   /   {}", slate.series, slate.location));
                    self.controls(ctx, ui, bounds);
                } else {
                    ui.label(
                        "Ouvre un dossier de projet Animatic Studio pour associer un fichier Welt.",
                    );
                }
                if let Some((notice, error)) = &self.notice {
                    if *error {
                        ui.colored_label(crate::WARN, notice);
                    } else {
                        ui.label(notice);
                    }
                }
            });
        result
    }

    fn controls(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, bounds: [i32; 4]) {
        ui.add_enabled_ui(self.stage.is_none() && self.check.is_none(), |ui| {
            self.editor(ui);
        });
        if self.stage.is_some() {
            self.staging(ctx, ui);
        } else if self.check.is_none() && self.world.is_some() {
            self.prepare(ui, bounds);
        } else if self.check.is_some() {
            ui.label("Arrêt de la vérification…");
        }
    }

    fn editor(&mut self, ui: &mut egui::Ui) {
        if ui.button("Associer un fichier .world…").clicked()
            && let Some(file) = FileDialog::new().add_filter("Welt", &["world"]).pick_file()
            && let Some(project) = &self.project
        {
            match paths::associate(project, &self.location, &file) {
                Ok(world) => {
                    self.world = Some(world);
                    self.trusted = false;
                    self.notice = None;
                }
                Err(e) => self.error(e),
            }
        }
        if let Some(world) = &self.world {
            ui.label(paths::external_path(world).display().to_string());
        }
        if ui.button("Choisir l’exécutable de Welt…").clicked() {
            let dialog = FileDialog::new();
            #[cfg(windows)]
            let dialog = dialog.add_filter("Exécutable", &["exe"]);
            if let Some(executable) = dialog.pick_file() {
                self.executable = Some(executable);
                self.trusted = false;
            }
        }
        if let Some(executable) = &self.executable {
            ui.label(executable.display().to_string());
        }
        if let (Some(world), Some(executable)) = (&self.world, &self.executable) {
            ui.checkbox(
                &mut self.trusted,
                "Je fais confiance à ce fichier .world et à cet exécutable",
            );
            if ui
                .add_enabled(self.trusted, egui::Button::new("Ouvrir dans Welt"))
                .clicked()
            {
                self.trusted = false;
                match paths::launch(executable, world) {
                    Ok(()) => self.notice = None,
                    Err(e) => self.error(e),
                }
            }
        }
    }

    fn prepare(&mut self, ui: &mut egui::Ui, bounds: [i32; 4]) {
        ui.separator();
        ui.checkbox(
            &mut self.margin,
            "Inclure une tuile de marge sur chaque côté",
        );
        let selection = match Selection::new(bounds, self.margin) {
            Ok(selection) => selection,
            Err(error) => {
                ui.label(error);
                return;
            }
        };
        show_tiles(ui, selection);
        if ui.button("Préparer un dossier d’export neuf").clicked()
            && let (Some(project), Some(world)) = (&self.project, &self.world)
        {
            match paths::prepare(project, world) {
                Ok(directory) => {
                    self.stage = Some(Stage {
                        directory,
                        selection,
                    });
                    self.notice = None;
                }
                Err(e) => self.error(e),
            }
        }
    }

    fn staging(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let Some(stage) = &self.stage else { return };
        ui.separator();
        show_tiles(ui, stage.selection);
        let path = paths::external_path(&stage.directory);
        ui.label(path.display().to_string());
        if ui.button("Copier le chemin").clicked() {
            ctx.copy_text(path.display().to_string());
        }
        ui.label("Dans Welt, utilise « Test Export… » et sélectionne ces tuiles dans Surface (Overworld). Choisis ce dossier comme parent.");
        if self.check.is_some() {
            ui.spinner();
            ui.label("Contrôle des chunks Java…");
        } else if ui
            .button("Export terminé · Vérifier et ouvrir dans Animatic Studio")
            .clicked()
        {
            self.check_snapshot(ctx);
        }
        if ui.button("Abandonner ce dossier").clicked() {
            self.cancel();
            self.notice = Some(("Dossier conservé sur le disque.".into(), false));
        }
    }
}

fn show_tiles(ui: &mut egui::Ui, selection: Selection) {
    let [x0, z0, x1, z1] = selection.tiles;
    let [cx0, cz0, cx1, cz1] = selection.crop;
    ui.label(format!("Tuiles Welt · X {x0} à {x1} · Z {z0} à {z1}"));
    ui.label(format!(
        "Carte Animatic Studio · chunks X {cx0} à {cx1} · Z {cz0} à {cz1}"
    ));
}
