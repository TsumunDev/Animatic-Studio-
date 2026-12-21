//! Scene-owned edit layer. All motion is addressed in absolute sequence frames.
use super::{
    Live, View, motion,
    terrain::{Mesh, Vertex},
};
use crate::project::R;
use eframe::egui;
use serde::{Deserialize, Serialize};
mod acting;
mod action_move;
mod appearance;
mod blockbench;
mod export;
mod eyes;
mod floor;
mod gizmo;
mod handoff;
mod inspector;
pub(super) mod layers;
mod library;
mod models;
mod overlay;
mod placement;
mod resources;
mod route;
pub(crate) use blockbench::{local_resource_path, reveal_resource};
pub(in crate::stage) use resources::Resource;
pub(crate) use resources::{ResourceModel, drag_media};
mod pose;
mod poses;
#[cfg(test)]
mod river;
pub(super) mod sets;
#[cfg(test)]
pub(super) mod tests;
pub(super) use export::Bake;
pub(super) use floor::Floor;
use models::{ACTORS, CLIPS, NAMES};
use pose::Joint;
#[derive(Clone, Copy)]
pub(super) struct RootPreview<'a> {
    pub id: u64,
    pub pos: Point,
    pub yaw: f32,
    pub rotations: &'a [(usize, V)],
    pub scale: Option<f32>,
}

const MAX_ITEMS: usize = 96;
const MAX_TIME: u32 = 160 * 24 * 60 * 10;
type V = [f32; 3];
type Point = [f64; 3];
const ROOT_LIMITS: Point = [30_100_000., 4096., 30_100_000.];

pub(super) fn validate_root_pose(position: Point, yaw: f32) -> R<()> {
    if !(-720.0..=720.).contains(&yaw)
        || position
            .into_iter()
            .zip(ROOT_LIMITS)
            .any(|(coordinate, limit)| !(-limit..=limit).contains(&coordinate))
    {
        return Err("Position ou lacet hors limites.".into());
    }
    Ok(())
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::stage) struct Keyframe {
    pub at: u32,
    // A clip may already be in progress at scene frame zero after a shot move.
    start: i32,
    pub pos: Point,
    yaw: f32,
    pub clip: usize,
    speed: f32,
    #[serde(default)]
    angles: Vec<(usize, V)>,
}
impl Keyframe {
    fn new(pos: Point, actor: bool) -> Self {
        Self {
            at: 0,
            start: 0,
            pos,
            yaw: 0.,
            clip: usize::from(actor),
            speed: 1.,
            angles: vec![],
        }
    }
    fn angle(&self, bone: usize) -> V {
        self.angles
            .iter()
            .find(|r| r.0 == bone)
            .map_or([0.; 3], |r| r.1)
    }
    fn set_angle(&mut self, bone: usize, angles: V) {
        if self.angle(bone) == angles {
            return;
        }
        self.angles.retain(|(id, _)| *id != bone);
        if angles != [0.; 3] {
            self.angles.push((bone, angles));
        }
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct Link {
    target: u64,
    bone: usize,
    offset: V,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::stage) struct Item {
    pub id: u64,
    pub name: String,
    pub model: usize,
    #[serde(default)]
    pub skin: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    asset: Option<blockbench::Asset>,
    pub keys: Vec<Keyframe>,
    scale: f32,
    pub(in crate::stage) visible: bool,
    locked: bool,
    link: Option<Link>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    handoffs: Vec<handoff::Grip>,
}
impl Item {
    pub(in crate::stage) fn once_span(&self, key: &Keyframe) -> Option<[u32; 2]> {
        let length = self.asset.as_ref()?.once_length(key.clip)?;
        let duration = (length * 24. / key.speed).ceil() as u32;
        let end = i64::from(key.start) + i64::from(duration);
        Some([key.start.max(0) as u32, end.max(0).try_into().ok()?])
    }

    fn rig(&self, clip: usize, time: f32) -> models::Model {
        if let Some(asset) = &self.asset {
            asset.sample(clip, time)
        } else {
            models::sample(self.model, clip, time)
        }
    }
    fn title(&self) -> &str {
        self.asset
            .as_ref()
            .map_or_else(|| NAMES[self.model], |a| a.name())
    }
    fn clips(&self) -> Vec<&str> {
        self.asset
            .as_ref()
            .map_or_else(|| CLIPS.to_vec(), |a| a.clips())
    }
    pub fn label(&self, key: &Keyframe) -> &str {
        self.asset
            .as_ref()
            .map_or_else(|| CLIPS[key.clip], |a| a.clips()[key.clip])
    }

    pub fn imported(&self) -> bool {
        self.asset.is_some()
    }
    pub fn actor(&self) -> bool {
        self.model < ACTORS
    }
    fn can_move_root(&self) -> bool {
        self.visible && !self.locked && self.link.is_none()
    }
    pub(in crate::stage) fn update_root_at(
        &mut self,
        frame: u32,
        position: Point,
        yaw: f32,
    ) -> R<()> {
        self.update_pose_at(frame, Some((position, yaw)), &[])
    }
    pub(super) fn set_root_pose_at(&mut self, frame: u32, position: Point, yaw: f32) -> R<()> {
        if !self.actor() {
            return Err("Choisis un acteur.".into());
        }
        self.update_root_at(frame, position, yaw)
    }
    fn new(id: u64, model: usize, pos: Point) -> Self {
        Self {
            id,
            asset: None,
            skin: if model == 1 { 5 } else { 1 },
            name: format!("{} {:02}", NAMES[model], id),
            model,
            keys: vec![Keyframe::new(pos, model < ACTORS)],
            scale: 1.,
            visible: true,
            locked: false,
            link: None,
            handoffs: Vec::new(),
        }
    }
    pub(super) fn context(&self, frame: u32) -> super::context::Subject {
        let k = self.sample(frame);
        super::context::Subject {
            id: self.id,
            name: self.name.clone(),
            model: self.title().into(),
            asset: self.asset.as_ref().map(|a| a.digest()),
            position: k.pos,
            yaw: k.yaw,
            clip: self.label(&k).into(),
            parent: self.holder(frame),
            visible: self.visible,
            locked: self.locked,
        }
    }
    pub(in crate::stage) fn tracking_point(&self, frame: u32, height: f32) -> Point {
        let i = self
            .keys
            .partition_point(|k| k.at <= frame)
            .saturating_sub(1);
        let a = &self.keys[i];
        let mut p = a.pos;
        if let Some(b) = self.keys.get(i + 1) {
            let t = f64::from(frame.saturating_sub(a.at)) / f64::from(b.at - a.at);
            p = std::array::from_fn(|j| a.pos[j] + (b.pos[j] - a.pos[j]) * t);
        }
        p[1] += f64::from(height * self.scale);
        p
    }
    fn sample(&self, frame: u32) -> Keyframe {
        let i = self.keys.partition_point(|k| k.at <= frame) - 1;
        let mut a = self.keys[i].clone();
        if let Some(b) = self.keys.get(i + 1)
            && a.at != frame
        {
            let t = f64::from(frame - a.at) / f64::from(b.at - a.at);
            a.pos = self.tracking_point(frame, 0.);
            let blend = |x: f32, y: f32| {
                pose::bounded_angle(x + ((y - x + 180.).rem_euclid(360.) - 180.) * t as f32)
            };
            a.yaw = blend(a.yaw, b.yaw);
            for (bone, _) in &b.angles {
                if !a.angles.iter().any(|r| r.0 == *bone) {
                    a.angles.push((*bone, [0.; 3]));
                }
            }
            for (bone, angle) in &mut a.angles {
                let other = b.angle(*bone);
                *angle = std::array::from_fn(|j| blend(angle[j], other[j]));
            }
        }
        a
    }
    fn insert(&mut self, mut key: Keyframe, frame: u32) {
        key.at = frame;
        match self.keys.binary_search_by_key(&frame, |k| k.at) {
            Ok(i) => self.keys[i] = key,
            Err(i) => self.keys.insert(i, key),
        }
    }
    fn retime(&mut self, index: usize, at: u32) {
        let key = &mut self.keys[index];
        let old = key.at as i32;
        key.at = at;
        if key.start == old {
            for next in self.keys[index..].iter_mut().take_while(|k| k.start == old) {
                next.start = at as i32;
            }
        } else {
            key.start = key.start.min(at as i32);
        }
    }
    fn visible_in(&self, cast: &Cast, frame: u32) -> bool {
        self.visible
            && self
                .holder(frame)
                .is_none_or(|id| cast.items.iter().any(|p| p.id == id && p.visible))
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::stage) struct Cast {
    edition: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layers: Option<layers::Layers>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<super::terrain::Change>,
    pub next: u64,
    pub items: Vec<Item>,
}
impl Default for Cast {
    fn default() -> Self {
        Self {
            edition: 1,
            next: 1,
            changes: vec![],
            layers: None,
            items: vec![],
        }
    }
}
impl Cast {
    pub fn pristine(&self) -> bool {
        self.next == 1 && self.items.is_empty() && self.changes.is_empty() && self.layers.is_none()
    }
    pub fn validate(&self) -> R<()> {
        let err = || "Distribution ou animation invalide.".to_owned();
        if !super::brush::validate(&self.changes)
            || self
                .layers
                .as_ref()
                .is_some_and(|l| !l.check(&self.changes))
            || self.edition != 1
            || self.next == 0
            || self.next > 1_000_000_000
            || self.items.len() > MAX_ITEMS
            || self.items.iter().filter(|s| s.actor()).count() > 24
            || self.items.iter().map(|s| s.keys.len()).sum::<usize>() > 2048
        {
            return Err("Limite de scène dépassée ou version inconnue.".into());
        }
        for s in &self.items {
            if let Some(a) = &s.asset {
                if s.model != 0 && (s.model != ACTORS || s.keys.len() != 1 || s.keys[0].clip != 0) {
                    return Err(err());
                }
                a.validate()?;
            }
        }
        for (i, s) in self.items.iter().enumerate() {
            if s.skin as usize > super::textures::SKINS.len()
                || s.model >= NAMES.len()
                || s.id == 0
                || s.id >= self.next
                || self.items[..i].iter().any(|v| v.id == s.id)
                || s.name.len() > 128
                || s.name.chars().any(char::is_control)
                || !(0.05..=10.).contains(&s.scale)
                || s.keys.first().is_none_or(|k| k.at != 0)
                || s.keys.len() > 256
                || s.keys.windows(2).any(|p| p[1].at <= p[0].at)
                || (!s.actor() && s.keys.len() != 1)
                || !s.valid_handoffs(self)
            {
                return Err(err());
            }
            let rig = s.rig(0, 0.);
            let clips = s.clips().len();
            for k in &s.keys {
                if k.start < -(MAX_TIME as i32)
                    || k.start > k.at as i32
                    || k.at >= MAX_TIME
                    || k.clip >= clips
                    || !(0.1..=4.).contains(&k.speed)
                    || validate_root_pose(k.pos, k.yaw).is_err()
                    || k.angles.len() > rig.bones.len()
                    || k.angles.iter().enumerate().any(|(i, (j, v))| {
                        *j >= rig.bones.len()
                            || k.angles[..i].iter().any(|r| r.0 == *j)
                            || v.iter().any(|x| !(-720.0..=720.).contains(x))
                    })
                {
                    return Err(err());
                }
            }
            if let Some(l) = &s.link {
                let parent = self
                    .items
                    .iter()
                    .find(|x| x.id == l.target && x.actor())
                    .ok_or_else(err)?;
                if s.actor()
                    || l.bone >= parent.rig(0, 0.).bones.len()
                    || l.offset.iter().any(|x| !(-32.0..=32.).contains(x))
                {
                    return Err(err());
                }
            }
        }
        Ok(())
    }
    pub fn draw(&self, scene: &mut super::gpu::Scene, origin: [i32; 3], frame: u32) {
        self.draw_with_preview(scene, origin, frame, None);
    }
    fn draw_with_preview(
        &self,
        scene: &mut super::gpu::Scene,
        origin: [i32; 3],
        frame: u32,
        preview: Option<RootPreview<'_>>,
    ) {
        let mut vertices = Vec::new();
        scene.animate_tiles(frame);
        scene.actors.clear();
        for item in self.items.iter().filter(|s| s.visible_in(self, frame)) {
            let (model, joints) = self.evaluate_preview(item, frame, preview);
            let textured = appearance::draw(item, &model, &joints, scene, origin, &mut vertices);
            let name = if item.name.is_empty() {
                item.title().to_string()
            } else {
                item.name.clone()
            };
            let proxy = !textured || (item.asset.is_none() && item.model > 2);
            scene.actors.push((vertices.len(), name, proxy));
            if textured {
                continue;
            }
            for c in model.cubes {
                let j = &joints[c.bone];
                let pivot = model.bones[c.bone].pivot;
                let local = std::array::from_fn(|i| c.center[i] - pivot[i]);
                j.draw(&mut vertices, origin, local, c.size, c.color);
            }
            scene.actors.last_mut().unwrap().0 = vertices.len();
        }
        scene.set_dynamic(&vertices)
    }
}
#[derive(Default)]
pub(super) struct Editor {
    pub open: bool,
    pub link_terrain: bool,
    pub(super) selected: Option<u64>,
    pub(super) last_selection: Option<u64>,
    pub place: bool,
    pub resume: Option<std::path::PathBuf>,
    pub(super) production: super::transfer::production::Panel,
    bones: bool,
    bone: usize,
    delete: bool,
    set: sets::Library,
    models: library::Shelf,
    poses: poses::Shelf,
    as_prop: bool,
    pending_model: Option<(blockbench::Catalog, Option<Point>)>,
    replacement: Option<blockbench::Replacement>,
    model_folder: blockbench::Folder,
    browser: bool,
    drag_preview: Option<([u8; 32], blockbench::Turntable)>,
    deferred_drop: Option<std::path::PathBuf>,
    gizmo: gizmo::Gizmo,
    acting: Option<acting::Acting>,
    look_panel: acting::Look,
    handoff: handoff::Handoff,
}
impl Live {
    pub(super) fn blender_options(&mut self, ui: &mut egui::Ui) {
        if let Some(path) = &self.editor.resume {
            ui.label(format!(
                "Reprise · {}",
                path.parent()
                    .and_then(|d| d.file_name())
                    .unwrap_or_default()
                    .to_string_lossy()
            ));
            ui.weak("Conserve les retouches Blender et ajoute le terrain exporté comme candidat masqué. Les acteurs et le montage du fichier choisi sont conservés.");
            if ui.button("Revenir à la scène du plateau").clicked() {
                self.editor.resume = None;
            }
        } else {
            ui.checkbox(&mut self.editor.link_terrain, "Lier un terrain candidat");
            if ui.button("Reprendre un décor Blender…").clicked() {
                self.editor.resume = rfd::FileDialog::new()
                    .set_directory(&self.project.root)
                    .add_filter("Copie du plateau", &["blend"])
                    .pick_file();
            }
        }
        if self.editor.resume.is_none() && !self.board.doc.cut.cast.changes.is_empty() {
            ui.colored_label(
                crate::WARN,
                "Le terrain retouché sera une collection distincte dans la nouvelle copie.",
            );
        }
    }
    pub(super) fn stage_frame(&mut self) {
        self.board
            .doc
            .cut
            .cast
            .draw(&mut self.scene, self.floor.origin, self.board.doc.pos.head);
    }
}
