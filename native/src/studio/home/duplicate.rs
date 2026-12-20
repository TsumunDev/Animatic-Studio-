//! Copy only editable native records, never recurse into takes, media or worlds.
use super::{Entry, catalog, egui};
use crate::project::{self, R, State, canonical, identity};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::Write,
    path::{Path, PathBuf},
    thread::{self, JoinHandle},
};

#[derive(PartialEq)]
struct Plan {
    bytes: usize,
    count: usize,
    digest: [u8; 32],
}
fn included(name: &str) -> bool {
    name == "cover.png"
        || catalog::thumbnail_name(name)
        || ["cameras-", "storyboard-", "modele-", "decor-"]
            .iter()
            .any(|prefix| {
                name.strip_prefix(prefix)
                    .and_then(|s| s.strip_suffix(".json"))
                    .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            })
}
fn prepare(e: &Entry, dest: Option<(&Path, &Plan)>) -> R<Plan> {
    let root = &e.root;
    if !e.available() || identity::load(root)? != e.project_id {
        return Err("Carte à actualiser.".into());
    }
    let path = root.join("studio.lock");
    catalog::canonical_file(&path).map_err(|_| "Verrou invalide.")?;
    let lock = File::open(path).map_err(|_| "Verrou inaccessible.")?;
    lock.try_lock_shared().map_err(|_| "Projet occupé.")?;
    let binding = catalog::binding(root).map_err(|_| "Inscription illisible.")?;
    project::outside(root, &binding)?;
    if binding.world_id != e.world_id {
        return Err("Projet modifié.".into());
    }
    let mut state: State = project::read(&root.join("locations.json"))?;
    state.history.clear();
    state.proposal = None;
    let mut files = std::collections::BTreeMap::new();
    files.insert(
        "locations.json".to_owned(),
        serde_json::to_vec(&state).map_err(|_| "Registre invalide.")?,
    );
    files.insert(
        "geonexis.json".to_owned(),
        serde_json::to_vec(&binding).map_err(|_| "Sources invalides.")?,
    );
    let mut bytes = files.values().map(Vec::len).sum::<usize>();
    for (i, item) in root
        .read_dir()
        .map_err(|_| "Lecture impossible.")?
        .enumerate()
    {
        if i >= 4096 {
            return Err("Trop de fichiers.".into());
        }
        let name = item.map_err(|_| "Fichier inaccessible.")?.file_name();
        let Some(name) = name.to_str().filter(|n| included(n)) else {
            continue;
        };
        let data = catalog::read_bytes(&root.join(name), 8 << 20)
            .map_err(|_| "Fichier lié ou trop volumineux.")?;
        bytes += data.len();
        if bytes > 64 << 20 {
            return Err("Plus de 64 Mio de données natives.".into());
        }
        files.insert(name.to_owned(), data);
    }
    let mut hash = Sha256::new();
    for (name, data) in &files {
        hash.update(name.as_bytes());
        hash.update(Sha256::digest(data));
    }
    let plan = Plan {
        bytes,
        count: files.len(),
        digest: hash.finalize().into(),
    };
    if let Some((folder, expected)) = dest {
        if expected != &plan {
            return Err("Projet modifié. Recommence la comparaison.".into());
        }
        let target = canonical(folder)?;
        project::outside(&target, &binding)?;
        if target.starts_with(root)
            || target
                .read_dir()
                .map_err(|_| "Dossier inaccessible.")?
                .next()
                .is_some()
        {
            return Err("Choisis un dossier vide hors du projet.".into());
        }
        let write = |name: &str, data: &[u8]| -> R<()> {
            if canonical(&target)? != target {
                return Err("Dossier déplacé.".into());
            }
            let mut out =
                File::create_new(target.join(name)).map_err(|_| "Destination occupée.")?;
            out.write_all(data)
                .and_then(|_| out.sync_all())
                .map_err(|_| "Copie incomplète. Choisis un nouveau dossier.")?;
            Ok(())
        };
        write("studio.lock", &[])?;
        let registration = files.remove("geonexis.json").unwrap();
        for (name, data) in files {
            write(&name, &data)?;
        }
        write("geonexis.json", &registration)?;
        identity::assign(&target, &binding.world_id, None)?;
    }
    Ok(plan)
}
pub(super) struct Dialog {
    entry: Entry,
    job: Option<JoinHandle<R<Plan>>>,
    plan: Option<Plan>,
    dest: Option<PathBuf>,
    error: Option<String>,
}
impl Dialog {
    pub(super) fn new(e: &Entry) -> Self {
        let entry = e.clone();
        Self {
            entry: e.clone(),
            job: Some(thread::spawn(move || prepare(&entry, None))),
            plan: None,
            dest: None,
            error: None,
        }
    }
    pub(super) fn show(&mut self, ctx: &egui::Context) -> Option<Option<PathBuf>> {
        if self.job.as_ref().is_some_and(|j| j.is_finished()) {
            match self
                .job
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Copie interrompue.".into()))
            {
                Ok(_) if self.dest.is_some() => return Some(self.dest.take()),
                Ok(p) => self.plan = Some(p),
                Err(err) => self.error = Some(err),
            }
        }
        let mut close = false;
        let modal=egui::Modal::new(egui::Id::unique("duplicate-stage")).show(ctx,|ui|{
            ui.set_width((ctx.content_rect().width()-42.).clamp(160.,410.));
            ui.heading("Dupliquer la mise en scène");
            ui.strong(&self.entry.title);
            ui.separator();
            ui.label("Nouvelle identité · lieux, caméras, planches, acteurs, modèles et décors enregistrés.");
            ui.label("Monde Java, client et packs restent liés aux mêmes sources.");
            ui.colored_label(super::WARN,"Sans les prises Blender, les médias ni les propositions. Les sons et aperçus relatifs seront à replacer dans la copie.");
            if self.job.is_some(){ui.spinner();ctx.request_repaint_after(std::time::Duration::from_millis(100));}
            if let Some(err)=&self.error{ui.colored_label(super::WARN,err);}
            if let Some(p)=&self.plan{
                ui.monospace(format!("{} fichiers · {:.2} Mio",p.count,p.bytes as f64/1048576.));
                if ui.button("Copier dans un dossier vide…").clicked() && let Some(path)=rfd::FileDialog::new().pick_folder(){
                    self.dest=Some(path.clone());
                    let plan=self.plan.take().unwrap();
                    let entry=self.entry.clone();
                    self.job=Some(thread::spawn(move||prepare(&entry,Some((&path,&plan)))));
                }
            }
            if self.job.is_none(){close=ui.button("Fermer").clicked();}
        });
        (self.job.is_none() && (close || modal.should_close())).then_some(None)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_native_records_are_in_scope() {
        assert!(included(&format!("modele-{}.json", "b".repeat(64))));
        for x in [
            "level.dat",
            "identity-v1.json",
            "region",
            "scene.blend",
            "../cover.png",
            "storyboard-a.json",
        ] {
            assert!(!included(x));
        }
    }
    #[test]
    #[ignore = "GX_CAST_DEMO disposable project"]
    fn native_duplicate_preserves_sources() {
        let tools = crate::Tools::discover(
            None,
            None,
            None,
            std::env::var_os("GX_PIPELINE").map(PathBuf::from),
        )
        .unwrap();
        let p = project::Project::open(
            &PathBuf::from(std::env::var_os("GX_CAST_DEMO").unwrap()),
            tools,
        )
        .unwrap();
        let e = Entry::from_state(
            p.root.clone(),
            p.binding.world_id.clone(),
            &p.state().unwrap(),
            0,
        );
        let target = p.root.with_file_name("copy-native");
        std::fs::create_dir(&target).unwrap();
        let plan = prepare(&e, None).unwrap();
        prepare(&e, Some((&target, &plan))).unwrap();
        let copy = project::Project::open(&target, p.tools.clone()).unwrap();
        assert_eq!(copy.binding.world, p.binding.world);
        assert!(copy.state().unwrap().history.is_empty());
        assert!(!target.join("takes").exists());
        assert_ne!(identity::load(&target).unwrap(), e.project_id);
        assert!(prepare(&e, Some((&target, &plan))).is_err());
        let profile = target.with_file_name("relink-profile");
        let ctx = egui::Context::default();
        let mut home = super::super::Home {
            profile: Some(profile.clone()),
            loaded: true,
            ..Default::default()
        };
        home.remember(&copy, &copy.state().unwrap(), true);
        let mut pinned = home.book.entries[0].clone();
        pinned.pinned = true;
        pinned.title = "Épisode 4 · La vallée".into();
        home.book = catalog::Catalog::edit(&profile, |book| book.upsert(pinned.clone())).unwrap();
        let relocated = target.with_file_name("Vallée déplacée");
        std::fs::rename(&target, &relocated).unwrap();
        assert!(home.choose(p.root.clone(), Some(&pinned)).is_none());
        assert!(home.identity.is_none());
        assert!(home.choose(relocated.clone(), Some(&pinned)).is_none());
        let (candidate, old) = home.identity.take().unwrap();
        assert_eq!(candidate.root, relocated);
        home.relocate = Some((old.unwrap(), candidate.root));
        let moved = project::Project::open(&relocated, p.tools.clone()).unwrap();
        home.remember(&moved, &moved.state().unwrap(), true);
        let mut card = home.book.entries[0].clone();
        assert_eq!(card.root, relocated);
        assert!(card.pinned);
        assert_eq!(card.title, pinned.title);
        assert_eq!(card.project_id, pinned.project_id);
        assert_eq!(card.subtitle, pinned.subtitle);
        home.handle(&ctx, &card, super::super::CardAction::Archive);
        card = catalog::Catalog::read(&profile).unwrap().entries.remove(0);
        assert!(card.archived);
        home.handle(&ctx, &card, super::super::CardAction::Archive);
        let reopened = catalog::Catalog::read(&profile).unwrap();
        assert!(!reopened.entries[0].archived);
        assert!(reopened.entries[0].available());
    }
}
