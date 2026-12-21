//! Opt-in image references outside the 1.5 storyboard schema.
mod colour;
mod sequence;
use colour::Media;
pub(in crate::stage::story) use sequence::ReturnDesk;
pub(super) use sequence::Scans;
#[cfg(test)]
mod tests;
use super::super::{Board, Document, Shot};
use super::*;
use crate::{
    project::{Project, atomic, canonical},
    stage::performance::Cast,
};
use serde::{Deserialize, Serialize};
use std::time::{Instant, SystemTime};

const INVALID: &str = "Empreinte de retour Blender illisible.";
const STALE: &str = "Retour périmé";
type Hash = [u8; 32];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::stage::story) struct Proof {
    pub(super) digest: Hash,
    modified: SystemTime,
    bytes: u64,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stamp {
    version: u8,
    binding: Hash,
    camera: Hash,
    animation: Hash,
    start: u32,
    frames: u32,
    png: Hash,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    media: Option<Media>,
}

fn hash<T: Serialize>(v: &T) -> Result<Hash, String> {
    Ok(Sha256::digest(serde_json::to_vec(v).map_err(|_| INVALID)?).into())
}

// Stable for sub-nanoblock JSON conversion noise in absolute positions.
fn position(p: [f64; 3]) -> [i64; 3] {
    p.map(|n| (n * 1_000_000.).round() as i64)
}

fn camera(shot: &Shot) -> Result<Hash, String> {
    let views: Vec<_> = shot
        .cameras()
        .map(|c| {
            let mut v = c.view;
            let eye = position(v.eye);
            v.eye = [0.; 3];
            (c.id, eye, v)
        })
        .collect();
    if let Some(composition) = shot.composition {
        hash(&(
            views,
            shot.tracking,
            composition,
            shot.interpolation,
            shot.path.iter().map(|k| k.at).collect::<Vec<_>>(),
        ))
    } else if let Some(tracking) = shot.tracking {
        hash(&(
            views,
            tracking,
            shot.interpolation,
            shot.path.iter().map(|k| k.at).collect::<Vec<_>>(),
        ))
    } else if shot.legacy_motion() {
        hash(&views)
    } else {
        hash(&(
            views,
            shot.interpolation,
            shot.path.iter().map(|k| k.at).collect::<Vec<_>>(),
        ))
    }
}

fn binding(doc: &Document, shot: &Shot, src: &Source) -> Result<Hash, String> {
    hash(&(&doc.scope, shot.id, &src.path))
}

fn name(key: Hash) -> String {
    format!("retour-{:x}.json", Sha256::digest(key))
}

fn load(root: &Path, key: Hash) -> Result<Option<Stamp>, String> {
    let path = root.join(name(key));
    match path.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Ok(m) if ordinary_file(&m) && m.len() <= 4096 && canonical(&path)? == path => {}
        _ => return Err(INVALID.into()),
    }
    let stamp: Stamp = crate::project::read(&path)?;
    if stamp.version != 1 || stamp.binding != key {
        return Err(INVALID.into());
    }
    Ok(Some(stamp))
}

struct Cached {
    key: Hash,
    at: Instant,
    value: Result<Option<(Stamp, Proof)>, String>,
}

#[derive(Default)]
pub(super) struct Checks {
    cast: Option<(Cast, Hash)>,
    entries: VecDeque<Cached>,
}

impl Checks {
    fn animation(&mut self, cast: &Cast) -> Result<Hash, String> {
        if let Some((old, digest)) = &self.cast
            && old == cast
        {
            return Ok(*digest);
        }
        let mut normalized = cast.clone();
        normalized.next = 0;
        for actor in &mut normalized.items {
            actor.name.clear();
            for key in &mut actor.keys {
                key.pos = position(key.pos).map(|n| n as f64 / 1_000_000.);
            }
        }
        let digest = hash(&normalized)?;
        self.cast = Some((cast.clone(), digest));
        Ok(digest)
    }

    fn check(
        &mut self,
        root: &Path,
        doc: &Document,
        index: usize,
    ) -> Result<Option<Proof>, String> {
        let shot = doc.cut.shots.get(index).ok_or(INVALID)?;
        let Some(src) = shot.source.as_ref().filter(|s| s.frames.is_none()) else {
            return Ok(None);
        };
        let key = binding(doc, shot, src)?;
        if let Some(hit) = self
            .entries
            .iter()
            .find(|e| e.key == key && e.at.elapsed() < Duration::from_secs(1))
        {
            let Some((stamp, proof)) = hit.value.clone()? else {
                return Ok(None);
            };
            return self.matches(&stamp, doc, index).map(|_| Some(proof));
        }
        let value: Result<Option<(Stamp, Proof)>, String> = (|| {
            let Some(stamp) = load(root, key)? else {
                return Ok(None);
            };
            let path = local_path(root, &src.frame_path(0)?)?;
            let meta = path.symlink_metadata().map_err(|_| UNREADABLE)?;
            if !ordinary_file(&meta) || meta.len() > MAX_FILE_BYTES {
                return Err(UNREADABLE.into());
            }
            let proof = Proof {
                digest: stamp.png,
                modified: meta.modified().map_err(|_| UNREADABLE)?,
                bytes: meta.len(),
            };
            Ok(Some((stamp, proof)))
        })();
        self.entries.retain(|entry| entry.key != key);
        self.entries.push_front(Cached {
            key,
            at: Instant::now(),
            value: value.clone(),
        });
        self.entries.truncate(CACHE_ITEMS);
        let Some((stamp, proof)) = value? else {
            return Ok(None);
        };
        self.matches(&stamp, doc, index)?;
        Ok(Some(proof))
    }

    fn matches(&mut self, stamp: &Stamp, doc: &Document, index: usize) -> Result<(), String> {
        let shot = &doc.cut.shots[index];
        let mut causes = Vec::new();
        if stamp.frames != shot.frames {
            causes.push("durée");
        }
        if stamp.start != doc.cut.start(index) {
            causes.push("début du plan");
        }
        if stamp.camera != camera(shot)? {
            causes.push("caméra");
        }
        if stamp.animation != self.animation(&doc.cut.cast)? {
            causes.push("animation ou décor de la scène");
        }
        if causes.is_empty() {
            Ok(())
        } else {
            Err(format!("{STALE} · {}", causes.join(", ")))
        }
    }
}

impl Board {
    pub(in crate::stage::story) fn remember_still(
        &mut self,
        p: &Project,
        index: usize,
    ) -> Result<(), String> {
        if self.pending || self.conflict || self.playing.is_some() {
            return Err(
                "Arrête la lecture et enregistre le plan avant de mémoriser le retour.".into(),
            );
        }
        let shot = self.doc.cut.shots.get(index).ok_or(INVALID)?;
        let src = shot
            .source
            .as_ref()
            .filter(|s| s.frames.is_none())
            .ok_or(INVALID)?;
        src.validate()?;
        let key = binding(&self.doc, shot, src)?;
        let bytes = read_png(&p.root, &src.frame_path(0)?)?;
        let (_, size) = resource_png(&bytes)?;
        if (size.x - size.y * shot.camera.view.aspect).abs() > 1. {
            return Err("Le format de l’image ne correspond pas au cadrage du plan.".into());
        }
        let stamp = Stamp {
            version: 1,
            binding: key,
            camera: camera(shot)?,
            animation: self.renders.checks.animation(&self.doc.cut.cast)?,
            start: self.doc.cut.start(index),
            frames: shot.frames,
            png: Sha256::digest(&bytes).into(),
            media: Some(Media::read(&bytes)?),
        };
        let _lock = p.lock_for_edit()?;
        p.state()?;
        if Self::read_revision(p, &self.doc.scope)? != self.doc.revision {
            return Err("Plan modifié ailleurs. Recharge avant de mémoriser.".into());
        }
        load(&p.root, key)?;
        atomic(
            &p.root,
            &name(key),
            &serde_json::to_vec(&stamp).map_err(|_| INVALID)?,
        )?;
        self.renders.clear();
        Ok(())
    }
}

impl Renders {
    pub(in crate::stage::story) fn paint_plan(
        &mut self,
        ui: &egui::Ui,
        rect: egui::Rect,
        root: &Path,
        doc: &Document,
        index: usize,
        local: u32,
    ) -> Result<bool, String> {
        let shot = doc.cut.shots.get(index).ok_or(INVALID)?;
        let Some(src) = &shot.source else {
            return Ok(false);
        };
        let offset = local.checked_add(shot.trim).ok_or(OUTSIDE_SEQUENCE)?;
        let proofs = if src.frames.is_some() {
            ui.ctx().request_repaint_after(Duration::from_secs(3));
            match self.sequence_state(root, doc, index, offset)? {
                sequence::State::Pending => {
                    ui.ctx().request_repaint_after(Duration::from_millis(100));
                    return Ok(false);
                }
                sequence::State::Legacy => [None; 2],
                sequence::State::Verified(pair) => pair,
            }
        } else {
            [self.checks.check(root, doc, index)?, None]
        };
        self.paint(ui, rect, root, src, offset, proofs)
    }

    pub(in crate::stage::story) fn status(
        &mut self,
        root: &Path,
        doc: &Document,
        index: usize,
    ) -> Result<String, String> {
        let shot = doc.cut.shots.get(index).ok_or(INVALID)?;
        if shot.source.as_ref().is_some_and(|s| s.frames.is_some()) {
            return Ok(match self.sequence_state(root, doc, index, shot.trim)? {
                sequence::State::Pending => "Vérification de la séquence…".into(),
                sequence::State::Legacy => "Séquence liée · non vérifiée".into(),
                sequence::State::Verified(_) => self.sequence_label(root, doc, index)?,
            });
        }
        let proof = self.checks.check(root, doc, index)?;
        let relative = shot.source.as_ref().ok_or(INVALID)?.frame_path(shot.trim)?;
        let Some((_, result)) = self
            .cache
            .iter()
            .find(|(k, _)| k.root == root && k.relative == relative && k.proof == proof)
        else {
            return Ok(if proof.is_some() {
                "Retour mémorisé · vérification du PNG…".into()
            } else {
                "Retour lié · non vérifié".into()
            });
        };
        result.as_ref().map_err(Clone::clone)?;
        Ok(if proof.is_some() {
            let key = binding(doc, shot, shot.source.as_ref().ok_or(INVALID)?)?;
            let media = self
                .checks
                .entries
                .iter()
                .find(|e| e.key == key)
                .and_then(|e| e.value.as_ref().ok()?.as_ref()?.0.media);
            format!(
                "Retour fixe · empreinte conforme{}",
                media
                    .map(|m| format!(" · {}", m.label()))
                    .unwrap_or_default()
            )
        } else {
            "Retour lié · non vérifié".into()
        })
    }
    pub(in crate::stage::story) fn recheck(&mut self) {
        self.clear();
    }
}

pub(in crate::stage::story) enum PanelInput {
    Stage,
    Pending,
    File(PathBuf, Option<Proof>),
}
impl PanelInput {
    pub(in crate::stage::story) fn load(self, root: &Path) -> Result<Pixels, String> {
        match self {
            Self::File(path, proof) => decode(root, &path, proof),
            _ => Err("Image de planche indisponible.".into()),
        }
    }
}
impl Renders {
    pub(in crate::stage::story) fn panel_input(
        &mut self,
        root: &Path,
        doc: &Document,
        panel: super::super::board_view::Panel,
    ) -> Result<PanelInput, String> {
        let shot = &doc.cut.shots[panel.shot];
        if let Some(src) = super::super::board_view::reference(shot, panel) {
            return Ok(PanelInput::File(src.frame_path(0)?, None));
        }
        let Some(src) = &shot.source else {
            return Ok(PanelInput::Stage);
        };
        let offset = panel.local.checked_add(shot.trim).ok_or(OUTSIDE_SEQUENCE)?;
        let proof = if src.frames.is_some() {
            match self.sequence_state(root, doc, panel.shot, offset)? {
                sequence::State::Pending => return Ok(PanelInput::Pending),
                sequence::State::Legacy => None,
                sequence::State::Verified(pair) => pair[0],
            }
        } else {
            self.checks.check(root, doc, panel.shot)?
        };
        Ok(PanelInput::File(src.frame_path(offset)?, proof))
    }
}
