//! Immutable, content-addressed snapshots local to one project.
use super::{blockbench::Asset, *};
use crate::project::{Project, atomic, canonical, read};
use sha2::{Digest, Sha256};
use std::fs;

#[derive(Default)]
pub(super) struct Shelf {
    entries: Vec<(String, String)>,
    query: String,
    message: String,
    loaded: bool,
}
fn list(p: &Project) -> R<Vec<(String, String)>> {
    let mut ids = Vec::new();
    for file in fs::read_dir(&p.root)
        .map_err(|_| "Bibliothèque inaccessible.")?
        .take(8192)
        .flatten()
    {
        let name = file.file_name();
        let Some(id) = name
            .to_str()
            .and_then(|n| n.strip_prefix("modele-"))
            .and_then(|n| n.strip_suffix(".json"))
            .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        else {
            continue;
        };
        if ids.len() >= 128 {
            return Err("Bibliothèque limitée à 128 versions.".into());
        }
        ids.push(id.to_owned());
    }
    ids.sort();
    Ok(ids
        .into_iter()
        .map(|id| {
            let name = load(p, &id).map_or_else(|_| "Incompatible".into(), |m| m.name().to_owned());
            (name, id)
        })
        .collect())
}
fn load(p: &Project, id: &str) -> R<Asset> {
    if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Version invalide.".into());
    }
    let path = p.root.join(format!("modele-{id}.json"));
    if canonical(&path)? != path
        || !path
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() <= 4 << 20)
    {
        return Err("Version absente.".into());
    }
    let asset: Asset = read(&path)?;
    asset.validate()?;
    if fingerprint(&asset)? != id {
        return Err("La version enregistrée a été modifiée.".into());
    }
    Ok(asset)
}
fn fingerprint(asset: &Asset) -> R<String> {
    let bytes = serde_json::to_vec(asset).map_err(|_| "Modèle invalide.")?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}
pub(super) fn save(p: &Project, asset: &Asset) -> R<String> {
    let _guard = p.lock_for_edit()?;
    asset.validate()?;
    let id = fingerprint(asset)?;
    let name = format!("modele-{id}.json");
    if p.root
        .join(&name)
        .try_exists()
        .map_err(|_| "Bibliothèque indisponible.")?
    {
        load(p, &id)?;
        return Ok(id);
    }
    if list(p)?.len() >= 128 {
        return Err("Bibliothèque pleine.".into());
    }
    let bytes = serde_json::to_vec(asset).map_err(|_| "Modèle illisible.")?;
    if bytes.len() > 4 << 20 {
        return Err("Modèle trop grand.".into());
    }
    atomic(&p.root, &name, &bytes)?;
    Ok(id)
}
impl Live {
    pub(super) fn models_panel(&mut self, ui: &mut egui::Ui) -> Option<Asset> {
        let mut pick = None;
        let shelf = &mut self.editor.models;
        let current = self
            .board
            .doc
            .cut
            .cast
            .items
            .iter()
            .find(|i| Some(i.id) == self.editor.selected)
            .and_then(|i| i.asset.as_ref());
        ui.collapsing("Bibliothèque de modèles", |ui| {
            if let Some(asset) = current {
                let digest = asset.digest();
                ui.weak(format!(
                    "{} · source {:02x}{:02x}{:02x}{:02x}",
                    asset.name(),
                    digest[0],
                    digest[1],
                    digest[2],
                    digest[3]
                ));
                if ui.button("Archiver cette version").clicked() {
                    match save(&self.project, asset) {
                        Ok(id) => {
                            shelf.message = format!("Version {} enregistrée.", &id[..8]);
                            shelf.loaded = false;
                        }
                        Err(e) => shelf.message = e,
                    }
                }
            } else {
                ui.weak("Importe un .bbmodel puis archive sa version ici.");
            }
            if !shelf.loaded || ui.small_button("Actualiser").clicked() {
                match list(&self.project) {
                    Ok(mut rows) => {
                        rows.sort();
                        shelf.entries = rows;
                    }
                    Err(e) => shelf.message = e,
                }
                shelf.loaded = true;
            }
            ui.add(
                egui::TextEdit::singleline(&mut shelf.query)
                    .hint_text("Rechercher un modèle")
                    .char_limit(64),
            );
            egui::ScrollArea::vertical()
                .id_salt("library-models")
                .max_height(122.)
                .show(ui, |ui| {
                    for (name, id) in &shelf.entries {
                        if !name.to_lowercase().contains(&shelf.query.to_lowercase()) {
                            continue;
                        }
                        let response = ui.button(format!("+  {name}  ·  {}", &id[..8]));
                        let mut add = response.clicked();
                        response.context_menu(|ui| {
                            ui.strong(name);
                            if ui.button("Ajouter cette version").clicked() {
                                add = true;
                                ui.close();
                            }
                            if ui.button("Copier l’empreinte").clicked() {
                                ui.ctx().copy_text(id.clone());
                                ui.close();
                            }
                        });
                        if add {
                            match load(&self.project, id) {
                                Ok(m) => pick = Some(m),
                                Err(e) => shelf.message = e,
                            }
                        }
                    }
                });
            if !shelf.message.is_empty() {
                ui.label(&shelf.message);
            }
        });
        pick
    }
}
