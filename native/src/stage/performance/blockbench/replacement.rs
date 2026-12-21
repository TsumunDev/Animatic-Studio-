//! Compare a bounded candidate without changing the scene or reopening its source at commit.
mod panel;
#[cfg(test)]
mod tests;

use super::super::{Cast, Item, Link};
use super::*;
use eframe::egui;

const STALE: &str = "L’acteur ou ses accessoires ont changé. Relance la comparaison.";

#[derive(PartialEq)]
struct Attachment {
    id: u64,
    name: String,
    locked: bool,
    link: Link,
}

fn attachments(cast: &Cast, id: u64) -> Vec<Attachment> {
    cast.items
        .iter()
        .filter_map(|item| {
            let link = item.link.as_ref().filter(|l| l.target == id)?;
            Some(Attachment {
                id: item.id,
                name: item.name.clone(),
                locked: item.locked,
                link: link.clone(),
            })
        })
        .collect()
}

#[derive(Default)]
struct Delta {
    refused: Vec<String>,
    changes: Vec<String>,
}

pub(in crate::stage::performance) struct Replacement {
    before: Item,
    attached: Vec<Attachment>,
    candidate: Asset,
    source: Asset,
    skipped: usize,
    bindings: Vec<Option<usize>>,
    sockets: Vec<usize>,
    frame: u32,
    views: [turntable::Materials; 2],
    angle: f32,
    delta: Delta,
    previews: Vec<panel::Preview>,
}

impl Replacement {
    fn prepare(cast: &Cast, id: u64, source: &Catalog) -> Result<Self, String> {
        if cast
            .items
            .iter()
            .any(|item| item.has_handoffs() && item.ever_held_by(id))
        {
            return Err("Ce rig intervient dans un passage d’accessoire. Prépare une variante avant de le remplacer.".into());
        }
        let item = cast.items.iter().find(|i| i.id == id).ok_or(STALE)?;
        if item.locked {
            return Err("Déverrouille cet acteur pour le remplacer.".into());
        }
        let old = item.asset.as_ref().ok_or(STALE)?;
        old.validate()?;
        let (candidate, skipped) = source.for_actor(old)?;
        let attached = attachments(cast, id);
        let mut proposal = Self {
            before: item.clone(),
            bindings: vec![None; old.bones.len()],
            sockets: attached.iter().map(|p| p.link.bone).collect(),
            attached,
            skipped,
            source: candidate.clone(),
            candidate,
            frame: 0,
            views: Default::default(),
            angle: 158.,
            delta: Delta::default(),
            previews: Vec::new(),
        };
        proposal.refresh()?;
        Ok(proposal)
    }

    fn refresh(&mut self) -> Result<(), String> {
        let item = &self.before;
        let old = item.asset.as_ref().ok_or(STALE)?;
        let mut candidate = self.source.clone();
        let mut delta = Delta::default();
        for prop in &self.attached {
            let bone = old.bones.get(prop.link.bone).ok_or(STALE)?;
            delta.changes.push(format!(
                "Accessoire « {} » sur {} · vérifier le contact après remplacement.",
                prop.name, bone.name
            ));
            if prop.locked {
                delta
                    .refused
                    .push(format!("Accessoire verrouillé · {}", prop.name));
            }
        }
        let matched = delta.bones(item, old, &mut candidate, &self.bindings);
        delta.clips(item, old, &mut candidate, matched);
        let skipped = self.skipped;
        if skipped > 0 {
            delta.changes.push(format!(
                "{skipped} autres clips du fichier restent hors de la scène."
            ));
        }
        delta.surfaces(old, &candidate);
        if old == &candidate
            && self
                .sockets
                .iter()
                .copied()
                .eq(self.attached.iter().map(|p| p.link.bone))
        {
            delta.refused.push("Version déjà en place.".into());
        } else if delta.changes.is_empty() && delta.refused.is_empty() {
            delta.changes.push(
                "Seule la référence source change. Les données de jeu importées sont identiques."
                    .into(),
            );
        }
        candidate.validate()?;
        self.candidate = candidate;
        self.delta = delta;
        Ok(())
    }

    fn apply(self, cast: &mut Cast, selected: Option<u64>) -> Result<(), String> {
        if selected.is_some_and(|id| {
            cast.items
                .iter()
                .any(|item| item.has_handoffs() && item.ever_held_by(id))
        }) {
            return Err("Le rig intervient désormais dans un passage d’accessoire.".into());
        }
        if let Some(reason) = self.delta.refused.first() {
            return Err(reason.clone());
        }
        let id = self.before.id;
        if selected != Some(id) || attachments(cast, id) != self.attached {
            return Err(STALE.into());
        }
        let mut updated = cast.clone();
        let item = updated.items.iter_mut().find(|i| i.id == id).ok_or(STALE)?;
        if item.locked || *item != self.before {
            return Err(STALE.into());
        }
        self.candidate.validate()?;
        item.asset = Some(self.candidate);
        if self.sockets.len() != self.attached.len() {
            return Err(STALE.into());
        }
        for (prop, bone) in self.attached.iter().zip(self.sockets) {
            let link = updated
                .items
                .iter_mut()
                .find(|i| i.id == prop.id)
                .and_then(|i| i.link.as_mut())
                .ok_or(STALE)?;
            link.bone = bone;
        }
        updated.validate()?;
        *cast = updated;
        Ok(())
    }
}

fn frames(item: &Item, use_key: impl Fn(&super::super::Keyframe) -> bool) -> String {
    let keys: Vec<_> = item
        .keys
        .iter()
        .filter(|k| use_key(k))
        .map(|k| k.at.to_string())
        .collect();
    if keys.is_empty() {
        return "aucune clé de scène".into();
    }
    format!("images {}", keys.join(", "))
}

impl Delta {
    fn bones(
        &mut self,
        item: &Item,
        old: &Asset,
        next: &mut Asset,
        bindings: &[Option<usize>],
    ) -> bool {
        let mut order = Vec::new();
        let mut compatible = true;
        for (old_index, bone) in old.bones.iter().enumerate() {
            let uses = || frames(item, |k| k.angles.iter().any(|(i, _)| *i == old_index));
            let stable = bone
                .uuid
                .as_ref()
                .and_then(|id| next.bones.iter().position(|b| b.uuid.as_ref() == Some(id)));
            let automatic = match &bone.uuid {
                Some(_) => stable.filter(|&i| next.bones[i].name == bone.name),
                None => next.bones.iter().position(|b| b.name == bone.name),
            };
            let chosen = bindings[old_index].or(automatic);
            let Some(index) =
                chosen.filter(|&i| i < next.bones.len() && stable.is_none_or(|s| s == i))
            else {
                if let Some(i) = stable {
                    self.changes.push(format!(
                        "Os renommé · {} → {} · même identifiant Blockbench.",
                        bone.name, next.bones[i].name
                    ));
                }
                self.refused.push(format!(
                    "Os absent ou renommé · {} · {} · associe une articulation.",
                    bone.name,
                    uses()
                ));
                compatible = false;
                continue;
            };
            if order.contains(&index) {
                self.refused.push(format!(
                    "Association en double · {}",
                    next.bones[index].name
                ));
                compatible = false;
            }
            order.push(index);
            let fresh = &next.bones[index];
            if bindings[old_index].is_some() {
                self.changes.push(format!(
                    "Association confirmée · {} → {} · {}",
                    bone.name,
                    fresh.name,
                    uses()
                ));
            }
            let parent = bone.parent.map_or("—", |i| old.bones[i].name.as_str());
            let replacement = fresh.parent.map_or("—", |i| next.bones[i].name.as_str());
            if compatible && bone.parent.map(|p| order[p]) != fresh.parent {
                self.refused.push(format!(
                    "Parent de {} · {parent} → {replacement} · {}",
                    bone.name,
                    uses()
                ));
                compatible = false;
            }
            if bone.pivot != fresh.pivot {
                self.changes.push(format!(
                    "Pivot de {} en blocs · {:?} → {:?} · {}",
                    bone.name,
                    bone.pivot,
                    fresh.pivot,
                    uses()
                ));
            }
            if bone.rotation != fresh.rotation {
                self.changes.push(format!(
                    "Rotation de repos de {} · {:?} → {:?} °",
                    bone.name, bone.rotation, fresh.rotation
                ));
            }
        }
        for (i, bone) in next.bones.iter().enumerate() {
            if !order.contains(&i) {
                self.changes.push(format!("Nouvel os · {}", bone.name));
                order.push(i);
            }
        }
        if !compatible {
            return false;
        }
        // Keep the numeric indices used by authored pose offsets and attachment links.
        if !order.iter().copied().eq(0..order.len()) {
            self.changes.push(
                "Ordre des os modifié. Les indices de scène sont conservés après association."
                    .into(),
            );
            let mut index = vec![0; order.len()];
            for (dst, src) in order.iter().enumerate() {
                index[*src] = dst;
            }
            next.bones = order
                .iter()
                .map(|&i| {
                    let mut bone = next.bones[i].clone();
                    bone.parent = bone.parent.map(|p| index[p]);
                    bone
                })
                .collect();
            for cube in &mut next.cubes {
                cube.bone = index[cube.bone];
            }
            for quad in &mut next.quads {
                quad.bone = index[quad.bone];
            }
            for clip in &mut next.animations {
                for track in &mut clip.tracks {
                    track.bone = index[track.bone];
                }
            }
        }
        true
    }

    fn clips(&mut self, item: &Item, old: &Asset, next: &mut Asset, matched: bool) {
        for (index, clip) in old.animations.iter().enumerate() {
            let uses = || frames(item, |k| k.clip == index + 1);
            let Some(new) = next.animations.iter_mut().find(|c| c.name == clip.name) else {
                self.refused
                    .push(format!("Clip absent · {} · {}", clip.name, uses()));
                continue;
            };
            if clip.length != new.length {
                let row = format!(
                    "Durée de {} · {} → {} s · {}",
                    clip.name,
                    clip.length,
                    new.length,
                    uses()
                );
                if new.length < clip.window.map_or(clip.length, |range| range[1]) {
                    self.refused.push(row);
                } else {
                    self.changes.push(row);
                }
            }
            new.reverse = clip.reverse;
            if clip.window.is_some_and(|range| range[1] <= new.length) {
                new.window = clip.window;
            }
            if clip.playback != new.playback {
                self.changes.push(format!(
                    "{} · fin de lecture de la scène conservée.",
                    clip.name
                ));
                new.playback = clip.playback;
            }
            if matched && clip.tracks != new.tracks {
                let lost: BTreeSet<_> = clip
                    .tracks
                    .iter()
                    .filter(|track| {
                        !new.tracks
                            .iter()
                            .any(|t| t.bone == track.bone && t.channel == track.channel)
                    })
                    .map(|t| old.bones[t.bone].name.as_str())
                    .collect();
                if !lost.is_empty() {
                    self.refused.push(format!(
                        "{} · pistes absentes sur {} · {}",
                        clip.name,
                        lost.into_iter().collect::<Vec<_>>().join(", "),
                        uses()
                    ));
                } else {
                    self.changes
                        .push(format!("{} · mouvement modifié · {}", clip.name, uses()));
                }
            }
        }
    }

    fn surfaces(&mut self, old: &Asset, next: &Asset) {
        let dimensions = |asset: &Asset| {
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            for point in asset.quads.iter().flat_map(|face| face.positions) {
                for axis in 0..3 {
                    min[axis] = min[axis].min(point[axis]);
                    max[axis] = max[axis].max(point[axis]);
                }
            }
            (!asset.quads.is_empty()).then(|| std::array::from_fn::<_, 3, _>(|i| max[i] - min[i]))
        };
        if let (Some(a), Some(b)) = (dimensions(old), dimensions(next))
            && a != b
        {
            self.changes.push(format!(
                "Dimensions XYZ avant pose, en blocs · {a:?} → {b:?}"
            ));
        }
        for i in 0..old.images.len().max(next.images.len()) {
            let a = old.images.get(i);
            let b = next.images.get(i);
            if a == b {
                continue;
            }
            let size = |image: Option<&Image>| {
                image.map_or_else(
                    || "absente".into(),
                    |v| format!("{} × {}", v.width, v.height),
                )
            };
            let row = format!("Texture intégrée {} · {} → {}", i + 1, size(a), size(b));
            if b.is_none() {
                self.refused.push(row);
            } else {
                self.changes.push(row);
            }
        }
        if old.cubes != next.cubes || old.quads != next.quads {
            self.changes.push(format!(
                "Géométrie, couleurs ou UV modifiés · {} → {} volumes · {} → {} faces",
                old.cubes.len(),
                next.cubes.len(),
                old.quads.len(),
                next.quads.len()
            ));
        }
    }
}
