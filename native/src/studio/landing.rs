//! A standalone map is remembered after indexing. Project creation remains explicit.
use super::home::Action;
use crate::Studio;
use eframe::egui;
use rfd::FileDialog;
impl Studio {
    pub(super) fn open_map(&mut self, path: std::path::PathBuf, ctx: &egui::Context) {
        if self.exporting || self.desk.busy() || self.world_loading {
            self.notice = crate::Notice::error(
                "Attends la fin du travail en cours avant de changer de monde.",
            );
            return;
        }
        if self.desk.project.is_none() {
            self.persist_scout();
        }
        if self.desk.project.is_some() {
            self.assets = None;
            self.assets_pinned = false;
            self.first_wins_packs.clear();
        }
        self.desk = super::Desk::start();
        self.session.folder = None;
        self.create_at = None;
        self.args.stage = false;
        self.use_world(path, ctx);
    }
    pub(super) fn landing(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let project_root = self.desk.project.as_ref().map(|p| p.root.clone());
        let mut action = None;
        super::theme::top(ui, project_root.as_deref(), |ui| {
            action = self.home.toolbar(ui);
            if self.world.is_some()
                && ui
                    .button(if project_root.is_some() {
                        "Retour au projet en cours"
                    } else {
                        "Retour à la carte"
                    })
                    .clicked()
            {
                self.args.stage = self
                    .desk
                    .project
                    .as_ref()
                    .is_some_and(|p| crate::stage::resume(&p.root));
                self.at_home = false;
            }
            self.home.help_button(ui, project_root.is_none());
        });
        egui::Panel::bottom("home-version").show(ui, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.weak(
                    egui::RichText::new(format!("Animatic Studio {}", crate::STUDIO_VERSION))
                        .small(),
                );
                if let Some(repo) = self.session.explorer.repository_caption() {
                    ui.add_space(12.);
                    ui.add(egui::Label::new(egui::RichText::new(repo).small().weak()).truncate())
                        .on_hover_text("Dernier dossier consulté");
                }
            });
        });
        egui::CentralPanel::default().show(ui, |ui| action = self.home.show(ui).or(action.take()));
        match action {
            Some(Action::Open(root)) => self.open_tab_project(root, false),
            Some(Action::Shot(root)) => self.open_tab_project(root, true),
            Some(Action::Session) => self.restore_tabs(&ctx),
            Some(Action::Create) => {
                if let Some(world) = FileDialog::new()
                    .set_title("1 / 3   Monde Java fermé")
                    .pick_folder()
                    && let Some(root) = FileDialog::new()
                        .set_title("2 / 3   Projet · dossier vide hors du monde")
                        .pick_folder()
                {
                    self.assets = FileDialog::new()
                        .set_title("3 / 3   Client Java · Annuler pour la détection automatique")
                        .add_filter("Minecraft", &["jar"])
                        .pick_file();
                    self.assets_pinned = self.assets.is_some();
                    self.first_wins_packs.clear();
                    self.desk = super::Desk::start();
                    self.session.folder = None;
                    self.at_home = false;
                    self.create_at = Some((world.clone(), root));
                    self.use_world(world, &ctx);
                }
            }
            Some(Action::Folder) => {
                if let Some(path) = FileDialog::new()
                    .set_title("Ouvrir un dossier de fichiers")
                    .pick_folder()
                {
                    self.open_tab_folder(path);
                }
            }
            Some(Action::World) => {
                if let Some(path) = FileDialog::new()
                    .set_title("Ouvrir un monde Java ou un dossier region")
                    .pick_folder()
                {
                    self.at_home = false;
                    self.open_map(path, &ctx);
                }
            }
            Some(Action::ProjectFrom(path)) => {
                if let Some(root) = FileDialog::new()
                    .set_title("Projet · dossier vide hors du monde")
                    .pick_folder()
                {
                    if root.starts_with(&path) || path.starts_with(&root) {
                        self.home
                            .problem("Choisis un dossier indépendant de la sauvegarde.");
                    } else {
                        self.open_map(path, &ctx);
                        if self.world_loading {
                            self.home.create_from = Some(root);
                            self.at_home = false;
                        }
                    }
                }
            }
            Some(Action::ResumeWorld(path)) => {
                self.open_map(path, &ctx);
                self.at_home = !self.world_loading;
            }
            Some(Action::Worlds) => self.library.open(),
            None => {}
        }
        if let Some(path) = self.library.show(&ctx) {
            self.at_home = false;
            self.open_map(path, &ctx);
        }
        crate::stage::smoke::home(&ctx);
    }
}
