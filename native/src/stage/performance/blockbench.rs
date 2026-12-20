//! Validated, self-contained Blockbench previews for the Java Y-up stage.
mod images;
mod mesh;
mod motion;
mod source;
mod surfaces;
#[cfg(test)]
mod tests;

use images::Image;
use motion::{Channel, Clip};
use surfaces::Quad;

use super::models::{Bone, Cube, Model};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, path::Path};

const MAX_BONES: usize = 24;
const MAX_CUBES: usize = 140;
const MAX_CLIPS: usize = 16;
const MAX_KEYS: usize = 512;
const MAX_POSITION: f32 = 1_024.;
const MAX_ROTATION: f32 = 36_000.;
const MAX_SECONDS: f32 = 600.;
const NEUTRAL: &str = "Neutre";
const INVALID: &str = "Modèle Blockbench hors limites ou incohérent.";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Asset {
    name: String,
    digest: [u8; 32],
    bones: Vec<Joint>,
    cubes: Vec<Cuboid>,
    animations: Vec<Clip>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    quads: Vec<Quad>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    images: Vec<Image>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Joint {
    name: String,
    parent: Option<usize>,
    pivot: [f32; 3],
    rotation: [f32; 3],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Cuboid {
    bone: usize,
    center: [f32; 3],
    size: [f32; 3],
    color: [u8; 3],
}

#[derive(Debug, Clone, Copy, Deserialize)]
struct Resolution {
    width: u32,
    height: u32,
}
impl Default for Resolution {
    fn default() -> Self {
        Self {
            width: 16,
            height: 16,
        }
    }
}

type BoneOffsets = ([f32; 3], [f32; 3]);

impl Asset {
    pub(super) fn load(path: &Path) -> Result<Self, String> {
        source::load(path)
    }

    pub(super) fn name(&self) -> &str {
        &self.name
    }

    pub(super) fn clips(&self) -> Vec<&str> {
        std::iter::once(NEUTRAL)
            .chain(self.animations.iter().map(|clip| clip.name.as_str()))
            .collect()
    }

    pub(super) fn digest(&self) -> [u8; 32] {
        self.digest
    }

    pub(super) fn has_quads(&self) -> bool {
        !self.quads.is_empty()
    }

    pub(super) fn quads(&self) -> impl Iterator<Item = Quad> + '_ {
        self.quads.iter().copied()
    }

    pub(super) fn images(&self) -> &[Image] {
        &self.images
    }

    pub(super) fn offsets(&self, clip: usize, time: f32) -> Vec<BoneOffsets> {
        let mut offsets = vec![([0.; 3], [1.; 3]); self.bones.len()];
        if let Some((clip, time)) = self.clip_time(clip, time) {
            for track in &clip.tracks {
                match track.channel {
                    Channel::Position => offsets[track.bone].0 = track.sample(time),
                    Channel::Scale => offsets[track.bone].1 = track.sample(time),
                    Channel::Rotation => {}
                }
            }
        }
        offsets
    }

    fn clip_time(&self, clip: usize, time: f32) -> Option<(&Clip, f32)> {
        let clip = self.animations.get(clip.checked_sub(1)?)?;
        Some((clip, clip.local_time(time)?))
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        if !valid_name(&self.name)
            || !(1..=MAX_BONES).contains(&self.bones.len())
            || !(1..=MAX_CUBES).contains(&self.cubes.len())
            || self.animations.len() > MAX_CLIPS
        {
            return Err(INVALID.into());
        }
        let mut names = BTreeSet::new();
        for (index, bone) in self.bones.iter().enumerate() {
            if !valid_name(&bone.name)
                || !names.insert(&bone.name)
                || bone.parent.is_some_and(|parent| parent >= index)
                || !bounded(bone.pivot, MAX_POSITION)
                || !bounded(bone.rotation, MAX_ROTATION)
            {
                return Err(INVALID.into());
            }
        }
        for cube in &self.cubes {
            if cube.bone >= self.bones.len()
                || !cube
                    .center
                    .into_iter()
                    .zip(cube.size)
                    .all(|(center, size)| size > 0. && center.abs() + size / 2. <= MAX_POSITION)
            {
                return Err(INVALID.into());
            }
        }
        if self.quads.len() > surfaces::MAX_FACES
            || !images::validate(&self.images)
            || self
                .quads
                .iter()
                .any(|q| !q.valid(self.bones.len(), self.images.len()))
            || !motion::validate(&self.animations, self.bones.len())
        {
            return Err(INVALID.into());
        }
        Ok(())
    }

    pub(super) fn sample(&self, clip: usize, time: f32) -> Model {
        let mut model = Model {
            bones: self
                .bones
                .iter()
                .map(|bone| Bone {
                    name: bone.name.clone(),
                    parent: bone.parent,
                    pivot: bone.pivot,
                    rotation: bone.rotation,
                })
                .collect(),
            cubes: self
                .cubes
                .iter()
                .map(|cube| Cube {
                    bone: cube.bone,
                    center: cube.center,
                    size: cube.size,
                    color: cube.color,
                })
                .collect(),
            lift: 0.,
        };
        if let Some((clip, time)) = self.clip_time(clip, time) {
            for track in &clip.tracks {
                if track.channel == Channel::Rotation {
                    let rotation = track.sample(time);
                    for (value, delta) in model.bones[track.bone].rotation.iter_mut().zip(rotation)
                    {
                        *value += delta;
                    }
                }
            }
        }
        model
    }
}

fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.len() <= 63 && !name.chars().any(char::is_control)
}

fn bounded(vector: [f32; 3], max: f32) -> bool {
    vector.into_iter().all(|coordinate| coordinate.abs() <= max)
}
