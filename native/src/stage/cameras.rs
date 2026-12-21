//! Scene-local camera records. A free view does not change any camera revision.
mod storage;
#[cfg(test)]
mod tests;

use crate::project::{Frame, Project, R};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, path::Path};
use storage::Storage;

const VERSION: u32 = 1;
const MAX_CAMERAS: usize = 96;

/// Absolute Java block coordinates, with vertical FOV and orthographic height.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct View {
    pub eye: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub fov: f32,
    pub ortho: bool,
    pub scale: f32,
    pub aspect: f32,
}

impl Default for View {
    fn default() -> Self {
        Self {
            eye: [0.0, 0.0, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            fov: 55.0,
            ortho: false,
            scale: 64.0,
            aspect: 16.0 / 9.0,
        }
    }
}

impl View {
    pub(crate) fn validate(&self) -> R<()> {
        let [x, y, z] = self.eye;
        if !(-30_100_000.0..=30_100_000.0).contains(&x)
            || !(-30_100_000.0..=30_100_000.0).contains(&z)
            || !(-4096.0..=4096.0).contains(&y)
            || !(-360.0..=360.0).contains(&self.yaw)
            || !(-90.0..=90.0).contains(&self.pitch)
            || !(5.0..=150.0).contains(&self.fov)
            || !(0.05..=4096.0).contains(&self.scale)
            || !(0.2..=6.0).contains(&self.aspect)
        {
            return Err("Position ou projection de caméra hors limites.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Camera {
    pub id: u64,
    pub name: String,
    pub locked: bool,
    pub revision: u64,
    pub view: View,
}

impl Camera {
    pub(super) fn matches_snapshot(&self, other: &Self) -> bool {
        // Decimal JSON can round eye coordinates by one ulp between processes.
        let mut copy = self.clone();
        copy.view.eye = other.view.eye;
        copy == *other
            && self
                .view
                .eye
                .iter()
                .zip(other.view.eye)
                .all(|(a, b)| (*a - b).abs() < 1e-8)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Scope {
    world: String,
    dimension: String,
    series: String,
    episode: String,
    scene: String,
    location: String,
}

impl Scope {
    fn new(project: &Project, frame: &Frame) -> Self {
        Self {
            world: project.binding.world_id.clone(),
            dimension: frame.dimension.clone(),
            series: frame.slate.series.clone(),
            episode: frame.slate.episode.clone(),
            scene: frame.slate.scene.clone(),
            location: frame.slate.location.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    version: u32,
    scope: Scope,
    revision: u64,
    next_id: u64,
    selected: Option<u64>,
    free: View,
    cameras: Vec<Camera>,
}

impl Stored {
    fn blank(scope: Scope, free: View) -> Self {
        Self {
            version: VERSION,
            scope,
            revision: 0,
            next_id: 1,
            selected: None,
            free,
            cameras: Vec::new(),
        }
    }

    fn validate(&self, scope: &Scope) -> R<()> {
        if self.version != VERSION
            || &self.scope != scope
            || self.next_id == 0
            || self.cameras.len() > MAX_CAMERAS
        {
            return Err("Registre de caméras incompatible avec cette scène.".into());
        }
        self.free.validate()?;
        let mut ids = BTreeSet::new();
        for camera in &self.cameras {
            if camera.id == 0
                || camera.id >= self.next_id
                || !ids.insert(camera.id)
                || camera.revision == 0
            {
                return Err("Identifiant ou révision de caméra invalide.".into());
            }
            validate_name(&camera.name)?;
            camera.view.validate()?;
        }
        if self.selected.is_some_and(|id| !ids.contains(&id)) {
            return Err("La caméra active est absente du registre.".into());
        }
        Ok(())
    }
}

fn validate_name(name: &str) -> R<()> {
    if name.trim().is_empty() || name.len() > 96 || name.chars().any(char::is_control) {
        return Err("Nom de caméra invalide.".into());
    }
    Ok(())
}

/// Loads only the scene's registry. The 2D draft and camera pose have separate lifecycles.
#[derive(Clone)]
pub(crate) struct Rig {
    pub cameras: Vec<Camera>,
    pub selected: Option<u64>,
    pub free: View,
    pub(super) draft_view: Option<(View, f32)>,
    storage: Storage,
    saved: Stored,
}

impl Rig {
    // The board already owns the project lock when accepting a shot edit.
    pub(super) fn check_saved_camera(&self, camera: &Camera) -> R<()> {
        self.check_saved_cameras(std::iter::once(camera))
    }
    pub(super) fn check_saved_cameras<'a>(
        &self,
        mut cameras: impl Iterator<Item = &'a Camera>,
    ) -> R<()> {
        let changed = "Caméra modifiée ailleurs. Recharge le registre.";
        let disk = self.storage.read()?.ok_or(changed)?;
        disk.validate(&self.saved.scope)?;
        if disk.revision != self.saved.revision
            || cameras.any(|camera| {
                !self.cameras.contains(camera)
                    || !self.saved.cameras.contains(camera)
                    || !disk
                        .cameras
                        .iter()
                        .any(|entry| entry.matches_snapshot(camera))
            })
        {
            return Err(changed.into());
        }
        Ok(())
    }

    pub(crate) fn open(project: &Project, frame: &Frame, initial: View) -> R<Self> {
        frame.clone().normalize()?;
        project.region(&frame.dimension)?;
        let scope = Scope::new(project, frame);
        let storage = Storage::new(project, &scope)?;
        Self::load(storage, scope, initial)
    }

    fn load(storage: Storage, scope: Scope, initial: View) -> R<Self> {
        let saved = storage
            .read()?
            .unwrap_or_else(|| Stored::blank(scope.clone(), initial));
        saved.validate(&scope)?;
        Ok(Self {
            cameras: saved.cameras.clone(),
            selected: saved.selected,
            free: saved.free,
            draft_view: None,
            storage,
            saved,
        })
    }

    pub(crate) fn matches(&self, project: &Project, frame: &Frame) -> bool {
        project.root == self.storage.root && self.saved.scope == Scope::new(project, frame)
    }

    pub(crate) fn record_path(&self) -> &Path {
        &self.storage.record
    }

    pub(super) fn revision(&self) -> u64 {
        self.saved.revision
    }
    pub(super) fn moved(&self) -> bool {
        self.saved.free != self.free || self.saved.selected != self.selected
    }
    pub(super) fn snapshot(&self) -> R<Vec<u8>> {
        serde_json::to_vec(&self.saved).map_err(|_| "Registre de caméras invalide.".into())
    }

    pub(crate) fn save(&mut self) -> R<()> {
        let updated = Stored {
            version: VERSION,
            scope: self.saved.scope.clone(),
            revision: self.saved.revision,
            next_id: self
                .cameras
                .iter()
                .map(|camera| camera.id)
                .max()
                .map_or(Ok(1), |id| id.checked_add(1).ok_or("Trop de caméras."))?
                .max(self.saved.next_id),
            selected: self.selected,
            // A temporary terrain has its own orbit. Saving a new camera there must
            // not strand the director outside the map draft on the next launch.
            free: self.draft_view.map_or(self.free, |(view, _)| view),
            cameras: self.cameras.clone(),
        };
        updated.validate(&self.saved.scope)?;
        if updated == self.saved {
            return Ok(());
        }
        self.saved = self.storage.save(&self.saved, updated)?;
        Ok(())
    }

    pub(crate) fn add(&mut self, view: View) -> R<u64> {
        if self.cameras.len() >= MAX_CAMERAS {
            return Err("Limite de 96 caméras par lieu.".into());
        }
        view.validate()?;
        let id = self
            .cameras
            .iter()
            .map(|camera| camera.id)
            .max()
            .map_or(Ok(1), |id| id.checked_add(1).ok_or("Trop de caméras."))?
            .max(self.saved.next_id);
        if id == u64::MAX {
            return Err("Trop de caméras.".into());
        }
        self.cameras.push(Camera {
            id,
            name: format!("Caméra {id:02}"),
            locked: false,
            revision: 1,
            view,
        });
        self.selected = Some(id);
        Ok(id)
    }

    pub(crate) fn edit(&mut self, id: u64, name: String, view: View) -> R<()> {
        validate_name(&name)?;
        view.validate()?;
        let camera = self.camera_mut(id)?;
        if camera.locked {
            return Err("Déverrouille cette caméra pour la modifier.".into());
        }
        if camera.name != name || camera.view != view {
            camera.revision = camera.revision.checked_add(1).ok_or("Trop de révisions.")?;
            camera.name = name;
            camera.view = view;
        }
        Ok(())
    }

    pub(crate) fn lock(&mut self, id: u64, locked: bool) -> R<()> {
        self.camera_mut(id)?.locked = locked;
        Ok(())
    }

    pub(crate) fn remove(&mut self, id: u64) -> R<()> {
        if self.camera_mut(id)?.locked {
            return Err("Déverrouille cette caméra pour la retirer.".into());
        }
        self.cameras.retain(|camera| camera.id != id);
        if self.selected == Some(id) {
            self.selected = self.cameras.last().map(|camera| camera.id);
        }
        Ok(())
    }

    fn camera_mut(&mut self, id: u64) -> R<&mut Camera> {
        self.cameras
            .iter_mut()
            .find(|camera| camera.id == id)
            .ok_or_else(|| "Caméra introuvable.".into())
    }
}
