//! A pinned script handoff and durable review results for its map scenes.
use super::{Frame, Project, R, atomic, canonical, geography, read};
use crate::{backend::quiet_command, connector::presence, stage};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const FOLDER: &str = "episode-work-v1";
const SCRIPT_LIMIT: usize = 64 * 1024;
const MAX_SCENES: usize = 12;
const MAX_PASSES: usize = 16;
const RECORD_LIMIT: u64 = 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Beat {
    pub title: String,
    pub frames: u32,
    pub shot: Option<u64>,
    pub cues: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Source {
    pub scope: String,
    pub revision: u64,
    pub rig: u64,
    pub hash: [u8; 32],
    pub beats: Vec<Beat>,
}

impl Source {
    pub(crate) fn same_scene(&self, other: &Self) -> bool {
        self.scope == other.scope && self.rig == other.rig && self.hash == other.hash
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Scene {
    pub id: u64,
    pub frame: Frame,
    pub excerpt: String,
    pub route_notes: Vec<String>,
    pub source: Result<Source, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Handoff {
    world: String,
    dimension: String,
    series: String,
    episode: String,
    instructions: String,
    script: String,
    scenes: Vec<Scene>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Status {
    Queued,
    Running,
    Ready,
    Interrupted,
    Cancelled,
    Failed,
}
impl Status {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Queued => "En attente",
            Self::Running => "En préparation",
            Self::Ready => "À revoir",
            Self::Interrupted => "Interrompu",
            Self::Cancelled => "Arrêté",
            Self::Failed => "Calcul indisponible",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum ResultScene {
    Pending,
    Review { beats: Vec<Beat>, sketch: bool },
    Conflict,
    Blocked { reason: String, beats: Vec<Beat> },
}
impl ResultScene {
    pub(crate) fn beats(&self) -> &[Beat] {
        match self {
            Self::Review { beats, .. } | Self::Blocked { beats, .. } => beats,
            _ => &[],
        }
    }
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::Pending => "En préparation",
            Self::Review { sketch: false, .. } => "À revoir",
            Self::Review { sketch: true, .. } => "À revoir · Esquisse",
            Self::Conflict => "Montage modifié",
            Self::Blocked { .. } => "Bloquée · Esquisse disponible",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pass {
    pub version: u8,
    pub id: String,
    input: Handoff,
    pub status: Status,
    pub results: Vec<ResultScene>,
    pub attempt: u16,
    created: u128,
}
impl Pass {
    pub(crate) fn scenes(&self) -> &[Scene] {
        &self.input.scenes
    }
    pub(crate) fn instructions(&self) -> &str {
        &self.input.instructions
    }

    pub(crate) fn summary(&self) -> serde_json::Value {
        let scenes = self.scenes().iter().zip(&self.results).map(|(scene, result)| serde_json::json!({
            "scene_id": scene.id, "scene": scene.frame.slate.scene, "status": result.label(),
            "source_revision": scene.source.as_ref().map(|source| source.revision).ok(), "frames": result.beats().iter().map(|b| u64::from(b.frames)).sum::<u64>()
        })).collect::<Vec<_>>();
        serde_json::json!({"id":self.id, "series":self.input.series, "episode":self.input.episode,
            "dimension":self.input.dimension,"status":self.status,"attempt":self.attempt,"scenes":scenes})
    }
    pub(crate) fn matches_episode(&self, dimension: &str, series: &str, episode: &str) -> bool {
        self.input.dimension == dimension
            && self.input.series == series
            && self.input.episode == episode
    }
}

fn clauses(script: &str) -> R<Vec<(&str, String)>> {
    if script.len() > SCRIPT_LIMIT
        || script
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err("Scénario trop volumineux ou illisible.".into());
    }
    let mut list: Vec<(&str, String)> = Vec::new();
    for line in script.lines() {
        if let Some(title) = line.strip_prefix("## ") {
            let title = title.trim();
            if title.is_empty()
                || title.len() > 160
                || list.len() >= MAX_SCENES
                || list.iter().any(|(t, _)| *t == title)
            {
                return Err("Utilise un titre de scène distinct pour chaque passage.".into());
            }
            list.push((title, String::new()));
        } else if let Some((_, body)) = list.last_mut() {
            if !body.is_empty() {
                body.push('\n');
            }
            body.push_str(line);
        }
    }
    if list.is_empty() || list.iter().any(|(_, text)| text.trim().is_empty()) {
        return Err(
            "Le scénario doit contenir au moins une scène « ## Nom de la scène » et son passage."
                .into(),
        );
    }
    for (_, body) in &mut list {
        *body = body.trim().into();
    }
    Ok(list)
}

fn digest(id: &str) -> bool {
    id.len() == 64
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn key(input: &Handoff) -> R<String> {
    serde_json::to_vec(input)
        .map(|v| format!("{:x}", Sha256::digest(v)))
        .map_err(|_| "Scénario non sérialisable.".into())
}
fn area(p: &Project, create: bool) -> R<Option<PathBuf>> {
    let path = p.root.join(FOLDER);
    match path.symlink_metadata() {
        Ok(m) if m.is_dir() && !m.is_symlink() && canonical(&path).as_ref() == Ok(&path) => {
            Ok(Some(path))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound && create => {
            if let Err(e) = fs::create_dir(&path)
                && e.kind() != io::ErrorKind::AlreadyExists
            {
                return Err("Dossier d’épisode indisponible.".into());
            }
            area(p, false)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        _ => Err("Dossier d’épisode invalide.".into()),
    }
}

fn lock(dir: &Path, name: &str) -> R<File> {
    let lock =
        presence::file(&dir.join(name), true).map_err(|_| "Verrou d’épisode indisponible.")?;
    lock.try_lock()
        .map_err(|_| "Une opération de l’épisode est en cours.")?;
    Ok(lock)
}
fn queue(dir: &Path) -> R<File> {
    for _ in 0..50 {
        if let Ok(guard) = lock(dir, "queue.lock") {
            return Ok(guard);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err("Registre d’épisode occupé.".into())
}

fn load(p: &Project, dir: &Path, id: &str) -> R<Pass> {
    if !digest(id) {
        return Err("Identifiant de passage invalide.".into());
    }
    let file = dir.join(format!("{id}.json"));
    if !file
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= RECORD_LIMIT)
        || canonical(&file).as_ref() != Ok(&file)
    {
        return Err("Passage d’épisode absent.".into());
    }
    let pass: Pass = read(&file)?;
    if pass.version != 1
        || pass.id != id
        || pass.attempt == 0
        || pass.created == 0
        || pass.input.world != p.binding.world_id
        || pass.input.scenes.len() != pass.results.len()
        || pass.input.scenes.is_empty()
        || pass.input.scenes.len() > MAX_SCENES
        || pass.id != key(&pass.input)?
        || clauses(&pass.input.script).is_err()
        || pass.input.scenes.iter().any(|s| {
            s.frame.dimension != pass.input.dimension
                || s.frame.slate.series != pass.input.series
                || s.frame.slate.episode != pass.input.episode
                || s.frame.clone().normalize().is_err()
                || s.source.as_ref().is_ok_and(|source| !digest(&source.scope))
        })
    {
        return Err("Registre d’épisode invalide.".into());
    }
    Ok(pass)
}
fn save(dir: &Path, pass: &Pass) -> R<()> {
    let bytes = serde_json::to_vec(pass).map_err(|_| "Passage non sérialisable.")?;
    if bytes.len() as u64 > RECORD_LIMIT {
        return Err("Passage d’épisode trop volumineux.".into());
    }
    atomic(dir, &format!("{}.json", pass.id), &bytes)
}
fn list_in(p: &Project, dir: &Path) -> R<Vec<Pass>> {
    let mut passes = Vec::new();
    for entry in fs::read_dir(dir)
        .map_err(|_| "Registre d’épisode indisponible.")?
        .take(MAX_PASSES * 3 + 2)
    {
        let path = entry.map_err(|_| "Passage illisible.")?.path();
        if path.extension().is_some_and(|ext| ext == "json")
            && let Some(id) = path
                .file_stem()
                .and_then(|v| v.to_str())
                .filter(|v| digest(v))
        {
            passes.push(load(p, dir, id)?);
        }
    }
    if passes.len() > MAX_PASSES {
        return Err("Trop de passages d’épisode.".into());
    }
    passes.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| a.id.cmp(&b.id)));
    Ok(passes)
}
fn effective(project: &Project, dir: &Path, pass: &mut Pass) -> R<()> {
    if pass.status == Status::Queued
        && fs::metadata(dir.join(format!("{}.json", pass.id)))
            .and_then(|meta| meta.modified())
            .is_ok_and(|modified| {
                modified
                    .elapsed()
                    .is_ok_and(|age| age > Duration::from_secs(30))
            })
    {
        pass.status = Status::Interrupted;
    } else if pass.status == Status::Running {
        let f = presence::file(&dir.join(format!("{}.run", pass.id)), false)
            .map_err(|_| "Verrou de passage illisible.")?;
        if f.try_lock().is_ok() {
            // The first read may predate the final write and release of the worker lease.
            *pass = load(project, dir, &pass.id)?;
            if pass.status == Status::Running {
                pass.status = Status::Interrupted;
            }
        }
    }
    Ok(())
}
pub(crate) fn list(p: &Project) -> R<Vec<Pass>> {
    let Some(dir) = area(p, false)? else {
        return Ok(Vec::new());
    };
    let mut passes = list_in(p, &dir)?;
    for pass in &mut passes {
        effective(p, &dir, pass)?;
    }
    Ok(passes)
}

fn launch(p: &Project, id: &str) -> R<()> {
    let path = std::env::current_exe().map_err(|_| "Lanceur indisponible.")?;
    quiet_command(&canonical(&path)?)
        .args(["--episode-work", id, "--project"])
        .arg(&p.root)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(drop)
        .map_err(|_| "Le passage indépendant n’a pas démarré.".into())
}

pub(crate) fn submit(
    project: &Project,
    dimension: &str,
    series: &str,
    episode: &str,
    geography_revision: u64,
    script: String,
    instructions: String,
) -> R<Pass> {
    let book = geography::Book::read(project)?;
    if book.revision != geography_revision || instructions.len() > 4096 {
        return Err(
            "Géographie modifiée ou indications trop longues. Vérifie la transmission.".into(),
        );
    }
    let mut scenes = Vec::new();
    for (name, excerpt) in clauses(&script)? {
        let mut matches = book
            .scope(dimension, series, episode)
            .filter(|s| s.frame.slate.scene == name);
        let scene = matches
            .next()
            .ok_or_else(|| format!("Cadre absent dans Carte pour « {name} »."))?;
        if matches.next().is_some() {
            return Err(format!("Plusieurs cadres pour « {name} »."));
        }
        let route_notes = book
            .routes
            .iter()
            .filter(|r| r.dimension == dimension && r.series == series && r.episode == episode)
            .flat_map(|r| {
                r.points
                    .iter()
                    .filter(|p| p.scene == Some(scene.id))
                    .map(|p| {
                        format!(
                            "{} · X {} Z {} · {}",
                            r.character, p.block[0], p.block[1], p.note
                        )
                    })
            })
            .take(32)
            .collect();
        scenes.push(Scene {
            id: scene.id,
            frame: scene.frame.clone(),
            excerpt,
            route_notes,
            source: stage::episode_source(project, &scene.frame),
        });
    }
    let input = Handoff {
        world: project.binding.world_id.clone(),
        dimension: dimension.into(),
        series: series.into(),
        episode: episode.into(),
        instructions,
        script,
        scenes,
    };
    let id = key(&input)?;
    let dir = area(project, true)?.ok_or("Registre d’épisode absent.")?;
    let _guard = queue(&dir)?;
    if geography::Book::read(project)?.revision != geography_revision {
        return Err("La carte a changé pendant la transmission.".into());
    }
    let mut passes = list_in(project, &dir)?;
    for old in &mut passes {
        effective(project, &dir, old)?;
        if old.id == id {
            return Ok(old.clone());
        }
        if old.matches_episode(dimension, series, episode)
            && matches!(old.status, Status::Running | Status::Queued)
        {
            return Err("Cet épisode prépare déjà un passage.".into());
        }
    }
    if passes.len() >= MAX_PASSES {
        return Err("Limite des 16 passages atteinte.".into());
    }
    let mut results = Vec::with_capacity(input.scenes.len());
    for scene in &input.scenes {
        let result = passes
            .iter()
            .filter(|old| {
                old.matches_episode(dimension, series, episode)
                    && old.input.instructions == input.instructions
            })
            .find_map(|old| {
                old.input
                    .scenes
                    .iter()
                    .position(|v| {
                        v.id == scene.id
                            && v.frame == scene.frame
                            && v.excerpt == scene.excerpt
                            && v.route_notes == scene.route_notes
                            && v.source.as_ref().is_ok_and(|previous| {
                                scene
                                    .source
                                    .as_ref()
                                    .is_ok_and(|current| previous.same_scene(current))
                            })
                    })
                    .and_then(|i| old.results.get(i))
                    .filter(|result| matches!(result, ResultScene::Review { .. }))
            })
            .cloned()
            .unwrap_or(ResultScene::Pending);
        results.push(result);
    }
    let mut pass = Pass {
        version: 1,
        id,
        input,
        status: Status::Queued,
        results,
        attempt: 1,
        created: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| "Horloge invalide.")?
            .as_millis(),
    };
    save(&dir, &pass)?;
    if launch(project, &pass.id).is_err() {
        pass.status = Status::Failed;
        save(&dir, &pass)?;
    }
    Ok(pass)
}

pub(crate) fn command(project: &Project, id: &str, restart: bool) -> R<Pass> {
    let dir = area(project, false)?.ok_or("Registre d’épisode absent.")?;
    let _guard = queue(&dir)?;
    let mut pass = load(project, &dir, id)?;
    effective(project, &dir, &mut pass)?;
    if restart
        && matches!(
            pass.status,
            Status::Interrupted | Status::Cancelled | Status::Failed
        )
    {
        let _worker = lock(&dir, &format!("{id}.run"))?;
        for mut other in list_in(project, &dir)? {
            if other.id != pass.id
                && other.matches_episode(
                    &pass.input.dimension,
                    &pass.input.series,
                    &pass.input.episode,
                )
            {
                effective(project, &dir, &mut other)?;
                if matches!(other.status, Status::Running | Status::Queued) {
                    return Err("Cet épisode prépare déjà un passage.".into());
                }
            }
        }
        pass.attempt = pass.attempt.checked_add(1).ok_or("Trop de reprises.")?;
        pass.status = Status::Queued;
    } else if !restart && matches!(pass.status, Status::Running | Status::Queued) {
        pass.status = Status::Cancelled;
    } else {
        return Err("Ce passage n’est pas dans un état compatible.".into());
    }
    save(&dir, &pass)?;
    if restart && launch(project, id).is_err() {
        pass.status = Status::Failed;
        save(&dir, &pass)?;
    }
    Ok(pass)
}

fn sketch(text: &str) -> Vec<Beat> {
    text.lines()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .take(32)
        .map(|v| Beat {
            title: v.chars().take(360).collect(),
            frames: 72,
            shot: None,
            cues: vec![],
        })
        .collect()
}

fn source_matches(project: &Project, scene: &Scene) -> bool {
    geography::Book::read(project).is_ok_and(|book| {
        book.scenes
            .iter()
            .any(|entry| entry.id == scene.id && entry.frame == scene.frame)
    }) && scene.source.as_ref().ok().is_none_or(|pinned| {
        stage::episode_source(project, &scene.frame).is_ok_and(|now| now.same_scene(pinned))
    })
}

fn prepare(project: &Project, scene: &Scene) -> ResultScene {
    let fallback = || sketch(&scene.excerpt);
    let source = match &scene.source {
        Ok(source) => source,
        Err(reason) => {
            return ResultScene::Blocked {
                reason: reason.clone(),
                beats: fallback(),
            };
        }
    };
    match stage::episode_source(project, &scene.frame) {
        Ok(now) if !now.same_scene(source) => ResultScene::Conflict,
        Err(reason) => ResultScene::Blocked {
            reason,
            beats: fallback(),
        },
        Ok(now) => {
            let check = project.region(&scene.frame.dimension).and_then(|path| {
                let [x, z, end_x, end_z] = scene.frame.bounds();
                // Confirm every selected chunk before exposing a terrain-backed scene.
                for (cx, cz) in (z..=end_z).flat_map(|cz| (x..=end_x).map(move |cx| (cx, cz))) {
                    if !animatic_studio_engine::world::read_chunk(path, cx, cz)
                        .is_ok_and(|chunk| chunk.is_some())
                    {
                        return Err(format!("Terrain indisponible · chunk X {cx} / Z {cz}."));
                    }
                }
                Ok(())
            });
            match check {
                Err(reason) => ResultScene::Blocked {
                    reason,
                    beats: fallback(),
                },
                Ok(()) if now.beats.is_empty() => ResultScene::Review {
                    beats: fallback(),
                    sketch: true,
                },
                Ok(()) => ResultScene::Review {
                    beats: now.beats,
                    sketch: false,
                },
            }
        }
    }
}

pub(crate) fn run(p: &Project, id: &str) -> R<()> {
    if !digest(id) {
        return Err("Identifiant de passage invalide.".into());
    }
    let dir = area(p, false)?.ok_or("Registre d’épisode absent.")?;
    let _running = lock(&dir, &format!("{id}.run"))?;
    let ticket = {
        let _guard = queue(&dir)?;
        let mut pass = load(p, &dir, id)?;
        if pass.status != Status::Queued {
            return Ok(());
        }
        pass.status = Status::Running;
        save(&dir, &pass)?;
        pass
    };
    for (i, scene) in ticket.scenes().iter().enumerate() {
        {
            let _guard = queue(&dir)?;
            let pass = load(p, &dir, id)?;
            if pass.status != Status::Running || pass.attempt != ticket.attempt {
                return Ok(());
            }
        }
        let candidate = match &ticket.results[i] {
            ResultScene::Pending => prepare(p, scene),
            saved => saved.clone(),
        };
        let outcome = if source_matches(p, scene) {
            candidate
        } else {
            ResultScene::Conflict
        };
        let _guard = queue(&dir)?;
        let mut pass = load(p, &dir, id)?;
        if pass.status != Status::Running || pass.attempt != ticket.attempt {
            return Ok(());
        }
        pass.results[i] = outcome;
        save(&dir, &pass)?;
    }
    let _guard = queue(&dir)?;
    let mut pass = load(p, &dir, id)?;
    if pass.status == Status::Running && pass.attempt == ticket.attempt {
        pass.status = Status::Ready;
        save(&dir, &pass)?;
    }
    Ok(())
}
