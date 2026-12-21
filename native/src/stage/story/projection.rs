//! Read-only scene snapshots for an episode screening.
use super::*;
use crate::project::{
    Frame, episode,
    relief::{self, Revision},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Snapshot {
    pub(in crate::stage) cut: Cut,
    pub(in crate::stage) relief: Revision,
    pub scope: String,
    pub revision: u64,
    pub language: String,
    pub source: [u8; 32],
    pub inputs: (String, Option<String>, Vec<String>),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ShotView {
    pub id: u64,
    pub start: u32,
    pub duration: u32,
    pub title: String,
    pub framing: [u8; 32],
    pub aspect: f32,
}

impl Snapshot {
    pub(crate) fn pin(project: &Project, scene: &episode::Scene) -> R<Self> {
        let pinned = scene.source.as_ref().map_err(Clone::clone)?;
        let frame = &scene.frame;
        let rig = Rig::open(project, frame, View::default())?;
        let doc = Board::open(project, &rig, None)?.doc;
        let mut relief = relief::Terrain::read(project, &frame.dimension)?.accepted;
        relief
            .cells
            .retain(|c| relief::inside(frame.footprint(), c.position));
        let source = digest(&(&doc.cut, &relief.cells))?;
        if source != pinned.hash
            || rig.revision() != pinned.rig
            || doc.scope != pinned.scope
            || doc.cut.shots.is_empty()
        {
            return Err(format!(
                "Montage modifié depuis Orchestre · {}.",
                frame.slate.scene
            ));
        }
        let inputs = project.projection_inputs(frame)?;
        let language = doc.cut.language().to_owned();
        let mut cut = doc.cut;
        // The sealed view is the active saved language. Keep the second edit with its owner.
        cut.alternate = None;
        let result = Self {
            cut,
            relief,
            scope: doc.scope,
            revision: doc.revision,
            language,
            source,
            inputs,
        };
        result.validate(frame)?;
        Ok(result)
    }

    pub(crate) fn validate(&self, frame: &Frame) -> R<()> {
        if self.revision == 0
            || !matches!(self.language.as_str(), "FR" | "EN")
            || !crate::project::projection::valid_id(&self.scope)
            || !relief::valid(&self.relief.cells)
            || self
                .relief
                .cells
                .iter()
                .any(|c| !relief::inside(frame.footprint(), c.position))
            || self.cut.shots.is_empty()
        {
            return Err("Montage ou relief de projection invalide.".into());
        }
        self.cut.validate()
    }

    pub(crate) fn duration(&self) -> u32 {
        self.cut.total()
    }

    pub(crate) fn shot(&self, frame: u32) -> Option<ShotView> {
        let (i, _) = self.cut.locate(frame)?;
        self.shot_at(i)
    }

    pub(crate) fn shot_id(&self, id: u64) -> Option<ShotView> {
        self.shot_at(self.cut.shots.iter().position(|s| s.id == id)?)
    }

    fn shot_at(&self, i: usize) -> Option<ShotView> {
        let s = self.cut.shots.get(i)?;
        Some(ShotView {
            id: s.id,
            start: self.cut.start(i),
            duration: s.frames,
            title: s.action.clone(),
            framing: digest(&(
                &s.camera,
                &s.end,
                &s.path,
                s.interpolation,
                s.tracking,
                s.composition,
            ))
            .ok()?,
            aspect: s.camera.view.aspect,
        })
    }

    pub(crate) fn events(&self) -> Vec<(String, u32)> {
        let mut values: Vec<_> = self
            .cut
            .marks
            .iter()
            .map(|m| (m.name.clone(), m.at))
            .collect();
        for (i, shot) in self.cut.shots.iter().enumerate() {
            let at = self.cut.start(i);
            values.extend(shot.cues.iter().map(|c| (c.label.clone(), c.absolute(at))));
        }
        values.retain(|(label, at)| !label.is_empty() && *at < self.duration());
        values
    }
}

fn digest(data: &impl Serialize) -> R<[u8; 32]> {
    serde_json::to_vec(data)
        .map(|bytes| Sha256::digest(bytes).into())
        .map_err(|_| "Montage de projection illisible.".into())
}

#[derive(Default)]
pub(crate) struct Sound {
    player: audio::Audio,
}

impl Sound {
    pub(crate) fn stop(&mut self) {
        self.player.stop();
    }

    pub(crate) fn ready(&mut self) -> Option<Result<Instant, String>> {
        self.player.poll()
    }

    pub(crate) fn start(&mut self, project: &Project, snapshot: &Snapshot, from: u32) -> R<bool> {
        self.stop();
        let limit = snapshot.duration().min(from.saturating_add(120 * FPS));
        let mut cues = Vec::new();
        for (i, shot) in snapshot.cut.shots.iter().enumerate() {
            let start = snapshot.cut.start(i);
            for cue in &shot.cues {
                let frame = cue.absolute(start);
                if frame < limit && frame.saturating_add(audio::TAIL_FRAMES) > from {
                    cues.push((frame, cue.track, cue.file.clone()));
                }
            }
        }
        if cues.is_empty() {
            return Ok(false);
        }
        self.player.start(
            audio::mix::Preview {
                score: audio::mix::Score {
                    root: project.root.clone(),
                    gain: [100; 3],
                    cues,
                    frames: limit,
                },
                first: from,
                head: from,
                repeat: false,
            },
            [false; 3],
        )?;
        Ok(true)
    }
}
