//! Session-local file names only. Revalidate the source at the point of import.
use super::{source, valid_name};
use eframe::egui;
use geonexis::inventory::real_dir;
use std::{
    fs,
    path::{Path, PathBuf},
};

const MAX_ENTRIES: usize = 2048;
const INVALID_FOLDER: &str = "Choisis un dossier local accessible, sans lien.";

pub(in crate::stage::performance) struct LocalModel(pub(in crate::stage::performance) PathBuf);

#[derive(Default)]
pub(in crate::stage::performance) struct Folder {
    root: Option<PathBuf>,
    files: Vec<PathBuf>,
    query: String,
    error: Option<String>,
}

fn list(root: &Path) -> Result<Vec<PathBuf>, String> {
    if !source::local_path(root) || !root.ancestors().all(real_dir) {
        return Err(INVALID_FOLDER.into());
    }
    crate::project::canonical(root).map_err(|_| INVALID_FOLDER)?;
    let mut files = Vec::new();
    for (n, entry) in fs::read_dir(root).map_err(|_| INVALID_FOLDER)?.enumerate() {
        if n == MAX_ENTRIES {
            return Err(format!(
                "Plus de {MAX_ENTRIES} entrées. Choisis un dossier plus petit."
            ));
        }
        let path = entry.map_err(|_| INVALID_FOLDER)?.path();
        if path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("bbmodel"))
            && path
                .file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(valid_name)
            && fs::symlink_metadata(&path).is_ok_and(|m| source::regular(&m))
        {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

impl Folder {
    pub(in crate::stage::performance) fn panel(&mut self, ui: &mut egui::Ui) -> Option<PathBuf> {
        let mut picked = None;
        ui.collapsing("Dossier Blockbench", |ui| {
            ui.weak("Clique ou glisse un .bbmodel sur le sol en vue libre. Dossier courant uniquement · 24 Mio par fichier.");
            let mut next = None;
            ui.horizontal_wrapped(|ui| {
                if ui.button("Choisir un dossier…").clicked() {
                    next = rfd::FileDialog::new().pick_folder();
                }
                if self.root.is_some() && ui.small_button("Actualiser").clicked() {
                    next.clone_from(&self.root);
                }
            });
            if let Some(root) = next {
                match list(&root) {
                    Ok(files) => {
                        self.files = files;
                        self.root = Some(root);
                        self.query.clear();
                        self.error = None;
                    }
                    Err(e) => {
                        self.error = Some(e);
                        self.root = None;
                        self.files.clear();
                    }
                }
            }
            if let Some(error) = &self.error {
                ui.colored_label(crate::WARN,error);
            }
            let Some(root) = &self.root else { return };
            ui.label(format!("{} · {} modèles", root.file_name().unwrap_or_default().to_string_lossy(), self.files.len()));
            ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Rechercher un modèle").char_limit(63));
            let query = self.query.to_lowercase();
            let matches: Vec<_> = self.files.iter().filter(|file| file.file_stem().unwrap_or_default().to_string_lossy().to_lowercase().contains(&query)).collect();
            if matches.is_empty() {
                ui.weak("Aucun modèle correspondant.");
            }
            let height = ui.spacing().interact_size.y;
            egui::ScrollArea::vertical().id_salt("local-models").max_height(136.).show_rows(ui, height, matches.len(), |ui, range| {
                for file in &matches[range] {
                    let name = file.file_stem().unwrap_or_default().to_string_lossy();
                    let row = ui.add_sized([ui.available_width(), height], egui::Button::new(name.as_ref()).truncate().sense(egui::Sense::click_and_drag()));
                    if row.drag_started() {
                        row.dnd_set_drag_payload(LocalModel(file.to_path_buf()));
                    }
                    if row.clicked() {
                        picked = Some(file.to_path_buf());
                    }
                }
            });
        });
        picked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folder_requires_an_absolute_local_path_and_lists_the_fixture() {
        assert!(list(Path::new("relative")).is_err());
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("benchmarks/fixtures");
        assert!(
            list(&root)
                .unwrap()
                .contains(&root.join("Chouette.bbmodel"))
        );
    }
}
