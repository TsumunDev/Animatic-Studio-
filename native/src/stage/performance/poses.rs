//! Capture local bone orientations, never a world-space transform or a clip restart.
mod contact;
mod gesture;
mod panel;
mod storage;
#[cfg(test)]
mod tests;

use super::*;
use crate::stage::story::Board;
use sha2::{Digest, Sha256};

const INVALID: &str = "Pose illisible ou hors limites.";
const STALE: &str = "L’acteur, ses accessoires ou l’image ont changé. Reprends la comparaison.";
const INCOMPATIBLE: &str = "Squelette incompatible. Vérifie les noms, l’ordre, les parents, les pivots et les rotations de repos.";
const MAX_JOINTS: usize = 24;

#[derive(Default)]
pub(super) struct Shelf {
    name: String,
    query: String,
    message: String,
    rows: Option<Vec<storage::Row>>,
    pending: Option<Comparison>,
    gesture: gesture::Gesture,
    contact: Option<contact::Anchor>,
}

impl Shelf {
    pub(super) fn cancel(&mut self) {
        self.pending = None;
    }
    pub(super) fn comparing(&self) -> bool {
        self.pending.is_some()
    }
}

#[derive(Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
struct Saved {
    version: u8,
    name: String,
    source: String,
    skeleton: [u8; 32],
    rotations: Vec<V>,
}

fn signature(item: &Item) -> R<[u8; 32]> {
    if !item.actor() || !item.imported() {
        return Err("Choisis un acteur Blockbench.".into());
    }
    let rig = item.rig(0, 0.);
    let joints: Vec<_> = rig
        .bones
        .iter()
        .map(|b| (&b.name, b.parent, b.pivot, b.rotation))
        .collect();
    Ok(Sha256::digest(serde_json::to_vec(&joints).map_err(|_| INVALID)?).into())
}

fn visible_angles(item: &Item, frame: u32) -> Vec<V> {
    let key = item.sample(frame);
    let time = (i64::from(frame) - i64::from(key.start)) as f32 * key.speed / 24.;
    item.rig(key.clip, time)
        .bones
        .into_iter()
        .enumerate()
        .map(|(i, b)| {
            let added = key.angle(i);
            std::array::from_fn(|axis| b.rotation[axis] + added[axis])
        })
        .collect()
}

impl Saved {
    fn capture(item: &Item, frame: u32, name: &str) -> R<Self> {
        let pose = Self {
            version: 1,
            name: name.trim().into(),
            source: item.title().into(),
            skeleton: signature(item)?,
            rotations: visible_angles(item, frame),
        };
        pose.validate()?;
        Ok(pose)
    }

    fn validate(&self) -> R<()> {
        if self.version != 1
            || [&self.name, &self.source]
                .iter()
                .any(|s| s.trim().is_empty() || s.len() > 128 || s.chars().any(char::is_control))
            || !(1..=MAX_JOINTS).contains(&self.rotations.len())
            || self
                .rotations
                .iter()
                .flatten()
                .any(|n| !(-72_720. ..=72_720.).contains(n))
        {
            return Err(INVALID.into());
        }
        Ok(())
    }
}

#[derive(PartialEq)]
struct Context {
    frame: u32,
    duration: u32,
    shot: Option<(u64, u32, u32)>,
}
impl Context {
    fn current(board: &Board) -> Self {
        let frame = board.doc.pos.head;
        let cut = &board.doc.cut;
        let shot = cut
            .locate(frame)
            .map(|(index, offset)| (cut.shots[index].id, offset, cut.shots[index].frames));
        Self {
            frame,
            duration: cut.duration(),
            shot,
        }
    }
}

struct Comparison {
    label: String,
    before: Item,
    at: Context,
    props: Vec<(u64, Link, bool)>,
    rotations: Vec<(usize, V)>,
    held: Vec<Keyframe>,
    after: bool,
}

fn attached(cast: &Cast, id: u64) -> Vec<(u64, Link, bool)> {
    cast.items
        .iter()
        .filter_map(|i| {
            i.link
                .as_ref()
                .filter(|l| l.target == id)
                .map(|l| (i.id, l.clone(), i.locked))
        })
        .collect()
}

impl Comparison {
    #[cfg(test)]
    fn prepare(saved: &Saved, board: &Board, id: u64) -> R<Self> {
        Self::direct(saved, board, id, &gesture::Gesture::default())
    }

    fn direct(saved: &Saved, board: &Board, id: u64, gesture: &gesture::Gesture) -> R<Self> {
        saved.validate()?;
        let at = Context::current(board);
        let cast = &board.doc.cut.cast;
        let item = cast.items.iter().find(|i| i.id == id).ok_or(STALE)?;
        if board.playing.is_some() || !item.can_move_root() || at.frame >= at.duration {
            return Err(
                "Arrête la lecture et choisis un acteur visible, déverrouillé et indépendant."
                    .into(),
            );
        }
        if signature(item)? != saved.skeleton {
            return Err(INCOMPATIBLE.into());
        }
        let props = attached(cast, id);
        if props.iter().any(|(_, _, locked)| *locked) {
            return Err("Un accessoire lié est verrouillé.".into());
        }
        let current = visible_angles(item, at.frame);
        if current.len() != saved.rotations.len() {
            return Err(INCOMPATIBLE.into());
        }
        let key = item.sample(at.frame);
        if key.at != at.frame && item.keys.len() >= 256 {
            return Err("Cet acteur a déjà 256 clés.".into());
        }
        let targets = gesture.targets(item, &current, saved)?;
        let rotations = gesture::corrections(&key, &current, &targets);
        let held = gesture.hold(item, &at, &targets)?;
        if rotations.is_empty() && held.is_empty() {
            return Err("Les rotations de cette pose sont déjà en place.".into());
        }
        let added = held
            .iter()
            .filter(|k| item.keys.binary_search_by_key(&k.at, |v| v.at).is_err())
            .count()
            + usize::from(key.at != at.frame);
        if item.keys.len() + added > 256
            || cast.items.iter().map(|i| i.keys.len()).sum::<usize>() + added > 2048
        {
            return Err("Trop de clés pour maintenir ce geste. Réduis la durée.".into());
        }
        Ok(Self {
            label: saved.name.clone(),
            before: item.clone(),
            at,
            props,
            rotations,
            held,
            after: true,
        })
    }

    fn current(&self, board: &Board, selected: Option<u64>) -> bool {
        let cast = &board.doc.cut.cast;
        selected == Some(self.before.id)
            && board.playing.is_none()
            && Context::current(board) == self.at
            && cast.items.iter().any(|item| item == &self.before)
            && attached(cast, self.before.id) == self.props
    }

    fn preview(&self) -> RootPreview<'_> {
        let key = self.before.sample(self.at.frame);
        RootPreview {
            id: self.before.id,
            pos: key.pos,
            yaw: key.yaw,
            rotations: &self.rotations,
            scale: None,
        }
    }

    fn commit(self, board: &mut Board, selected: Option<u64>) -> R<()> {
        if !self.current(board, selected) {
            return Err(STALE.into());
        }
        board.edit(false, |cut, pos| {
            let item = cut
                .cast
                .items
                .iter_mut()
                .find(|i| i.id == self.before.id)
                .ok_or(STALE)?;
            if self.rotations.is_empty() {
                item.insert(item.sample(pos.head), pos.head);
            } else {
                item.set_articulated_pose_at(pos.head, None, &self.rotations)?;
            }
            for key in self.held {
                let at = key.at;
                item.insert(key, at);
            }
            Ok(())
        });
        Ok(())
    }
}
