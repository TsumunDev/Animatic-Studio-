//! Episode review decisions are scoped to sealed screening versions.
use super::{Frame, Project, R, atomic, canonical, episode, read};
use crate::stage::projection::Snapshot;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{io, path::Path};

const BOOK_LIMIT: u64 = 512 * 1024;
const VERSION_LIMIT: u64 = 24 * 1024 * 1024;
const MAX_VERSIONS: usize = 8;
const MAX_NOTES: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Scope {
    pub dimension: String,
    pub series: String,
    pub episode: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Scene {
    pub id: u64,
    pub frame: Frame,
    pub image: Snapshot,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Version {
    pub id: String,
    pub pass: String,
    pub title: String,
    pub intent: String,
    world: String,
    scope: Scope,
    pub scenes: Vec<Scene>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Entry {
    pub id: String,
    pub pass: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) enum Anchor {
    Image { local: u32 },
    Event(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Note {
    pub id: u64,
    pub version: String,
    pub scene: u64,
    pub frame: u32,
    pub source: [u8; 32],
    pub anchor: Anchor,
    pub text: String,
    pub resolved: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Hold {
    pub version: String,
    pub scene: u64,
    pub shot: u64,
    pub digest: [u8; 32],
    pub duration: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Book {
    world: String,
    scope: Scope,
    pub revision: u64,
    next: u64,
    pub entries: Vec<Entry>,
    pub notes: Vec<Note>,
    pub holds: Vec<Hold>,
    pub approved: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum NoteFrame {
    Current(u32),
    Moved(u32),
    Stale,
}
impl NoteFrame {
    pub(crate) fn at(self) -> Option<u32> {
        match self {
            Self::Current(at) | Self::Moved(at) => Some(at),
            Self::Stale => None,
        }
    }
}

fn hash<T: Serialize>(value: &T) -> R<String> {
    serde_json::to_vec(value)
        .map(|v| format!("{:x}", Sha256::digest(v)))
        .map_err(|_| "Projection non sérialisable.".into())
}
pub(crate) fn valid_id(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn text(s: &str, max: usize, empty: bool) -> bool {
    (empty || !s.trim().is_empty())
        && s.len() <= max
        && !s.chars().any(|c| c.is_control() && c != '\n')
}
fn file<T: serde::de::DeserializeOwned>(root: &Path, name: &str, limit: u64) -> R<Option<T>> {
    let path = root.join(name);
    match path.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Ok(m) if m.is_file() && m.len() <= limit && canonical(&path)? == path => {
            read(&path).map(Some)
        }
        _ => Err("Registre de projection indisponible.".into()),
    }
}

impl Version {
    fn name(id: &str) -> String {
        format!("projection-version-{id}.json")
    }

    fn key(&self) -> R<String> {
        hash(&(
            &self.world,
            &self.scope,
            &self.pass,
            &self.title,
            &self.intent,
            &self.scenes,
        ))
    }

    pub(crate) fn read(project: &Project, scope: &Scope, id: &str) -> R<Self> {
        if !valid_id(id) {
            return Err("Identifiant de version invalide.".into());
        }
        let v: Self = file(&project.root, &Self::name(id), VERSION_LIMIT)?
            .ok_or("Version de projection introuvable.")?;
        if v.id != id
            || !valid_id(&v.pass)
            || v.world != project.binding.world_id
            || &v.scope != scope
            || v.scenes.is_empty()
            || v.scenes.len() > 12
            || !text(&v.title, 120, false)
            || !text(&v.intent, 1600, true)
            || v.key()? != id
        {
            return Err("Version de projection incompatible.".into());
        }
        let mut ids = std::collections::BTreeSet::new();
        for scene in &v.scenes {
            if scene.id == 0
                || !ids.insert(scene.id)
                || scene.frame.dimension != scope.dimension
                || scene.frame.slate.series != scope.series
                || scene.frame.slate.episode != scope.episode
                || scene.frame.clone().normalize().is_err()
            {
                return Err("Cadre de projection invalide.".into());
            }
            scene.image.validate(&scene.frame)?;
        }
        Ok(v)
    }

    pub(crate) fn duration(&self) -> u32 {
        self.scenes.iter().map(|s| s.image.duration()).sum()
    }
    pub(crate) fn locate(&self, mut frame: u32) -> Option<(&Scene, u32)> {
        for scene in &self.scenes {
            if frame < scene.image.duration() {
                return Some((scene, frame));
            }
            frame -= scene.image.duration();
        }
        None
    }
    pub(crate) fn find_scene(&self, id: u64) -> Option<(u32, &Scene)> {
        let mut at = 0;
        for scene in &self.scenes {
            if scene.id == id {
                return Some((at, scene));
            }
            at += scene.image.duration();
        }
        None
    }
    pub(crate) fn compare_frame(&self, other: &Self, at: u32) -> Option<u32> {
        let (source, local) = self.locate(at)?;
        let shot = source.image.shot(local)?;
        let (start, candidate) = other.find_scene(source.id)?;
        let target = candidate.image.shot_id(shot.id)?;
        Some(start + target.start + (local - shot.start).min(target.duration - 1))
    }

    pub(crate) fn resolve(&self, note: &Note) -> NoteFrame {
        let Some((start, scene)) = self.find_scene(note.scene) else {
            return NoteFrame::Stale;
        };
        if self.id == note.version || scene.image.source == note.source {
            return if note.frame < scene.image.duration() {
                NoteFrame::Current(start + note.frame)
            } else {
                NoteFrame::Stale
            };
        }
        let Anchor::Event(name) = &note.anchor else {
            return NoteFrame::Stale;
        };
        let events = scene.image.events();
        let mut matches = events.iter().filter(|(label, _)| label == name);
        match (matches.next(), matches.next()) {
            (Some((_, frame)), None) => NoteFrame::Moved(start + frame),
            _ => NoteFrame::Stale,
        }
    }

    pub(crate) fn holds_for(&self, hold: &Hold) -> R<()> {
        let (_, scene) = self
            .find_scene(hold.scene)
            .ok_or("Scène au cadrage gardé absente.")?;
        let shot = scene
            .image
            .shot_id(hold.shot)
            .ok_or("Plan au cadrage gardé absent.")?;
        if shot.framing != hold.digest {
            return Err("Cadrage gardé modifié.".into());
        }
        if shot.duration > hold.duration {
            return Err("Cadrage gardé · nouvelles images à revoir.".into());
        }
        Ok(())
    }
}

impl Book {
    fn name(project: &Project, scope: &Scope) -> R<String> {
        Ok(format!(
            "projection-{}.json",
            hash(&(&project.binding.world_id, scope))?
        ))
    }

    pub(crate) fn read(project: &Project, scope: &Scope) -> R<Self> {
        let name = Self::name(project, scope)?;
        let ledger = file::<Self>(&project.root, &name, BOOK_LIMIT)?.unwrap_or_else(|| Self {
            world: project.binding.world_id.clone(),
            scope: scope.clone(),
            revision: 0,
            next: 1,
            entries: Vec::new(),
            notes: Vec::new(),
            holds: Vec::new(),
            approved: None,
        });
        let mut versions = std::collections::BTreeSet::new();
        let mut notes = std::collections::BTreeSet::new();
        if ledger.world != project.binding.world_id
            || &ledger.scope != scope
            || ledger.next == 0
            || ledger.entries.len() > MAX_VERSIONS
            || ledger.notes.len() > MAX_NOTES
            || ledger.holds.len() > MAX_NOTES
            || ledger.entries.iter().any(|v| {
                !valid_id(&v.id)
                    || !valid_id(&v.pass)
                    || !text(&v.title, 120, false)
                    || !versions.insert(v.id.as_str())
            })
            || ledger.notes.iter().any(|n| {
                n.id == 0
                    || n.id >= ledger.next
                    || !notes.insert(n.id)
                    || !versions.contains(n.version.as_str())
                    || !text(&n.text, 1600, false)
            })
            || ledger
                .holds
                .iter()
                .any(|h| !versions.contains(h.version.as_str()) || h.duration == 0)
            || ledger
                .approved
                .as_ref()
                .is_some_and(|id| !versions.contains(id.as_str()))
        {
            return Err("Revue d’épisode invalide.".into());
        }
        Ok(ledger)
    }

    fn save(&mut self, project: &Project) -> R<()> {
        self.revision = self.revision.checked_add(1).ok_or("Trop de révisions.")?;
        let bytes = serde_json::to_vec(self).map_err(|_| "Revue illisible.")?;
        if bytes.len() as u64 > BOOK_LIMIT {
            return Err("Revue trop volumineuse.".into());
        }
        atomic(&project.root, &Self::name(project, &self.scope)?, &bytes)
    }

    pub(crate) fn add(
        project: &Project,
        scope: &Scope,
        pass: &episode::Pass,
        title: &str,
        intent: &str,
    ) -> R<(Self, Version)> {
        if !pass.matches_episode(&scope.dimension, &scope.series, &scope.episode)
            || pass.status != episode::Status::Ready
            || pass
                .results
                .iter()
                .any(|r| !matches!(r, episode::ResultScene::Review { sketch: false, .. }))
            || !text(title, 120, false)
            || !text(intent, 1600, true)
        {
            return Err(
                "Choisis un passage Orchestre avec les montages de toutes ses scènes.".into(),
            );
        }
        let mut scenes = Vec::new();
        for row in pass.scenes() {
            scenes.push(Scene {
                id: row.id,
                frame: row.frame.clone(),
                image: Snapshot::pin(project, row)?,
            });
        }
        let mut version = Version {
            id: String::new(),
            pass: pass.id.clone(),
            title: title.trim().into(),
            intent: intent.trim().into(),
            world: project.binding.world_id.clone(),
            scope: scope.clone(),
            scenes,
        };
        version.id = version.key()?;
        let _lock = project.lock_for_edit()?;
        let mut book = Self::read(project, scope)?;
        if book.entries.iter().any(|v| v.id == version.id) {
            return Ok((book, version));
        }
        if book.entries.len() == MAX_VERSIONS {
            return Err("Limite de huit versions d’épisode atteinte.".into());
        }
        let encoded = serde_json::to_vec(&version).map_err(|_| "Version illisible.")?;
        if encoded.len() as u64 > VERSION_LIMIT {
            return Err("Version d’épisode trop volumineuse.".into());
        }
        atomic(&project.root, &Version::name(&version.id), &encoded)?;
        book.entries.push(Entry {
            id: version.id.clone(),
            pass: version.pass.clone(),
            title: version.title.clone(),
        });
        book.save(project)?;
        Ok((book, version))
    }

    pub(crate) fn change(
        &self,
        project: &Project,
        edit: impl FnOnce(&mut Self) -> R<()>,
    ) -> R<Self> {
        let _lock = project.lock_for_edit()?;
        let mut book = Self::read(project, &self.scope)?;
        if book.revision != self.revision {
            return Err("Revue modifiée ailleurs · actualise la projection.".into());
        }
        edit(&mut book)?;
        book.save(project)?;
        Ok(book)
    }

    pub(crate) fn note(
        &mut self,
        v: &Version,
        at: u32,
        event: Option<String>,
        body: &str,
    ) -> R<()> {
        if self.notes.len() >= MAX_NOTES || !text(body, 1600, false) {
            return Err("Note vide ou hors limites.".into());
        }
        let (scene, frame) = v.locate(at).ok_or("Image absente de la projection.")?;
        let anchor = if let Some(name) = event {
            let hits: Vec<_> = scene
                .image
                .events()
                .into_iter()
                .filter(|(label, _)| label == &name)
                .collect();
            if hits.len() != 1 || hits[0].1 != frame {
                return Err("Repère de note ambigu ou déplacé.".into());
            }
            Anchor::Event(name)
        } else {
            Anchor::Image { local: frame }
        };
        self.notes.push(Note {
            id: self.next,
            version: v.id.clone(),
            scene: scene.id,
            frame,
            source: scene.image.source,
            anchor,
            text: body.trim().into(),
            resolved: false,
        });
        self.next = self.next.checked_add(1).ok_or("Trop de notes.")?;
        Ok(())
    }

    pub(crate) fn keep(&mut self, v: &Version, at: u32) -> R<()> {
        let (scene, local) = v.locate(at).ok_or("Image absente de la projection.")?;
        let shot = scene
            .image
            .shot(local)
            .ok_or("Plan de projection absent.")?;
        if self.holds.len() >= MAX_NOTES {
            return Err("Trop de cadrages gardés.".into());
        }
        if let Some(old) = self
            .holds
            .iter()
            .find(|h| h.scene == scene.id && h.shot == shot.id)
            && old.digest != shot.framing
        {
            return Err("Retire d’abord la décision de cadrage précédente.".into());
        }
        self.holds
            .retain(|h| h.scene != scene.id || h.shot != shot.id);
        self.holds.push(Hold {
            version: v.id.clone(),
            scene: scene.id,
            shot: shot.id,
            digest: shot.framing,
            duration: shot.duration,
        });
        Ok(())
    }

    pub(crate) fn approve(&mut self, v: &Version) -> R<()> {
        for h in &self.holds {
            v.holds_for(h)?;
        }
        self.approved = Some(v.id.clone());
        Ok(())
    }
}
