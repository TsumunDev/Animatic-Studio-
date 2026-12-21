//! Register the selected Java frame without running a Blender export.
use super::{Desk, Frame, Project, R, ResultData, Studio, egui};
use crate::{Notice, display_name, project::canonical};
use std::path::PathBuf;

pub(super) struct Creation {
    name: String,
    parent: PathBuf,
    frame: Frame,
    world: PathBuf,
    pub(super) error: Option<String>,
}

fn valid_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    let reserved = stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|s| s.chars().count() == 1 && "0123456789¹²³".contains(s));
    !stem.is_empty()
        && name.len() <= 120
        && name.trim() == name
        && !name.ends_with('.')
        && !name
            .chars()
            .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
        && !matches!(
            stem.as_str(),
            "CON" | "NUL" | "PRN" | "AUX" | "CONIN$" | "CONOUT$"
        )
        && !reserved
}

impl Studio {
    pub(in crate::studio) fn request_stage(&mut self) {
        if self.world_loading || self.exporting || self.desk.busy() || self.desk.entry.is_some() {
            return;
        }
        if self.selected.is_none() {
            self.notice = Notice::error(
                "Trace un rectangle sur la carte avec le bouton gauche, puis choisis Plateau 3D.",
            );
        } else if self.desk.project.is_some() {
            self.args.stage = true;
        } else if let Some(world) = self.world_root.clone() {
            match self.desk.selected_frame(self) {
                Ok(frame) => {
                    let parent = std::env::var_os("USERPROFILE")
                        .filter(|_| super::super::home::profile_override().is_none())
                        .map(|p| PathBuf::from(p).join("Documents"))
                        .filter(|p| p.is_dir())
                        .or_else(super::super::home::profile)
                        .filter(|p| p.is_dir())
                        .or_else(|| world.parent().map(ToOwned::to_owned))
                        .unwrap_or_default();
                    self.desk.entry = Some(Creation {
                        name: display_name(&world),
                        parent,
                        frame,
                        world,
                        error: None,
                    });
                }
                Err(e) => self.notice = Notice::error(e),
            }
        }
    }
}

impl Desk {
    fn begin_registration(&mut self, app: &mut Studio) -> R<()> {
        let c = self.entry.as_ref().ok_or("Création fermée.")?;
        if self.busy()
            || self.project.is_some()
            || app.world_loading
            || app.exporting
            || app.world_root.as_ref() != Some(&c.world)
            || self.selected_frame(app)? != c.frame
        {
            return Err("La carte a changé. Annule et vérifie la sélection.".into());
        }
        if !valid_name(&c.name) {
            return Err("Choisis un nom de dossier valide, sans chemin.".into());
        }
        let tools = app
            .tools
            .clone()
            .ok_or("Sélectionne le moteur dans Outils.")?;
        let world = c.world.clone();
        let parent = c.parent.clone();
        let name = c.name.clone();
        let frame = c.frame.clone();
        let assets = app.assets.clone();
        let packs = app.first_wins_packs.clone();
        app.persist_scout();
        self.worker = Some(std::thread::spawn(move || {
            let path = canonical(&parent)?.join(name);
            let p =
                Project::register(&path, &world, assets.as_deref(), &packs, tools, Some(frame))?;
            let s = p.state()?;
            Ok(ResultData::Opened(Box::new((p, s, true))))
        }));
        Ok(())
    }

    pub(super) fn creation_dialog(&mut self, app: &mut Studio, ctx: &egui::Context) {
        let busy = self.busy();
        let Some(c) = &mut self.entry else { return };
        if busy && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        let mut confirm = false;
        let mut cancel = false;
        let result = egui::Modal::new(egui::Id::unique("create-stage")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 60.).clamp(210., 430.));
            ui.heading("Créer le plateau 3D");
            let [x, z, r, s] = c.frame.bounds();
            ui.weak(format!(
                "{}   ·   X {x} à {r}   Z {z} à {s}   ·   chunks",
                c.frame.dimension
            ));
            if let Some(b) = c.frame.preset.block_bounds {
                ui.label(format!("Découpe en blocs {b:?}"));
            }
            if busy {
                ui.spinner();
                ui.label("Enregistrement du projet et de la sélection…");
                return;
            }
            ui.add_space(8.);
            ui.label("Nom du projet");
            let edit = ui.add(
                egui::TextEdit::singleline(&mut c.name)
                    .desired_width(f32::INFINITY)
                    .char_limit(120),
            );
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button("Emplacement…").clicked()
                && let Some(parent) = rfd::FileDialog::new()
                    .set_title("Dossier parent hors du monde Java")
                    .pick_folder()
            {
                c.parent = parent;
                c.error = None;
            }
            ui.add(egui::Label::new(c.parent.join(&c.name).display().to_string()).wrap());
            ui.weak("Nouveau dossier · sauvegarde Java en lecture seule");
            if let Some(e) = &c.error {
                ui.colored_label(crate::WARN, e);
            }
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                confirm = ui
                    .add(egui::Button::new("Créer et ouvrir").fill(ui.visuals().selection.bg_fill))
                    .clicked()
                    || enter;
                cancel = ui.button("Annuler").clicked();
            });
        });
        if !busy && (cancel || result.should_close()) {
            self.entry = None;
        } else if confirm
            && let Err(e) = self.begin_registration(app)
            && let Some(c) = &mut self.entry
        {
            c.error = Some(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_single_local_folder_name() {
        for name in [
            "", " ", ".", "..", "../map", "A/B", r"A\B", "x:y", "CON", "nul.txt", "LPT2", "Com³.a",
            "test.",
        ] {
            assert!(!valid_name(name), "{name}");
        }
        assert!(valid_name("La vallée · essai 02"));
    }
}
