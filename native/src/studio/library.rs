//! Read folder names on demand. Only the world selected by the user is indexed.
use crate::display_name;
use animatic_studio_engine::inventory::real_dir;
use eframe::egui;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    thread::JoinHandle,
};

use super::home::worlds::{self, MAX_EXTRAS};
const MAX_ENTRIES: usize = 4096;
const MAX_WORLDS: usize = 512;

#[derive(Default)]
struct Catalog {
    worlds: BTreeMap<PathBuf, String>,
    visited: usize,
    partial: bool,
}

// Each automatic path component must be a physical directory. Do not follow
// junctions from a launcher instance into another tree.
fn folder(root: &Path, parts: &[&str]) -> Option<PathBuf> {
    let mut path = root.to_owned();
    for part in parts {
        path.push(part);
        if !real_dir(&path) {
            return None;
        }
    }
    Some(path)
}

impl Catalog {
    fn children(&mut self, root: &Path) -> Vec<PathBuf> {
        let Ok(entries) = fs::read_dir(root) else {
            self.partial = true;
            return Vec::new();
        };
        let mut dirs = Vec::new();
        for entry in entries {
            if self.visited == MAX_ENTRIES {
                // A filesystem-dependent prefix would give an unstable list.
                self.partial = true;
                return Vec::new();
            }
            self.visited += 1;
            match entry {
                Ok(entry) if real_dir(&entry.path()) => dirs.push(entry.path()),
                Ok(_) => (),
                Err(_) => self.partial = true,
            }
        }
        dirs.sort();
        dirs
    }

    fn saves(&mut self, root: &Path, source: &str) {
        for path in self.children(root) {
            if self.worlds.len() == MAX_WORLDS {
                self.partial = true;
                break;
            }
            if fs::symlink_metadata(path.join("level.dat")).is_ok_and(|m| m.is_file())
                || real_dir(&path.join("region"))
                || real_dir(&path.join("dimensions"))
            {
                self.worlds.entry(path).or_insert_with(|| source.to_owned());
            }
        }
    }

    fn discover(appdata: Option<&Path>, extra: &[PathBuf]) -> Self {
        let mut out = Self::default();
        if let Some(base) = appdata {
            if let Some(root) = folder(base, &[".minecraft", "saves"]) {
                out.saves(&root, "Minecraft");
            }
            let modrinth: &[&[&str]] = &[&["saves"]];
            let prism: &[&[&str]] = &[&[".minecraft", "saves"], &["minecraft", "saves"]];
            for (name, profiles, layouts) in [
                ("ModrinthApp", "profiles", modrinth),
                ("PrismLauncher", "instances", prism),
            ] {
                let Some(root) = folder(base, &[name, profiles]) else {
                    continue;
                };
                for profile in out.children(&root) {
                    for layout in layouts {
                        if let Some(saves) = folder(&profile, layout) {
                            out.saves(&saves, &format!("{name} · {}", display_name(&profile)));
                        }
                    }
                }
            }
        }
        for dir in extra {
            if real_dir(dir)
                && crate::project::canonical(dir).as_deref().ok() == Some(dir.as_path())
            {
                out.saves(dir, &display_name(dir));
            }
        }
        out
    }
}

#[derive(Default)]
pub(crate) struct Library {
    open: bool,
    scan: Option<JoinHandle<Catalog>>,
    catalog: Catalog,
    extra: Vec<PathBuf>,
    saved: Vec<PathBuf>,
    error: Option<String>,
    query: String,
}

impl Library {
    pub(super) fn open(&mut self) {
        self.open = true;
        if self.scan.is_none() {
            match worlds::sources() {
                Ok(sources) => {
                    self.extra = sources.folders;
                    self.saved = sources.saved;
                    self.error = None;
                }
                Err(e) => self.error = Some(format!("Dossiers non chargés · {e}")),
            }
            let extra = self.extra.clone();
            self.scan = Some(std::thread::spawn(move || {
                let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
                Catalog::discover(appdata.as_deref(), &extra)
            }));
        }
    }

    pub(super) fn show(&mut self, ctx: &egui::Context) -> Option<PathBuf> {
        if !self.open {
            return None;
        }
        if self.scan.as_ref().is_some_and(JoinHandle::is_finished) {
            self.catalog = self
                .scan
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Catalog {
                    partial: true,
                    ..Default::default()
                });
        }
        let mut visible = true;
        let mut selected = None;
        egui::Window::new("Bibliothèque de mondes Java").open(&mut visible)
            .default_width(510.0).show(ctx, |ui| {
            ui.label("Minecraft, Modrinth et Prism Launcher · Ouvre une sauvegarde fermée.");
            if let Some(e)=&self.error {ui.colored_label(crate::WARN,e);}
            if self.scan.is_some() {
                ui.spinner();
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                return;
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Actualiser").clicked() {
                    self.open();
                }
                if ui.add_enabled(self.extra.len() < MAX_EXTRAS, egui::Button::new("+ Dossier de sauvegardes…")).clicked()
                    && let Some(path) = rfd::FileDialog::new().set_title("Dossier contenant les mondes").pick_folder()
                    && !self.extra.contains(&path)
                {
                    match worlds::update_folders(Some(&path)) {
                        Ok(_) => self.open(),
                        Err(e)=>self.error=Some(format!("Dossier non enregistré · {e}")),
                    }
                }
                if !self.extra.is_empty() && ui.button("Oublier les dossiers ajoutés").clicked() {
                    match worlds::update_folders(None) {
                        Ok(_) => self.open(),
                        Err(e)=>self.error=Some(format!("Dossiers conservés · {e}")),
                    }
                }
            });
            if self.catalog.partial {
                ui.label("Liste partielle. Dossier inaccessible ou limite de lecture atteinte. Utilise Monde… pour ouvrir directement une sauvegarde.");
            }
            ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Monde ou profil").char_limit(128));
            let query = self.query.trim().to_lowercase();
            egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                let mut found = false;
                for path in &self.saved {
                    if path.to_string_lossy().to_lowercase().contains(&query) {
                        let parent=path.parent().map(display_name).unwrap_or_default();
                        let title=format!("{} · Mes cartes · {parent}",display_name(path));
                        if ui.button(title).on_hover_text(path.display().to_string()).clicked() {
                            selected=Some(path.clone());
                        }
                        found=true;
                    }
                }
                if found {ui.separator();}
                for (path, source) in &self.catalog.worlds {
                    if self.saved.contains(path) {continue;}
                    let text = format!("{} · {source}", display_name(path));
                    if text.to_lowercase().contains(&query) {
                        found = true;
                        if ui.button(text).on_hover_text(path.display().to_string()).clicked() {
                            selected = Some(path.clone());
                        }
                    }
                }
                if !found {
                    ui.label("Aucun monde trouvé. Ajoute le dossier qui contient tes sauvegardes ou utilise Monde…");
                }
            });
        });
        self.open = visible && selected.is_none();
        selected
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_scans_only_direct_worlds_and_deduplicates_roots() {
        let tick = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap();
        let base = std::env::temp_dir().join(format!(
            "gx-library-{}-{}",
            std::process::id(),
            tick.as_nanos()
        ));
        fs::create_dir(&base).unwrap();
        let roots = [
            ".minecraft/saves",
            "ModrinthApp/profiles/test/saves",
            "PrismLauncher/instances/new/minecraft/saves",
            "PrismLauncher/instances/old/.minecraft/saves",
            "extra",
        ]
        .map(|p| base.join(p));
        for root in &roots {
            fs::create_dir_all(root.join("A/region")).unwrap();
            fs::create_dir_all(root.join("unrelated/nested/region")).unwrap();
        }
        fs::create_dir_all(roots[4].join("B/dimensions")).unwrap();
        fs::create_dir(roots[4].join("C")).unwrap();
        fs::write(roots[4].join("C/level.dat"), []).unwrap();
        let catalog = Catalog::discover(Some(&base), &[roots[4].clone(), roots[0].clone()]);
        let mut bounded = Catalog {
            visited: MAX_ENTRIES - 1,
            ..Default::default()
        };
        bounded.saves(&roots[4], "test");
        fs::remove_dir_all(&base).unwrap();
        assert!(bounded.partial && bounded.worlds.is_empty());
        assert!(!catalog.partial);
        assert_eq!(catalog.worlds.len(), 7);
        assert_eq!(catalog.worlds[&roots[0].join("A")], "Minecraft");
        assert_eq!(catalog.worlds[&roots[1].join("A")], "ModrinthApp · test");
        assert_eq!(catalog.worlds[&roots[2].join("A")], "PrismLauncher · new");
        assert_eq!(catalog.worlds[&roots[3].join("A")], "PrismLauncher · old");
    }
}
