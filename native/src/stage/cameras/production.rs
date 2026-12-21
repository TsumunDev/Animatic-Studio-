//! Inspect an explicit production, then revise selected cameras in a verified sibling.
use super::{continuity::WorkingCopy, *};
use serde::Deserialize;
use std::io::Write;

const STALE: &str = "La production ou le plan a changé. Relance l’examen.";
const MISSING: &str = "Production incomplète. Choisis le dossier plateau d’origine avec Cameras.blend, cameras.json, performance.json et production.json. Pour une ancienne prise, crée une nouvelle copie.";
const BRIDGE: &str = concat!(
    include_str!("import_shots.py"),
    "\n",
    include_str!("link_candidate.py"),
    "\n",
    include_str!("continuity.py"),
    "\n",
    include_str!("production.py"),
    "\nproduction_main()\n"
);

#[derive(Default)]
pub(in crate::stage) struct Panel {
    path: Option<PathBuf>,
    report: Option<Report>,
    history: Option<R<Vec<(PathBuf, String)>>>,
}

fn accepted(root: &Path) -> R<Vec<(PathBuf, String)>> {
    let mut list = Vec::new();
    for (i, entry) in fs::read_dir(root).map_err(|_| MISSING)?.enumerate() {
        if i >= 8192 {
            return Err("Trop de fichiers. Choisis directement le fichier Blender.".into());
        }
        let dir = entry.map_err(|_| MISSING)?.path();
        let Some(id) = dir
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_prefix("plateau-"))
            .and_then(|n| n.parse::<u128>().ok())
        else {
            continue;
        };
        if canonical(&dir).ok().as_ref() != Some(&dir) {
            continue;
        }
        let marker = dir.join("accepted-production.json");
        if regular(&marker, 4096).is_err() {
            continue;
        }
        let Ok(value) = crate::project::read::<serde_json::Value>(&marker) else {
            continue;
        };
        if value["version"] != 1
            || !value["sha256"]
                .as_str()
                .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            continue;
        }
        if let (Some(shot), Some(frame)) = (value["shot"].as_u64(), value["frame"].as_u64()) {
            list.push((
                id,
                dir.join("Cameras.blend"),
                format!("P{shot:02} · image {frame} · plateau-{id}"),
            ));
        }
    }
    list.sort_unstable_by_key(|row| std::cmp::Reverse(row.0));
    Ok(list
        .into_iter()
        .take(32)
        .map(|(_, path, label)| (path, label))
        .collect())
}

#[derive(Clone, PartialEq)]
struct At {
    revision: u64,
    registry: u64,
    origin: [i32; 3],
    head: u32,
    shot: u64,
    camera: u64,
    version: u64,
    aspect: f32,
}
impl At {
    fn new(live: &Live) -> Option<Self> {
        let doc = &live.board.doc;
        let head = doc.pos.head;
        let (index, _) = doc.cut.locate(head)?;
        let shot = &doc.cut.shots[index];
        Some(Self {
            revision: doc.revision,
            registry: live.rig.revision(),
            origin: live.floor.origin,
            head,
            shot: shot.id,
            camera: shot.camera.id,
            version: shot.camera.revision,
            aspect: shot.camera.view.aspect,
        })
    }
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Review {
    rows: Vec<String>,
    eligible: bool,
    choices: Vec<u64>,
    revision: u64,
    camera: u64,
    version: u64,
    start: u32,
    total: u32,
    aspect: f32,
}
impl Review {
    fn validate(&self, head: u32) -> R<()> {
        if self.rows.len() > 1200
            || self.choices.len() > 160
            || self
                .choices
                .iter()
                .enumerate()
                .any(|(i, k)| *k == 0 || self.choices[..i].contains(k))
            || self
                .rows
                .iter()
                .any(|row| row.len() > 1024 || row.chars().any(char::is_control))
            || self.start > head
            || head >= self.total
            || self.total > 4096
            || self.camera == 0
            || self.version == 0
            || !(0.2..=6.).contains(&self.aspect)
        {
            return Err(STALE.into());
        }
        Ok(())
    }
}

#[derive(Clone)]
pub(in crate::stage) struct Report {
    at: At,
    source: PathBuf,
    sha: String,
    source_files: [String; 5],
    candidate_files: Option<[String; 5]>,
    review: Review,
    candidate: Option<(PathBuf, String)>,
    accepted: bool,
    selected: Vec<u64>,
}

fn sidecars(path: &Path) -> R<[String; 5]> {
    let optional = |name: &str, limit| -> R<String> {
        let file = path.with_file_name(name);
        match file.symlink_metadata() {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
            Ok(_) => {
                regular(&file, limit)?;
                at_shot::digest(&file, limit)
            }
            Err(_) => Err(MISSING.into()),
        }
    };
    Ok([
        at_shot::digest(&path.with_file_name("cameras.json"), 256 << 10)?,
        at_shot::digest(&path.with_file_name("performance.json"), 64 << 20)?,
        at_shot::digest(&path.with_file_name("production.json"), 2 << 20)?,
        optional("terrain.gx", 160 << 20)?,
        optional("delivery.json", 2 << 20)?,
    ])
}

fn scope(bytes: &[u8]) -> R<serde_json::Value> {
    let data: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| MISSING)?;
    data.get("scope")
        .filter(|s| s.is_object())
        .cloned()
        .ok_or_else(|| MISSING.into())
}

fn regular(path: &Path, limit: u64) -> R<()> {
    if path
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && (1..=limit).contains(&m.len()))
        && canonical(path)? == path
    {
        Ok(())
    } else {
        Err(MISSING.into())
    }
}

struct Request {
    project: Project,
    rig: Rig,
    frame: Frame,
    at: At,
    source: PathBuf,
    prior: Option<Report>,
    bake: performance::Bake,
    accept: bool,
}

fn verify_board(job: &Request) -> R<()> {
    let rig = Rig::open(&job.project, &job.frame, job.rig.free)?;
    let board = story::Board::open(&job.project, &rig, None)?;
    if rig.revision() != job.at.registry
        || board.doc.revision != job.at.revision
        || board.doc.pos.head != job.at.head
    {
        return Err(STALE.into());
    }
    Ok(())
}

fn inspect(job: Request) -> R<at_shot::Done> {
    let p = &job.project;
    verify_board(&job)?;
    let registry = job.rig.snapshot()?;
    let work = WorkingCopy::open(&p.root, &job.source, &registry)?;
    regular(&work.path.with_file_name("production.json"), 2 << 20)?;
    regular(&work.path.with_file_name("performance.json"), 64 << 20)?;
    if scope(&work.cameras)? != scope(&registry)? {
        return Err(
            "Production d’une autre scène. Choisis le même épisode et le même lieu.".into(),
        );
    }
    let source_files = sidecars(&work.path)?;
    if let Some(prior) = &job.prior
        && (prior.sha != work.sha256
            || prior.source != work.path
            || prior.at != job.at
            || prior.source_files != source_files)
    {
        return Err(STALE.into());
    }
    if job.accept {
        let mut report = job.prior.clone().ok_or(STALE)?;
        let (path, sha) = report.candidate.as_ref().ok_or(STALE)?;
        let candidate = WorkingCopy::open(&p.root, path, &registry)?;
        if candidate.sha256 != *sha || Some(sidecars(path)?) != report.candidate_files {
            return Err(STALE.into());
        }
        let _guard = p.lock_for_edit()?;
        verify_board(&job)?;
        let marker = serde_json::json!({"version":1,"sha256":sha,"parent":report.sha,
            "shot":job.at.shot,"shots":report.selected,"frame":job.at.head,"scene_revision":job.at.revision});
        fs::File::create_new(path.with_file_name("accepted-production.json"))
            .and_then(|mut f| f.write_all(marker.to_string().as_bytes()))
            .map_err(|_| "Acceptation déjà enregistrée ou dossier inaccessible.")?;
        report.accepted = true;
        return Ok(at_shot::Done::Production(Box::new(report)));
    }
    let exe = p
        .tools
        .blender
        .as_deref()
        .ok_or("Sélectionne Blender dans Outils.")?;
    let id = crate::project::identity::load(&p.root)?.unwrap_or_else(|| "legacy".into());
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| STALE)?
        .as_nanos();
    let trial = job.prior.is_some();
    let dir = p.root.join(format!(
        "{}-{stamp}",
        if trial { "plateau" } else { "examen" }
    ));
    fs::create_dir(&dir).map_err(|_| "Impossible de créer un dossier de travail.")?;
    if canonical(&dir)? != dir {
        return Err(MISSING.into());
    }
    let result = (|| {
        if !job.bake.write(&dir.join("request.json"), p)? {
            return Err(STALE.into());
        }
        if trial {
            fs::File::create_new(dir.join("cameras.json"))
                .and_then(|mut f| f.write_all(&work.cameras))
                .map_err(|_| MISSING)?;
        }
        let script = dir.join("inspection.py");
        let mut opts = fs::OpenOptions::new();
        opts.create_new(true).write(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            opts.share_mode(1);
        }
        let mut handle = opts.open(&script).map_err(|_| MISSING)?;
        writeln!(
            handle,
            "{}\n{}",
            IMPORT.split_once("if __name__").unwrap().0,
            BRIDGE
        )
        .and_then(|_| handle.flush())
        .map_err(|_| MISSING)?;
        let run = |mode: &str, source: &Path, sha: &str| -> R<()> {
            let mut cmd = quiet_command(exe);
            cmd.args([
                "--background",
                "--factory-startup",
                "--disable-autoexec",
                "--offline-mode",
                "--python-exit-code",
                "1",
                "--python",
            ])
            .arg(&script)
            .arg("--")
            .arg(source)
            .arg(sha)
            .arg(&dir)
            .arg(job.at.shot.to_string())
            .arg(mode)
            .arg(&id)
            .arg(serde_json::json!(job.at.origin).to_string());
            if let Some(report) = &job.prior {
                cmd.arg(serde_json::json!(&report.selected).to_string());
            }
            let output = run_inner(cmd, "Examen Blender", 512 << 10, None)?;
            if !output
                .split(|&v| v == b'\n')
                .any(|line| line.strip_suffix(b"\r").unwrap_or(line) == b"GX_PRODUCTION_OK")
            {
                return Err("Production non vérifiée.".into());
            }
            Ok(())
        };
        run(
            if trial { "trial" } else { "inspect" },
            &work.path,
            &work.sha256,
        )?;
        let mut review: Review;
        let mut candidate = None;
        let mut candidate_files = None;
        if let Some(before) = &job.prior {
            let staged = dir.join(".Cameras.partial.blend");
            let path = dir.join("Cameras.blend");
            let sha = at_shot::digest(&staged, 8 << 30)?;
            let pinned = sidecars(&staged)?;
            if pinned[3] != source_files[3] || pinned[4].is_empty() {
                return Err(STALE.into());
            }
            run("verify", &staged, &sha)?;
            verify_board(&job)?;
            if at_shot::digest(&staged, 8 << 30)? != sha
                || sidecars(&staged)? != pinned
                || sidecars(&work.path)? != source_files
            {
                return Err(STALE.into());
            }
            fs::hard_link(&staged, &path).map_err(|_| "Destination occupée.")?;
            let _ = fs::remove_file(staged);
            candidate = Some((path, sha));
            candidate_files = Some(pinned);
            review = before.review.clone();
            if before.selected.contains(&job.at.shot) {
                review.camera = job.at.camera;
                review.version = job.at.version;
                review.aspect = job.at.aspect;
            }
            review.eligible = false;
        } else {
            let path = dir.join("review.json");
            regular(&path, 2 << 20)?;
            review = crate::project::read(&path)?;
        }
        review.validate(job.at.head)?;
        if !trial
            && let Ok(marker) = accepted_digest(&work.path)
            && marker != work.sha256
        {
            review.rows.insert(
                0,
                "Fichier modifié depuis son acceptation · examen des retouches actuelles.".into(),
            );
        }
        let selected = job
            .prior
            .as_ref()
            .map(|r| r.selected.clone())
            .unwrap_or_else(|| {
                if review.eligible && review.choices.contains(&job.at.shot) {
                    vec![job.at.shot]
                } else {
                    vec![]
                }
            });
        Ok(at_shot::Done::Production(Box::new(Report {
            selected,
            at: job.at.clone(),
            source: work.path.clone(),
            sha: work.sha256.clone(),
            source_files,
            candidate_files,
            review,
            candidate,
            accepted: false,
        })))
    })();
    for file in ["request.json", "inspection.py", "review.json"] {
        let _ = fs::remove_file(dir.join(file));
    }
    if !trial {
        let _ = fs::remove_dir(&dir);
    }
    result
}

fn accepted_digest(path: &Path) -> R<String> {
    let marker = path.with_file_name("accepted-production.json");
    regular(&marker, 4096)?;
    let value: serde_json::Value = crate::project::read(&marker)?;
    value["sha256"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| MISSING.into())
}

impl Report {
    fn open(&self, live: &Live) -> R<()> {
        let (path, hash) = self
            .candidate
            .as_ref()
            .map_or((&self.source, &self.sha), |(p, h)| (p, h));
        regular(path, 8 << 30)?;
        let blender = live.project.tools.blender.as_deref().ok_or(MISSING)?;
        let mut child = std::process::Command::new(canonical(blender)?)
            .args([
                "--factory-startup",
                "--disable-autoexec",
                "--offline-mode",
                "--python-exit-code",
                "1",
                "--python-expr",
                at_shot::OPEN,
                "--",
            ])
            .arg(path)
            .arg(hash)
            .args([
                (self.at.head + 1).to_string(),
                (self.review.start + 1).to_string(),
                self.review.total.to_string(),
                self.review.revision.to_string(),
                self.at.shot.to_string(),
                self.review.camera.to_string(),
                self.review.version.to_string(),
            ])
            .spawn()
            .map_err(|_| MISSING)?;
        thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

impl Live {
    pub(in crate::stage) fn production_result(&mut self, report: Report) {
        if At::new(self).as_ref() != Some(&report.at)
            || self.board.pending
            || self.dirty()
            || self.editor.production.path.as_ref() != Some(&report.source)
        {
            self.message(Err(STALE.into()));
            return;
        }
        self.failed = false;
        self.notice = if report.accepted {
            self.last_copy = report.candidate.as_ref().map(|(path, _)| path.clone());
            self.receipt = None;
            "Copie acceptée. Tu peux la retrouver après réouverture. La production précédente est intacte."
        } else if report.candidate.is_some() {
            "Essai rouvert et vérifié. Accepte ou conserve la production initiale."
        } else {
            "Examen de la production terminé."
        }
        .into();
        self.editor.production.report = Some(report);
    }

    pub(in crate::stage) fn production_panel(&mut self, ui: &mut egui::Ui) {
        let Some(at) = At::new(self) else {
            return;
        };
        let ready = self.transfer.is_none()
            && !self.dirty()
            && !self.board.pending
            && self.board.playing.is_none();
        let mut action = None;
        let mut open = false;
        let panel = &mut self.editor.production;
        ui.label(format!(
            "{} · P{:02} · image {} → {} · format {:.3}",
            self.frame.slate.scene,
            at.shot,
            at.head,
            at.head + 1,
            at.aspect
        ));
        ui.weak(format!(
            "Nouvelle destination · {} / plateau-… / Cameras.blend",
            self.project.root.display()
        ));
        ui.add_enabled_ui(ready,|ui|{
            if ui.button("Retrouver les 32 dernières copies acceptées").clicked(){panel.history=Some(accepted(&self.project.root));}
            match &panel.history {
                Some(Ok(list)) if list.is_empty()=>{ui.weak("Aucune copie acceptée retrouvée.");}
                Some(Ok(list))=>{egui::ScrollArea::vertical().id_salt("accepted_blends").max_height(100.).show(ui,|ui|{
                    for (path,label) in list {
                        if ui.small_button(label).on_hover_text("Réexaminer le fichier actuel, avec ses éventuelles retouches depuis l’acceptation").clicked(){
                            panel.path=Some(path.clone());panel.report=None;action=Some((None,false));
                        }
                    }
                });}
                Some(Err(e))=>{ui.weak(e);}
                _=>{}
            }
            if ui.button("Continuer une production…").on_hover_text("Choisis un Cameras.blend livré avec son manifeste. Enregistre d’abord les retouches Blender.").clicked()
                && let Some(path)=rfd::FileDialog::new().set_directory(&self.project.root).add_filter("Production Blender",&["blend"]).pick_file(){
                panel.path=Some(path);
                panel.report=None;
                action=Some((None,false));
            }
            let Some(path)=&panel.path else {return;};
            ui.label(path.display().to_string());
            if panel.report.is_none() {
                ui.weak("En cas de lien manquant, rétablis la bibliothèque du dossier takes et ses fichiers de contrôle, ou choisis une autre production.");
            }
            if ui.small_button("Relancer l’examen").clicked(){
                panel.report=None;
                action=Some((None,false));
            }
            let Some(report)=&mut panel.report else {return;};
            if report.at!=at {ui.colored_label(crate::WARN,STALE);return;}
            ui.label(format!("Production · format {:.3} · montage {} images",report.review.aspect,report.review.total));
            egui::ScrollArea::vertical().id_salt("production-delta").max_height(136.).show(ui,|ui|{
                for row in &report.review.rows {ui.label(row);}
            });
            ui.weak("Seules les caméras cochées seront reprises. Acteurs, terrain et autres plans restent dans leur version Blender.");
            if let Some((trial,_))=&report.candidate {
                ui.label(format!("Plans mis à jour · {:?}",report.selected));
                ui.label(format!("Essai vérifié · {}",trial.display()));
                if !report.accepted && ui.button("Accepter cette copie").clicked() {action=Some((Some(report.clone()),true));}
            } else if !report.review.choices.is_empty(){
                ui.horizontal_wrapped(|ui|{
                    for &id in &report.review.choices {
                        let mut checked=report.selected.contains(&id);
                        if ui.checkbox(&mut checked,format!("P{id:02}")).changed(){
                            if checked {report.selected.push(id)}else{report.selected.retain(|&v|v!=id)}
                        }
                    }
                });
                if ui.add_enabled(!report.selected.is_empty(),egui::Button::new("Essayer dans une copie")).clicked(){
                    action=Some((Some(report.clone()),false));
                }
            }
            let path=report.candidate.as_ref().map_or(&report.source,|(p,_)|p);
            open=ui.button(format!("Ouvrir P{:02} · Blender i{}",report.at.shot,report.at.head+1))
                .on_hover_text(format!("{} · caméra {} r{} · format {:.3}",path.display(),
                    report.review.camera,report.review.version,report.review.aspect)).clicked();
            if ui.button(if report.accepted {"Fermer l’examen"}else{"Conserver Blender · ignorer cet essai"}).clicked(){
                *panel=Panel::default();
            }
        });
        if !ready && panel.path.is_some() {
            ui.weak("Mets en pause et attends l’enregistrement du plateau.");
        }
        if open
            && let Some(report) = &self.editor.production.report
            && let Err(e) = report.open(self)
        {
            self.message(Err(e));
        }
        if let Some((prior, accept)) = action
            && let Some(source) = self.editor.production.path.clone()
        {
            let mut bake = performance::Bake::snapshot(&self.board, self.floor.origin);
            bake.terrain = Some(self.brush.source.clone());
            let job = Request {
                project: self.project.clone(),
                rig: self.rig.clone(),
                frame: self.frame.clone(),
                at,
                source,
                prior,
                bake,
                accept,
            };
            self.transfer = Some(thread::spawn(move || inspect(job)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn production_review_bounds_and_frame_mapping() {
        let mut review = Review {
            rows: vec![],
            eligible: true,
            choices: vec![1],
            revision: 1,
            camera: 1,
            version: 1,
            start: 32,
            total: 58,
            aspect: 9. / 16.,
        };
        assert!(review.validate(31).is_err());
        assert!(review.validate(32).is_ok());
        assert!(review.validate(57).is_ok());
        assert!(review.validate(58).is_err());
        review.aspect = f32::NAN;
        assert!(review.validate(32).is_err());
        review.aspect = 1.;
        review.choices.push(1);
        assert!(review.validate(32).is_err());
        review.choices[1] = 2;
        assert!(review.validate(32).is_ok());
        review.rows.push("x".repeat(1025));
        assert!(review.validate(32).is_err());
    }

    #[test]
    fn production_scope_requires_the_same_scene_even_in_the_same_location() {
        let a = scope(br#"{"scope":{"scene":"A","location":"Vallee"}}"#).unwrap();
        let b = scope(br#"{"scope":{"scene":"B","location":"Vallee"}}"#).unwrap();
        assert_ne!(a, b);
        assert!(scope(b"{}").is_err());
    }

    #[test]
    fn accepted_recovery_lists_only_marked_siblings_in_reverse_order() {
        let root = std::env::temp_dir().join(format!(
            "gx-history-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::create_dir(&root).unwrap();
        let root = canonical(&root).unwrap();
        for id in [1, 2, 10] {
            let dir = root.join(format!("plateau-{id}"));
            fs::create_dir(&dir).unwrap();
            if id != 2 {
                let marker =
                    serde_json::json!({"version":1,"sha256":"a".repeat(64),"frame":184,"shot":3});
                fs::write(dir.join("accepted-production.json"), marker.to_string()).unwrap();
            }
        }
        let found = accepted(&root).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].0, root.join("plateau-10/Cameras.blend"));
        assert_eq!(accepted_digest(&found[0].0).unwrap(), "a".repeat(64));
        for id in [1, 2, 10] {
            let dir = root.join(format!("plateau-{id}"));
            if id != 2 {
                fs::remove_file(dir.join("accepted-production.json")).unwrap();
            }
            fs::remove_dir(dir).unwrap();
        }
        fs::remove_dir(root).unwrap();
    }
}
