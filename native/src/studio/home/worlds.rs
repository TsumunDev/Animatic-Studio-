//! Standalone worlds are bookmarks in the local profile, never project files in a save.
use super::{Action, Home, Ui, WARN, canonical, catalog};
use crate::display_name;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    io,
    path::{Path, PathBuf},
};

const NAME: &str = "worlds-v1.json";
const MAX_WORLDS: usize = 96;
pub(in crate::studio) const MAX_EXTRAS: usize = 16;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct World {
    path: PathBuf,
    version: Option<String>,
    chunks: u64,
    pinned: bool,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Book {
    recent: Vec<World>,
    folders: Vec<PathBuf>,
}

fn invalid() -> io::Error {
    io::Error::other("Historique des mondes illisible.")
}
fn valid_path(path: &Path) -> bool {
    path.is_absolute()
        && path.as_os_str().len() <= 4096
        && !path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        && !path.to_string_lossy().chars().any(char::is_control)
}
impl Book {
    fn read(profile: &Path) -> io::Result<Self> {
        let book: Self = match catalog::read_json(&profile.join(NAME), 512 * 1024) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            result => result?,
        };
        book.validate()?;
        Ok(book)
    }
    fn validate(&self) -> io::Result<()> {
        if self.recent.len() > MAX_WORLDS
            || self.folders.len() > MAX_EXTRAS
            || self.recent.iter().any(|w| {
                !valid_path(&w.path)
                    || w.chunks == 0
                    || w.version
                        .as_ref()
                        .is_some_and(|v| v.len() > 128 || v.chars().any(char::is_control))
            })
            || self.folders.iter().any(|p| !valid_path(p))
        {
            return Err(invalid());
        }
        Ok(())
    }
    fn edit(profile: &Path, update: impl FnOnce(&mut Book) -> io::Result<()>) -> io::Result<Self> {
        catalog::edit_profile(profile, NAME, "worlds-v1.lock", Self::read, |b| {
            update(b)?;
            b.validate()
        })
    }
    fn remember(&mut self, path: PathBuf, version: Option<&str>, chunks: u64) -> io::Result<()> {
        let pinned = self.recent.iter().any(|w| w.path == path && w.pinned);
        self.recent.retain(|w| w.path != path);
        if self.recent.len() >= MAX_WORLDS {
            let i = self.recent.iter().rposition(|w| !w.pinned).ok_or_else(|| {
                io::Error::other("96 mondes épinglés. Détache un monde pour libérer une place.")
            })?;
            self.recent.remove(i);
        }
        let version = version
            .filter(|s| s.len() <= 128 && !s.chars().any(char::is_control))
            .map(str::to_owned);
        self.recent.insert(
            0,
            World {
                path,
                version,
                chunks,
                pinned,
            },
        );
        Ok(())
    }
}

fn settings() -> io::Result<PathBuf> {
    super::profile().ok_or_else(|| io::Error::other("Profil local indisponible."))
}
pub(in crate::studio) struct Sources {
    pub folders: Vec<PathBuf>,
    pub saved: Vec<PathBuf>,
}
pub(in crate::studio) fn sources() -> io::Result<Sources> {
    let mut book = Book::read(&settings()?)?;
    book.recent.sort_by_key(|w| !w.pinned);
    Ok(Sources {
        folders: book.folders,
        saved: book.recent.into_iter().map(|w| w.path).collect(),
    })
}
pub(in crate::studio) fn update_folders(add: Option<&Path>) -> io::Result<Vec<PathBuf>> {
    Ok(Book::edit(&settings()?, |book| {
        if let Some(p) = add {
            let path = canonical(p).map_err(|_| invalid())?;
            if !path.is_dir() {
                return Err(invalid());
            }
            if !book.folders.contains(&path) {
                book.folders.push(path);
            }
        } else {
            book.folders.clear();
        }
        Ok(())
    })?
    .folders)
}

#[derive(Default)]
pub(super) struct Shelf {
    book: Book,
    pub(super) views: super::resume::Views,
    pending: Option<(World, Option<PathBuf>)>,
    pub(super) offline: std::collections::BTreeSet<PathBuf>,
    error: Option<String>,
    expanded: bool,
    pub(super) covers: super::covers::Covers,
    pub(super) moved: Option<(PathBuf, PathBuf, String)>,
}

impl Home {
    pub(in crate::studio) fn resolve_map(
        &self,
        root: &Path,
        stamp: &Option<String>,
    ) -> Option<PathBuf> {
        let w = self.worlds.book.recent.iter().find(|w| w.path == root)?;
        (w.path.is_dir() && super::resume::stamp(&w.path) == *stamp).then(|| w.path.clone())
    }
    pub(in crate::studio) fn return_from_world(
        &mut self,
        root: &Path,
        version: Option<&str>,
        chunks: u64,
    ) {
        self.filter = super::Filter::All;
        self.query.clear();
        self.world_query.clear();
        self.cursor = None;
        self.reveal_world = true;
        self.worlds.expanded = false;
        if let Err(e) = self.remember_world(root, version, chunks) {
            self.worlds.error = Some(format!("Carte non enregistrée · {e}"));
        }
    }
    pub(in crate::studio) fn remember_world(
        &mut self,
        root: &Path,
        version: Option<&str>,
        chunks: u64,
    ) -> io::Result<()> {
        self.init();
        let profile = self.profile.as_deref().ok_or_else(invalid)?;
        let path = canonical(root).map_err(|_| invalid())?;
        if !path.is_dir() {
            return Err(invalid());
        }
        self.worlds.book = Book::edit(profile, |b| b.remember(path, version, chunks))?;
        self.worlds.error = None;
        self.filter = super::Filter::All;
        self.query.clear();
        Ok(())
    }
}

fn parent_label(path: &Path, book: &Book) -> String {
    let mut parts = Vec::new();
    for dir in path.ancestors().skip(1) {
        parts.push(display_name(dir));
        let suffix = path
            .components()
            .rev()
            .take(parts.len() + 1)
            .collect::<Vec<_>>();
        if !book.recent.iter().any(|w| {
            w.path != path
                && w.path
                    .components()
                    .rev()
                    .take(parts.len() + 1)
                    .eq(suffix.iter().copied())
        }) {
            break;
        }
    }
    parts.reverse();
    parts.join(" / ")
}
impl Shelf {
    fn confirm(&mut self, ctx: &egui::Context, profile: &Path) {
        let Some((world, replacement)) = self.pending.clone() else {
            return;
        };
        let old = self.views.get(&world.path).cloned();
        let mut accept = false;
        let mut cancel = false;
        let response=egui::Modal::new(egui::Id::unique("world-link-confirm")).show(ctx,|ui|{
            ui.set_width((ctx.content_rect().width()-60.).clamp(170.,465.));
            ui.heading(display_name(&world.path));
            ui.add(egui::Label::new(world.path.display().to_string()).wrap());
            if let Some(new)=&replacement {
                ui.label("Nouveau dossier");
                ui.add(egui::Label::new(new.display().to_string()).wrap());
                ui.weak("Même empreinte de level.dat. Vérifie le dossier et la version avant de relier.");
                accept=ui.button("Relier la carte").clicked();
            }else{
                ui.label("La sauvegarde Minecraft restera sur disque.");
                accept=ui.button(egui::RichText::new("Retirer de la liste").color(WARN)).clicked();
            }
            cancel=ui.button("Annuler").clicked();
        });
        if cancel || response.should_close() {
            self.pending = None;
            return;
        }
        if !accept {
            return;
        }
        self.pending = None;
        let result = Book::edit(profile, |b| {
            let i = b.recent.iter().position(|w| *w == world).ok_or_else(|| {
                io::Error::other("Fiche modifiée ailleurs. Actualise la bibliothèque.")
            })?;
            if let Some(new) = &replacement {
                let expected = old.as_ref().ok_or_else(invalid)?;
                if b.recent.iter().any(|w| w.path == *new)
                    || super::resume::stamp(new).as_ref() != Some(&expected.digest)
                {
                    return Err(io::Error::other("Source différente ou déjà enregistrée."));
                }
                b.recent[i].path = new.clone();
            } else {
                b.recent.remove(i);
            }
            Ok(())
        });
        match result {
            Ok(book) => {
                self.offline = book
                    .recent
                    .iter()
                    .filter(|w| !w.path.is_dir())
                    .map(|w| w.path.clone())
                    .collect();
                self.book = book;
                let next = old.zip(replacement).map(|(mut v, new)| {
                    self.moved = Some((world.path.clone(), new.clone(), v.digest.clone()));
                    v.path = new;
                    v
                });
                match super::resume::Views::edit(profile, &world.path, next) {
                    Ok(views) => self.views = views,
                    Err(_) => {
                        self.error = Some("Lien modifié · vue de repérage indisponible.".into())
                    }
                }
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }
    pub(super) fn reload(&mut self, profile: &Path) {
        if let Ok(views) = super::resume::Views::read(profile) {
            self.views = views;
        }
        match Book::read(profile) {
            Ok(book) => {
                self.offline = book
                    .recent
                    .iter()
                    .filter(|w| !w.path.is_dir())
                    .map(|w| w.path.clone())
                    .collect();
                self.book = book;
                self.error = None;
            }
            Err(e) => self.error = Some(format!("Historique des mondes · {e}")),
        }
    }
    pub(super) fn latest(&self) -> Option<&Path> {
        self.book
            .recent
            .iter()
            .find(|w| !self.offline.contains(&w.path))
            .map(|w| w.path.as_path())
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        profile: Option<&Path>,
        query: &str,
        alphabetical: bool,
        action: &mut Option<Action>,
    ) -> bool {
        if let Some(profile) = profile {
            self.confirm(ui.ctx(), profile);
        }
        if let Some(e) = &self.error {
            ui.colored_label(WARN, e);
        }
        let mut list = self
            .book
            .recent
            .iter()
            .filter(|w| w.path.to_string_lossy().to_lowercase().contains(query))
            .collect::<Vec<_>>();
        if list.is_empty() {
            return false;
        }
        self.covers.pump(ui.ctx());
        if alphabetical {
            list.sort_by_key(|w| display_name(&w.path).to_lowercase());
        } else if list.len() > 1 {
            list[1..].sort_by_key(|w| !w.pinned);
        }
        if list.len() > 3 {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .small_button(if self.expanded {
                        "Réduire".to_owned()
                    } else {
                        format!("Voir les {}", list.len())
                    })
                    .clicked()
                {
                    self.expanded = !self.expanded;
                }
            });
        }
        let mut change = None;
        for w in list
            .into_iter()
            .take(if self.expanded { MAX_WORLDS } else { 3 })
        {
            ui.push_id(&w.path, |ui| {
                let label=display_name(&w.path);
                egui::Frame::group(ui.style()).inner_margin(10.).show(ui,|ui|{
                    ui.set_min_width(ui.available_width()-2.);
                    let offline=self.offline.contains(&w.path);
                    ui.horizontal_wrapped(|ui|{
                        let view=self.views.get(&w.path);
                        if let Some(v)=view && let Some((id,_))=self.covers.world(ui.ctx(),&w.path,&v.digest){
                            ui.image((id,egui::vec2(54.,54.)));
                        }
                        ui.vertical(|ui|{
                            ui.set_width((ui.available_width()-395.).clamp(200.,500.));
                            ui.add(egui::Label::new(egui::RichText::new(&label).strong().size(17.)).truncate())
                                .on_hover_text(w.path.display().to_string());
                            let dimension=view.map_or("Java",|v|match v.dimension.as_str(){
                                "minecraft:overworld"=>"Surface","minecraft:the_nether"=>"Nether","minecraft:the_end"=>"End",s=>s,
                            });
                            let line=format!("{dimension}  ·  {}  ·  {} chunks",w.version.as_deref().unwrap_or("Java"),w.chunks);
                            ui.add(egui::Label::new(egui::RichText::new(line).weak()).truncate())
                                .on_hover_text(parent_label(&w.path,&self.book));
                            if offline{ui.colored_label(WARN,"Source indisponible");}
                            else if view.is_some_and(|v|v.chunks.is_some()){ui.small("Sélection provisoire");}
                        });
                        if w.pinned{ui.weak("Épinglé");}
                        if ui.add_sized([162.,28.],egui::Button::new(crate::studio::theme::label(ui.ctx(), "Rouvrir la carte", "Reopen map")).fill(ui.visuals().selection.bg_fill))
                            .on_hover_text(w.path.display().to_string()).clicked(){
                            *action=Some(Action::ResumeWorld(w.path.clone()));
                        }
                        if ui.button(if w.pinned {crate::studio::theme::label(ui.ctx(), "Détacher", "Unpin")} else {crate::studio::theme::label(ui.ctx(), "Épingler le monde", "Pin world")})
                            .on_hover_text("Conserver ce monde dans la bibliothèque.").clicked(){
                            change=Some((w.clone(),!w.pinned));
                        }
                        ui.menu_button(if self.offline.contains(&w.path){"Relier…"}else{"…"}, |ui| {
                            if ui.button("Créer un projet depuis ce monde…").clicked(){
                                *action=Some(Action::ProjectFrom(w.path.clone()));ui.close();
                            }
                            if ui.button("Relier…").clicked(){
                                if let Some(new)=rfd::FileDialog::new().set_title("Même sauvegarde Java déplacée").pick_folder()
                                    && let Ok(new)=canonical(&new){
                                    if let Some(v)=self.views.get(&w.path) && super::resume::stamp(&new).as_ref()==Some(&v.digest) {
                                        self.pending=Some((w.clone(),Some(new)));
                                    }else{
                                        self.error=Some("Empreinte absente ou différente. Ouvre le monde séparément.".into());
                                    }
                                }
                                ui.close();
                            }
                        if ui
                            .button(eframe::egui::RichText::new("Retirer de la liste").color(WARN))
                            .on_hover_text(
                                "Oublie uniquement ce lien. La sauvegarde reste sur disque.",
                            )
                            .clicked()
                        {
                            self.pending=Some((w.clone(),None));
                            ui.close();
                        }
                    });
                });
                });
            });
        }
        if let (Some((target, pin)), Some(profile)) = (change, profile) {
            match Book::edit(profile, |b| {
                let world = b
                    .recent
                    .iter_mut()
                    .find(|w| **w == target)
                    .ok_or_else(invalid)?;
                world.pinned = pin;
                Ok(())
            }) {
                Ok(book) => {
                    self.book = book;
                    self.error = None;
                }
                Err(e) => self.error = Some(e.to_string()),
            }
        }
        ui.separator();
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{JobResult, Studio, Tools, WorldInfo};
    use eframe::egui;
    use std::{
        fs,
        time::{Duration, Instant},
    };
    fn app(profile: &Path) -> (Studio, egui::Context) {
        let ctx = egui::Context::default();
        let mut a = Studio::new(
            &eframe::CreationContext::_new_kittest(ctx.clone()),
            Default::default(),
        );
        a.home = Home {
            loaded: true,
            profile: Some(profile.to_owned()),
            ..Default::default()
        };
        a.home.worlds.reload(profile);
        (a, ctx)
    }
    fn tmp() -> PathBuf {
        let dir = std::env::temp_dir();
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = canonical(&dir)
            .unwrap()
            .join(format!("gx-worlds-{}-{id}", std::process::id()));
        fs::create_dir(&p).unwrap();
        p
    }

    fn draw(
        a: &mut Studio,
        ctx: &egui::Context,
        events: Vec<egui::Event>,
    ) -> Vec<(String, egui::Pos2)> {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280., 720.),
            )),
            events,
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            if a.at_home {
                a.landing(ui);
            } else {
                crate::studio::theme::top(ui, None, |ui| a.toolbar(ui));
            }
        });
        let labels = output
            .shapes
            .iter()
            .filter_map(|s| {
                if let egui::Shape::Text(t) = &s.shape {
                    let center = t.visual_bounding_rect().center();
                    if s.clip_rect.contains(center) {
                        return Some((t.galley.text().to_owned(), center));
                    }
                }
                None
            })
            .collect();
        output.drop_without_applying_deltas();
        labels
    }

    fn click(a: &mut Studio, ctx: &egui::Context, label: &str) {
        for _ in 0..3 {
            draw(a, ctx, vec![]);
        }
        let labels = draw(a, ctx, vec![]);
        let pos = labels
            .iter()
            .find(|(t, _)| t == label)
            .unwrap_or_else(|| panic!("Missing {label} {labels:?}"))
            .1;
        for pressed in [true, false] {
            draw(
                a,
                ctx,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
    }

    #[test]
    fn indexed_world_is_visible_after_restart_without_project_or_export() {
        let folder = tmp();
        let path = folder.join("world");
        fs::create_dir(&path).unwrap();
        let profile = folder.join("data");
        let (mut a, ctx) = app(&profile);
        a.world_root = Some(path.clone());
        let info = WorldInfo {
            stamp: None,
            level_map: Default::default(),
            version_name: Some("26.3".into()),
            dimensions: vec![crate::Dimension {
                id: "minecraft:overworld".into(),
                region_dir: path.join("region"),
                chunk_bounds: Some([-2, -2, 2, 2]),
                chunk_count: 25,
                regions: vec![],
            }],
        };
        a.tx.send(JobResult::World(
            a.revision.wrapping_add(1),
            Ok(info.clone()),
        ))
        .unwrap();
        a.tx.send(JobResult::World(a.revision, Err("broken".into())))
            .unwrap();
        a.pump(&ctx);
        assert!(a.home.worlds.book.recent.is_empty());
        a.tx.send(JobResult::World(a.revision, Ok(info))).unwrap();
        a.pump(&ctx);
        assert_eq!(a.home.worlds.book.recent.len(), 1);
        a.at_home = false;
        a.home.query = "other".into();
        a.home.filter = super::super::Filter::Archived;
        click(&mut a, &ctx, "Projets");
        assert!(a.at_home);
        click(&mut a, &ctx, "Épingler le monde");
        assert!(Book::read(&profile).unwrap().recent[0].pinned);
        drop(a);
        let (mut b, _) = app(&profile);
        let top = &b.home.worlds.book.recent[0];
        assert_eq!((&top.path, top.chunks), (&path, 25));
        assert!(b.home.book.entries.is_empty());
        Book::edit(&profile, |book| {
            book.recent[0].pinned = true;
            book.folders.push(folder.clone());
            Ok(())
        })
        .unwrap();
        b.home.remember_world(&path, None, 26).unwrap();
        let book = Book::read(&profile).unwrap();
        assert_eq!(book.recent.len(), 1);
        assert!(book.recent[0].pinned);
        assert_eq!(book.recent[0].chunks, 26);
        assert_eq!(book.folders.as_slice(), std::slice::from_ref(&folder));
        assert_eq!(fs::read_dir(&path).unwrap().count(), 0);
        assert!(!profile.join("projects-v2.json").exists());
        fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    fn names_reveal_only_the_differing_parents() {
        let mut b = Book::default();
        for name in ["A", "B"] {
            b.remember(PathBuf::from(name).join("saves").join("world"), None, 10)
                .unwrap();
        }
        assert_eq!(parent_label(&b.recent[0].path, &b), "B / saves");
    }
    #[test]
    fn invalid_history_and_full_pin_list_are_preserved() {
        let root = tmp();
        fs::write(root.join(NAME), b"broken").unwrap();
        assert!(Book::edit(&root, |_| Ok(())).is_err());
        assert_eq!(fs::read(root.join(NAME)).unwrap(), b"broken");
        let mut b = Book::default();
        for n in 0..MAX_WORLDS {
            b.remember(root.join(n.to_string()), None, 1).unwrap();
            b.recent[0].pinned = true;
        }
        assert!(b.remember(root.join("next"), None, 1).is_err());
        assert_eq!(b.recent.len(), MAX_WORLDS);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    #[ignore = "GX_WORLD closed Java save, GEONEXIS_BIN, GX_PIPELINE, unused GEONEXIS_PROFILE"]
    fn reopen_large_world_after_clean_exit() {
        let profile = settings().unwrap();
        assert!(!profile.exists());
        let path = |k| PathBuf::from(std::env::var_os(k).unwrap());
        let world = canonical(&path("GX_WORLD")).unwrap();
        let mut saved = None;
        for pass in 0..2 {
            let (mut a, ctx) = app(&profile);
            let chosen = if pass == 0 {
                world.clone()
            } else {
                let b = &a.home.worlds.book;
                assert_eq!(b.recent.len(), 1);
                assert_eq!(b.recent[0].path, world);
                b.recent[0].path.clone()
            };
            a.tools = Some(
                Tools::discover(
                    Some(path("GEONEXIS_BIN")),
                    None,
                    None,
                    Some(path("GX_PIPELINE")),
                )
                .unwrap(),
            );
            a.home.demos = catalog::demos();
            if pass == 0 {
                a.at_home = false;
                a.open_map(chosen, &ctx);
            } else {
                a.at_home = true;
                click(&mut a, &ctx, "Rouvrir la carte");
                assert!(!a.at_home && a.world_loading);
                assert_eq!(a.world_root.as_ref(), Some(&chosen));
            }
            let start = Instant::now();
            while a.world_loading {
                a.pump(&ctx);
                assert!(start.elapsed() < Duration::from_secs(180));
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(
                a.world.is_some() && a.desk.project.is_none(),
                "{}",
                a.notice.message
            );
            println!("GX_INDEX_MS {} {}", pass, start.elapsed().as_millis());
            assert!(a.home.book.entries.is_empty() && !a.exporting);
            let d = &a.dimensions[a.active_dimension];
            let [x, z, r, s] = d.chunk_bounds.unwrap();
            let cx = x + (r - x) / 2;
            let cz = z + (s - z) / 2;
            if pass == 0 {
                a.viewport.go_to_chunk(cx, cz);
                a.viewport.zoom_by(2.);
                a.set_selection(Some([cx, cz, cx, cz]), None);
                saved = Some((a.viewport.saved_view(), a.selected));
            } else {
                assert_eq!(saved, Some((a.viewport.saved_view(), a.selected)));
                println!("Restored centre, zoom and provisional crop: {saved:?}");
            }
            click(&mut a, &ctx, "Projets");
            assert!(a.at_home);
            let labels = draw(&mut a, &ctx, vec![]);
            assert!(
                labels
                    .iter()
                    .any(|(t, p)| t == "Rouvrir la carte" && p.y < 300.),
                "{labels:?}"
            );
            assert!(labels.iter().any(|(t, _)| t == &display_name(&world)));
            let book = Book::read(&profile).unwrap();
            assert_eq!(book.recent.len(), 1);
            println!(
                "world pass {}: {} indexed chunks, no export",
                pass + 1,
                book.recent[0].chunks
            );
        }
    }
}
