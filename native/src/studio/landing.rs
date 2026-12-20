//! Project navigation does not register a world until the user chooses a destination.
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
        if self.desk.project.is_some() {
            self.assets = None;
            self.assets_pinned = false;
            self.first_wins_packs.clear();
        }
        self.desk = super::Desk::start();
        self.create_at = None;
        self.args.stage = false;
        self.use_world(path, ctx);
    }
    pub(super) fn landing(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let project_root = self.desk.project.as_ref().map(|p| p.root.clone());
        super::theme::top(ui, project_root.as_deref(), |ui| {
            if self.world.is_some() && ui.button("Retour au projet en cours").clicked() {
                self.args.stage = self
                    .desk
                    .project
                    .as_ref()
                    .is_some_and(|p| crate::stage::resume(&p.root));
                self.at_home = false;
            }
        });
        let mut action = None;
        egui::CentralPanel::default().show(ui, |ui| action = self.home.show(ui));
        match action {
            Some(Action::Open(root)) => {
                self.at_home = false;
                self.args.stage = crate::stage::resume(&root);
                self.args.project = Some(root);
            }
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
                    self.at_home = false;
                    self.create_at = Some((world.clone(), root));
                    self.use_world(world, &ctx);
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
