//! Durable, project-scoped checks. The worker never adopts a scene or take.
use super::{Project, R, atomic, canonical, read};
use crate::{backend::quiet_command, connector::presence, stage, stage::Checkpoint};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

const MAX_JOBS: usize = 32;
const FOLDER: &str = "studio-jobs-v1";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Status {
    Queued,
    Running,
    Ready,
    Stale,
    Failed,
    Cancelled,
    Interrupted,
}
impl Status {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Queued => "En attente",
            Self::Running => "Vérification en cours",
            Self::Ready => "Prêt pour la revue",
            Self::Stale => "Sources ou scène modifiées",
            Self::Failed => "Vérification impossible",
            Self::Cancelled => "Annulé",
            Self::Interrupted => "Calcul interrompu",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Record {
    pub id: String,
    request: String,
    pub status: Status,
    pub checkpoint: Checkpoint,
    attempt: u16,
    report: Option<Report>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Report {
    plan: String,
    chunks: [i32; 4],
    shots: usize,
    frames: u32,
}

fn request_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

fn digest(id: &str) -> bool {
    id.len() == 64
        && id
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

fn folder(project: &Project, create: bool) -> R<Option<PathBuf>> {
    let dir = project.root.join(FOLDER);
    match dir.symlink_metadata() {
        Ok(meta)
            if meta.is_dir() && !meta.is_symlink() && canonical(&dir).as_deref() == Ok(&dir) =>
        {
            Ok(Some(dir))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound && create => {
            if let Err(e) = fs::create_dir(&dir)
                && e.kind() != io::ErrorKind::AlreadyExists
            {
                return Err("Dossier de tâches indisponible.".into());
            }
            folder(project, false)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        _ => Err("Dossier de tâches invalide.".into()),
    }
}

fn lock(dir: &Path, name: &str) -> R<File> {
    let file =
        presence::file(&dir.join(name), true).map_err(|_| "Verrou de tâche indisponible.")?;
    file.try_lock()
        .map_err(|_| "Une tâche évolue déjà. Réessaie dans un instant.")?;
    Ok(file)
}

fn worker_queue(dir: &Path) -> R<File> {
    for _ in 0..50 {
        if let Ok(guard) = lock(dir, "queue.lock") {
            return Ok(guard);
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    Err("Registre de tâches occupé.".into())
}

fn load(dir: &Path, id: &str) -> R<Record> {
    if !digest(id) {
        return Err("Identifiant de tâche invalide.".into());
    }
    let file = dir.join(format!("{id}.json"));
    if canonical(&file).as_ref() != Ok(&file) {
        return Err("Tâche absente.".into());
    }
    let r: Record = read(&file)?;
    if r.id != id
        || !request_id(&r.request)
        || r.attempt == 0
        || !digest(&r.checkpoint.scope)
        || id != key(&r.request, &r.checkpoint)?
        || r.report.is_some() != (r.status == Status::Ready)
    {
        return Err("Enregistrement de tâche invalide.".into());
    }
    Ok(r)
}

fn list_records(dir: &Path) -> R<Vec<Record>> {
    let mut records = Vec::new();
    for entry in fs::read_dir(dir)
        .map_err(|_| "Tâches indisponibles.")?
        .take(MAX_JOBS * 3 + 2)
    {
        let path = entry.map_err(|_| "Tâche illisible.")?.path();
        if path.extension().is_some_and(|ext| ext == "json")
            && let Some(id) = path
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| digest(s))
        {
            records.push(load(dir, id)?);
        }
    }
    if records.len() > MAX_JOBS {
        return Err("Trop de tâches pour ce projet.".into());
    }
    Ok(records)
}

fn key(request: &str, scene: &Checkpoint) -> R<String> {
    let bytes = serde_json::to_vec(&(request, scene)).map_err(|_| "Portée de tâche invalide.")?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

fn save(dir: &Path, record: &Record) -> R<()> {
    let bytes = serde_json::to_vec(record).map_err(|_| "Tâche non sérialisable.")?;
    atomic(dir, &format!("{}.json", record.id), &bytes)
}

fn effective(dir: &Path, record: &mut Record) -> R<()> {
    if record.status == Status::Running {
        let marker = presence::file(&dir.join(format!("{}.run", record.id)), false)
            .map_err(|_| "Verrou de calcul illisible.")?;
        if marker.try_lock().is_ok() {
            record.status = Status::Interrupted;
        }
    }
    Ok(())
}

pub(crate) fn list(project: &Project) -> R<Vec<Record>> {
    let Some(dir) = folder(project, false)? else {
        return Ok(Vec::new());
    };
    let mut records = list_records(&dir)?;
    for record in &mut records {
        effective(&dir, record)?;
    }
    records.sort_by(|a, b| {
        b.checkpoint
            .revision
            .cmp(&a.checkpoint.revision)
            .then(a.id.cmp(&b.id))
    });
    Ok(records)
}

fn launch(project: &Project, id: &str) -> R<()> {
    let process = std::env::current_exe().map_err(|_| "Lanceur indisponible.")?;
    let executable = canonical(&process)?;
    if !executable.is_file() {
        return Err("Lanceur indisponible.".into());
    }
    let mut command = quiet_command(&executable);
    command
        .args(["--background-check", id, "--project"])
        .arg(&project.root);
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    command
        .spawn()
        .map(drop)
        .map_err(|_| "Le calcul indépendant n’a pas démarré.".into())
}

pub(crate) fn start(project: &Project, request: &str) -> R<Record> {
    submit(project, request, stage::checkpoint(project)?)
}

pub(crate) fn start_scoped(
    project: &Project,
    request: &str,
    map: u64,
    scope: &str,
    revision: u64,
) -> R<Record> {
    let checkpoint = stage::checkpoint(project)?;
    if checkpoint.map_revision != map
        || checkpoint.scope != scope
        || checkpoint.revision != revision
    {
        return Err(
            "La scène enregistrée a changé. Relis le contexte avant de lancer ce calcul.".into(),
        );
    }
    submit(project, request, checkpoint)
}

fn submit(project: &Project, request: &str, checkpoint: Checkpoint) -> R<Record> {
    if !request_id(request) {
        return Err("Identifiant de demande invalide.".into());
    }
    let dir = folder(project, true)?.ok_or("Dossier de tâches absent.")?;
    let _queue = lock(&dir, "queue.lock")?;
    let mut old = list_records(&dir)?;
    let id = key(request, &checkpoint)?;
    if let Some(record) = old.iter_mut().find(|r| r.request == request) {
        if record.id != id {
            return Err("La demande existante vise un autre état de la scène.".into());
        }
        effective(&dir, record)?;
        return Ok(record.clone());
    }
    if old.len() == MAX_JOBS {
        return Err("Le registre local des tâches est plein.".into());
    }
    for record in &mut old {
        effective(&dir, record)?;
        if record.checkpoint.scope == checkpoint.scope
            && matches!(record.status, Status::Running | Status::Queued)
        {
            return Err("Cette scène a déjà un calcul actif.".into());
        }
    }
    let mut record = Record {
        id,
        request: request.into(),
        status: Status::Queued,
        checkpoint,
        attempt: 1,
        report: None,
    };
    save(&dir, &record)?;
    if launch(project, &record.id).is_err() {
        record.status = Status::Failed;
        save(&dir, &record)?;
    }
    Ok(record)
}

pub(crate) fn restart(project: &Project, id: &str) -> R<Record> {
    let checkpoint = stage::checkpoint(project)?;
    let dir = folder(project, false)?.ok_or("Dossier de tâches absent.")?;
    let _queue = lock(&dir, "queue.lock")?;
    let mut record = load(&dir, id)?;
    effective(&dir, &mut record)?;
    if !matches!(
        record.status,
        Status::Queued | Status::Cancelled | Status::Interrupted | Status::Failed
    ) || record.checkpoint != checkpoint
        || !digest(id)
    {
        return Err("Cette tâche ne peut plus reprendre sur son état de départ.".into());
    }
    for mut item in list_records(&dir)?.into_iter().filter(|item| item.id != id) {
        effective(&dir, &mut item)?;
        if item.checkpoint.scope == checkpoint.scope
            && matches!(item.status, Status::Running | Status::Queued)
        {
            return Err("Cette scène a déjà un calcul actif.".into());
        }
    }
    record.attempt = record
        .attempt
        .checked_add(1)
        .ok_or("Nombre de reprises atteint.")?;
    record.status = Status::Queued;
    save(&dir, &record)?;
    if launch(project, id).is_err() {
        record.status = Status::Failed;
        save(&dir, &record)?;
    }
    Ok(record)
}

pub(crate) fn cancel(project: &Project, id: &str) -> R<Record> {
    let dir = folder(project, false)?.ok_or("Dossier de tâches absent.")?;
    let _queue = lock(&dir, "queue.lock")?;
    let mut record = load(&dir, id)?;
    if !matches!(record.status, Status::Queued | Status::Running) {
        return Err("Ce calcul n’est plus actif.".into());
    }
    record.status = Status::Cancelled;
    save(&dir, &record)?;
    Ok(record)
}

pub(crate) fn run(project: &Project, id: &str) -> R<()> {
    if !digest(id) {
        return Err("Identifiant de tâche invalide.".into());
    }
    let dir = folder(project, false)?.ok_or("Dossier de tâches absent.")?;
    let _running = lock(&dir, &format!("{id}.run"))?;
    let ticket = {
        let _queue = worker_queue(&dir)?;
        let mut record = load(&dir, id)?;
        if record.status != Status::Queued {
            return Ok(());
        }
        record.status = Status::Running;
        save(&dir, &record)?;
        record
    };
    let verified = (|| {
        if stage::checkpoint(project)? != ticket.checkpoint {
            return Ok(None);
        }
        let state = project.state()?;
        let frame = state.draft.ok_or("Cadre enregistré absent.")?;
        let plan = project.plan(ticket.checkpoint.map_revision, frame)?;
        if stage::checkpoint(project)? != ticket.checkpoint || project.inputs_changed(&plan)? {
            return Ok(None);
        }
        Ok::<_, String>(Some(Report {
            plan: plan.id,
            chunks: plan.frame.bounds(),
            shots: ticket.checkpoint.shots,
            frames: ticket.checkpoint.frames,
        }))
    })();
    let _queue = worker_queue(&dir)?;
    let mut record = load(&dir, id)?;
    if record.status == Status::Running && record.attempt == ticket.attempt {
        match verified {
            Ok(Some(report)) => {
                record.report = Some(report);
                record.status = Status::Ready;
            }
            Ok(None) => record.status = Status::Stale,
            Err(_) => record.status = Status::Failed,
        }
        save(&dir, &record)?;
    }
    Ok(())
}
