//! Saved scene evidence for the episode task. UI position is deliberately excluded.
use super::*;
use crate::project::{
    episode::{Beat, Source},
    relief::Terrain,
};

pub(crate) fn episode_source(project: &Project, frame: &crate::project::Frame) -> R<Source> {
    let rig = Rig::open(project, frame, View::default())?;
    let doc = Board::open(project, &rig, None)?.doc;
    let world = Terrain::read(project, &frame.dimension)?;
    let area = frame.footprint();
    let ground: Vec<_> = world
        .accepted
        .cells
        .iter()
        .filter(|c| crate::project::relief::inside(area, c.position))
        .collect();
    let bytes = serde_json::to_vec(&(&doc.cut, ground)).map_err(|_| "Montage illisible.")?;
    let beats = doc
        .cut
        .shots
        .iter()
        .enumerate()
        .map(|(i, shot)| {
            let start = doc.cut.start(i);
            Beat {
                title: shot.action.clone(),
                frames: shot.frames,
                shot: Some(shot.id),
                cues: shot
                    .cues
                    .iter()
                    .map(|c| {
                        format!(
                            "{} · i{}{}",
                            c.label,
                            c.absolute(start),
                            if c.locked { " · Verrouillé" } else { "" }
                        )
                    })
                    .collect(),
            }
        })
        .collect();
    Ok(Source {
        scope: doc.scope,
        revision: doc.revision,
        rig: rig.revision(),
        hash: Sha256::digest(bytes).into(),
        beats,
    })
}
