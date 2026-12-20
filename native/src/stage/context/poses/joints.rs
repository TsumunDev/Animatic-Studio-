use super::*;
use performance::Item;

pub(super) const MAX_ROTATIONS: usize = 24;
pub(super) type Rotation = (usize, [f32; 3]);

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Rig {
    pub id: String,
    pub actor_id: u64,
    bones: Vec<Bone>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bone {
    id: usize,
    name: String,
    parent: Option<usize>,
    rotation: [f32; 3],
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Edit {
    pub rig_id: String,
    pub rotations: Vec<Rotation>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Change {
    pub bone_id: usize,
    pub name: String,
    pub before: [f32; 3],
    pub after: [f32; 3],
}

impl Rig {
    pub fn from_item(item: &Item, frame: u32) -> Option<Self> {
        let subject = item.context(frame);
        let bones = item
            .articulations(frame)
            .into_iter()
            .map(|bone| Bone {
                id: bone.id,
                name: bone.name,
                parent: bone.parent,
                rotation: bone.rotation,
            })
            .collect::<Vec<_>>();
        let spec = bones
            .iter()
            .map(|b| (b.id, &b.name, b.parent))
            .collect::<Vec<_>>();
        let structure = serde_json::to_vec(&(subject.model, subject.asset, spec)).ok()?;
        Some(Self {
            id: format!("{:x}", Sha256::digest(structure)),
            actor_id: item.id,
            bones,
        })
    }

    pub fn changes(&self, edit: &Edit) -> R<Vec<Change>> {
        if self.id != edit.rig_id || !edit.valid() {
            return Err("Squelette ou rotations invalides.".into());
        }
        edit.rotations
            .iter()
            .map(|(id, after)| {
                let bone = self
                    .bones
                    .get(*id)
                    .filter(|b| b.id == *id)
                    .ok_or("Os absent.")?;
                Ok(Change {
                    bone_id: *id,
                    name: bone.name.clone(),
                    before: bone.rotation,
                    after: *after,
                })
            })
            .collect()
    }
}

impl Edit {
    pub fn valid(&self) -> bool {
        self.rig_id.len() == 64
            && (1..=MAX_ROTATIONS).contains(&self.rotations.len())
            && self.rotations.iter().enumerate().all(|(i, (id, values))| {
                *id < MAX_ROTATIONS
                    && !self.rotations[..i].iter().any(|entry| entry.0 == *id)
                    && values.iter().all(|value| (-720.0..=720.).contains(value))
            })
    }
}
