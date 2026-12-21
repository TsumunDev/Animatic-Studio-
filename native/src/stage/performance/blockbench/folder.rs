//! One bounded, disposable index shared by the folder and resource views.
use super::{Catalog, source};
use eframe::egui;
use geonexis::inventory::real_dir;

use crate::{
    WARN,
    project::{atomic, canonical},
    studio::{home, theme},
};
use std::{
    fs,
    path::{Path, PathBuf},
    thread::JoinHandle,
};

const MAX_ENTRIES: usize = 2048;
const INVALID: &str = "Choisis un dossier local accessible, sans lien.";
const SAVED: &str = "workshop-folder-v1.json";
type Scan = Result<Vec<Entry>, String>;

#[derive(Clone, Debug)]
pub(in crate::stage::performance) struct LocalModel {
    pub path: PathBuf,
    pub digest: [u8; 32],
    pub prop: bool,
    pub clip: Option<usize>,
}
impl LocalModel {
    pub(in crate::stage::performance) fn open(&self) -> Result<Catalog, String> {
        let catalog = Catalog::open(&self.path)?;
        if catalog.digest() != self.digest {
            return Err("Source modifiée. Actualise la bibliothèque.".into());
        }
        Ok(catalog)
    }
}
#[derive(Clone, Copy, PartialEq, Default)]
enum Kind {
    Tree,
    #[default]
    Models,
    Props,
    Clips,
    Audio,
    Images,
}
struct Entry {
    path: PathBuf,
    folder: bool,
    digest: Option<[u8; 32]>,
    clips: Vec<String>,
    issue: Option<String>,
}
impl Entry {
    fn model(&self) -> bool {
        self.ext("bbmodel")
    }
    fn ext(&self, name: &str) -> bool {
        self.path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case(name))
    }
    fn matches(&self, kind: Kind) -> bool {
        match kind {
            Kind::Tree => true,
            Kind::Models | Kind::Props | Kind::Clips => self.model(),
            Kind::Audio => self.ext("wav"),
            Kind::Images => self.ext("png") || self.ext("jpg") || self.ext("jpeg"),
        }
    }
}

fn list(root: &Path) -> Scan {
    if !source::local_path(root) || !root.ancestors().all(real_dir) || canonical(root).is_err() {
        return Err(INVALID.into());
    }
    let mut files = Vec::new();
    let mut pending = vec![root.to_owned()];
    let mut count = 0;
    let mut remaining = 96 * 1024 * 1024u64;
    while let Some(dir) = pending.pop() {
        if !dir.ancestors().all(real_dir) {
            return Err(INVALID.into());
        }
        for entry in fs::read_dir(dir).map_err(|_| INVALID)? {
            count += 1;
            if count > MAX_ENTRIES {
                return Err(format!(
                    "Plus de {MAX_ENTRIES} entrées. Choisis un sous-dossier."
                ));
            }
            let path = entry.map_err(|_| INVALID)?.path();
            let Ok(meta) = path.symlink_metadata() else {
                continue;
            };
            let folder = real_dir(&path);
            if folder {
                pending.push(path.clone())
            } else if !meta.is_file() || meta.is_symlink() || canonical(&path).as_ref() != Ok(&path)
            {
                continue;
            }
            let mut item = Entry {
                path,
                folder,
                digest: None,
                clips: vec![],
                issue: None,
            };
            if !folder && item.model() {
                if meta.len() > remaining {
                    item.issue =
                        Some("Limite d’indexation atteinte. Choisis un sous-dossier.".into());
                } else {
                    remaining -= meta.len();
                    match Catalog::open(&item.path) {
                        Ok(c) => {
                            item.digest = Some(c.digest());
                            item.clips = c.names()
                        }
                        Err(e) => item.issue = Some(e),
                    }
                }
            }
            files.push(item);
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

pub(in crate::stage::performance) fn reveal(path: &Path) -> Result<(), String> {
    let dir = if real_dir(path) {
        path
    } else {
        path.parent().ok_or(INVALID)?
    };
    if !source::local_path(dir)
        || !dir.ancestors().all(real_dir)
        || canonical(dir).as_deref() != Ok(dir)
    {
        return Err(INVALID.into());
    }
    let exe = PathBuf::from(std::env::var_os("SystemRoot").ok_or(INVALID)?).join("explorer.exe");
    if !exe.is_absolute() {
        return Err(INVALID.into());
    }
    std::process::Command::new(exe)
        .arg(dir)
        .spawn()
        .map(|_| ())
        .map_err(|_| "Explorateur indisponible.".into())
}
#[derive(Default)]
pub(in crate::stage::performance) struct Folder {
    root: Option<PathBuf>,
    scan: Option<JoinHandle<Scan>>,
    files: Vec<Entry>,
    query: String,
    category: Kind,
    error: Option<String>,
    restored: bool,
    collapsed: std::collections::BTreeSet<PathBuf>,
}
impl Folder {
    fn start(&mut self, root: PathBuf, save: bool) {
        if self.scan.is_some() {
            return;
        }
        self.root = Some(root.clone());
        self.files.clear();
        self.error = None;
        self.collapsed.clear();
        self.scan = Some(std::thread::spawn(move || {
            let entries = list(&root)?;
            if save && let Some(profile) = home::profile() {
                atomic(
                    &profile,
                    SAVED,
                    &serde_json::to_vec(&root).map_err(|_| INVALID)?,
                )?;
            }
            Ok(entries)
        }));
    }
    pub(in crate::stage::performance) fn pump(&mut self, ctx: &egui::Context) {
        if !self.restored {
            self.restored = true;
            if let Some(file) = home::profile().map(|p| p.join(SAVED))
                && canonical(&file).as_ref() == Ok(&file)
                && file.metadata().is_ok_and(|m| m.is_file() && m.len() < 8192)
                && let Ok(raw) = fs::read(file)
                && let Ok(root) = serde_json::from_slice::<PathBuf>(&raw)
            {
                self.start(root, false);
            }
        }
        if self.scan.as_ref().is_some_and(|s| s.is_finished()) {
            match self
                .scan
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(INVALID.into()))
            {
                Ok(files) => self.files = files,
                Err(e) => self.error = Some(e),
            }
        }
        if self.scan.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(32));
        }
    }

    pub(in crate::stage::performance) fn source(
        &mut self,
        ui: &mut egui::Ui,
        asset: &super::Asset,
    ) {
        let hash = asset.digest();
        let short = hash[..6]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        ui.collapsing(format!("Source · {} · {short}", asset.name()), |ui| {
            ui.label(format!(
                "{} clips · {} textures",
                asset.animations.len(),
                asset.images().len()
            ));
            if let Some(entry) = self.files.iter().find(|f| f.digest == Some(hash)) {
                ui.label(entry.path.to_string_lossy().as_ref());
                if ui
                    .button(crate::studio::theme::label(
                        ui.ctx(),
                        "Révéler la source",
                        "Reveal source",
                    ))
                    .clicked()
                {
                    self.error = Catalog::open(&entry.path)
                        .and_then(|current| {
                            if current.digest() != hash {
                                return Err("La source a changé. Actualise le dossier.".into());
                            }
                            reveal(&entry.path)
                        })
                        .err();
                }
            } else if self.scan.is_some() {
                ui.spinner();
            } else if self
                .files
                .iter()
                .any(|f| f.model() && f.path.file_stem().is_some_and(|s| s == asset.name()))
            {
                ui.colored_label(
                    WARN,
                    "Autre version disponible. Compare-la avant de remplacer cet acteur.",
                );
            } else {
                ui.weak("Source absente du dossier. La version du projet reste disponible.");
            }
            if self.scan.is_none()
                && let Some(root) = self.root.clone()
                && ui.small_button("Revérifier la source").clicked()
            {
                self.start(root, false);
            }
            if ui
                .button(crate::studio::theme::label(
                    ui.ctx(),
                    "Relier un dossier…",
                    "Relink folder…",
                ))
                .clicked()
                && let Some(dir) = rfd::FileDialog::new().pick_folder()
            {
                self.start(dir, true)
            }
            if let Some(e) = &self.error {
                ui.colored_label(WARN, e);
            }
        });
    }

    pub(in crate::stage::performance) fn panel(&mut self, ui: &mut egui::Ui) -> Option<LocalModel> {
        let mut picked = None;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.scan.is_none(),
                    egui::Button::new(theme::label(ui.ctx(), "Ouvrir un dossier…", "Open folder…")),
                )
                .clicked()
                && let Some(root) = rfd::FileDialog::new().pick_folder()
            {
                self.query.clear();
                self.start(root, true);
            }
            if self.scan.is_none()
                && let Some(root) = self.root.clone()
                && ui
                    .small_button(crate::studio::theme::label(
                        ui.ctx(),
                        "Actualiser",
                        "Refresh",
                    ))
                    .clicked()
            {
                self.start(root, true)
            }
        });
        if let Some(e) = &self.error {
            ui.colored_label(WARN, e);
        }
        if self.scan.is_some() {
            ui.spinner();
            return None;
        }
        let Some(root) = &self.root else {
            ui.weak(crate::studio::theme::label(
                ui.ctx(),
                "Aucun dossier lié. Ouvre un dossier ou importe un fichier .bbmodel.",
                "Open a folder or import a .bbmodel file.",
            ));
            return None;
        };
        ui.strong(
            root.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .as_ref(),
        )
        .on_hover_text(root.display().to_string());
        ui.horizontal_wrapped(|ui| {
            for (kind, name) in [
                (
                    Kind::Tree,
                    crate::studio::theme::label(ui.ctx(), "Dossiers", "Folders"),
                ),
                (
                    Kind::Models,
                    crate::studio::theme::label(ui.ctx(), "Personnages", "Characters"),
                ),
                (
                    Kind::Props,
                    crate::studio::theme::label(ui.ctx(), "Objets", "Props"),
                ),
                (Kind::Clips, "Animations"),
                (Kind::Audio, "Audio"),
                (Kind::Images, "Images"),
            ] {
                ui.selectable_value(&mut self.category, kind, name);
            }
        });
        ui.add(
            egui::TextEdit::singleline(&mut self.query)
                .hint_text(crate::studio::theme::label(
                    ui.ctx(),
                    "Filtrer les ressources",
                    "Filter resources",
                ))
                .char_limit(64),
        );
        let q = self.query.to_lowercase();
        let kind = self.category;
        let mut rows = vec![];
        for file in &self.files {
            if !file.matches(kind) {
                continue;
            }
            if kind == Kind::Tree
                && q.is_empty()
                && file
                    .path
                    .ancestors()
                    .skip(1)
                    .any(|p| self.collapsed.contains(p))
            {
                continue;
            }
            let rel = file.path.strip_prefix(root).unwrap_or(&file.path);
            if kind == Kind::Clips {
                for (i, name) in file.clips.iter().enumerate() {
                    if name.to_lowercase().contains(&q) {
                        rows.push((file, Some(i), format!("{name} · {}", rel.display())))
                    }
                }
            } else if rel.to_string_lossy().to_lowercase().contains(&q) {
                let title = if kind == Kind::Tree {
                    let mark = if !file.folder {
                        ""
                    } else if self.collapsed.contains(&file.path) {
                        "▸ "
                    } else {
                        "▾ "
                    };
                    format!(
                        "{}{mark}{}",
                        "  ".repeat(rel.components().count().saturating_sub(1).min(10)),
                        file.path.file_name().unwrap_or_default().to_string_lossy()
                    )
                } else {
                    rel.display().to_string()
                };
                rows.push((file, None, title));
            }
            if rows.len() >= 4096 {
                break;
            }
        }
        if rows.is_empty() {
            ui.weak(crate::studio::theme::label(
                ui.ctx(),
                "Aucune ressource compatible.",
                "No compatible resources.",
            ));
        }
        let height = ui.spacing().interact_size.y;
        egui::ScrollArea::vertical().id_salt(("resources",kind as u8)).max_height(172.).show_rows(ui,height,rows.len(),|ui,range|{
            for (entry,clip,name) in &rows[range]{
                let row=ui.add_sized([ui.available_width(),height],egui::Button::new(name).truncate().sense(egui::Sense::click_and_drag())).on_hover_text(entry.issue.clone().unwrap_or_else(||entry.path.display().to_string()));
                row.context_menu(|ui|{
                    if ui.button(crate::studio::theme::label(ui.ctx(), "Afficher dans l’Explorateur", "Show in Explorer")).clicked(){self.error=reveal(&entry.path).err();ui.close();}
                    if ui.button(crate::studio::theme::label(ui.ctx(), "Copier le chemin", "Copy path")).clicked(){ui.ctx().copy_text(entry.path.display().to_string());ui.close();}
                });
                if let Some(digest)=entry.digest{
                    let model=LocalModel{path:entry.path.clone(),digest,prop:kind==Kind::Props,clip:*clip};
                    if row.drag_started(){
                        if let Some(i)=*clip{
                            row.dnd_set_drag_payload(crate::stage::performance::Resource::Clip{path:entry.path.clone(),digest,name:entry.clips[i].clone()});
                        }else{row.dnd_set_drag_payload(model.clone());}
                    }
                    if row.clicked(){picked=Some(model);}
                }else if !entry.folder&&row.drag_started()&&(entry.ext("wav")||entry.ext("png")){
                    row.dnd_set_drag_payload(crate::stage::performance::Resource::Media(entry.path.clone()));
                }else if entry.folder&&row.clicked(){
                    if !self.collapsed.remove(&entry.path){self.collapsed.insert(entry.path.clone());}
                }else if row.clicked(){self.error=entry.issue.clone().or_else(||Some("Utilise le menu contextuel pour retrouver ce fichier dans son dossier.".into()));}
            }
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
                .iter()
                .any(|e| e.path == root.join("Chouette.bbmodel") && e.clips.len() == 2)
        );
    }
}
