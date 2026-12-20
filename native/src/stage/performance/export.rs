//! Bound the bake before allocating animation samples. The native player and Blender use the same FK.
use super::super::story::Board;
use super::*;
use std::io::Write;
use std::path::Path;
#[derive(Default)]
pub(in crate::stage) struct Bake {
    cast: Cast,
    shots: Vec<Shot>,
    pub link_terrain: bool,
    pub terrain: Option<std::sync::Arc<super::super::terrain::Source>>,
    pub resume: Option<std::path::PathBuf>,
    origin: [i32; 3],
    head: u32,
    frames: u32,
    revision: u64,
}
#[derive(Serialize)]
struct Shot {
    name: String,
    id: u64,
    camera: u64,
    revision: u64,
    frames: u32,
    views: Vec<View>,
}
#[derive(Serialize)]
struct Frame {
    frame: u32,
    joints: Vec<Joint>,
}
#[derive(Serialize)]
struct Instance<'a> {
    id: u64,
    name: &'a str,
    model: &'a str,
    actor: bool,
    bones: Vec<serde_json::Value>,
    cubes: Vec<serde_json::Value>,
    samples: Vec<Frame>,
    faces: Vec<appearance::Face>,
    images: Vec<serde_json::Value>,
    attachment: Option<&'a Link>,
}
#[derive(Serialize)]
struct Payload<'a> {
    version: u32,
    revision: u64,
    origin: [i32; 3],
    frames: u32,
    head: u32,
    shots: &'a [Shot],
    items: Vec<Instance<'a>>,
}
impl Bake {
    pub fn snapshot(board: &Board, origin: [i32; 3]) -> Self {
        Self {
            cast: board.doc.cut.cast.clone(),
            shots: if board.doc.cut.total() <= 4096 {
                board
                    .doc
                    .cut
                    .shots
                    .iter()
                    .map(|shot| Shot {
                        name: shot.camera.name.clone(),
                        id: shot.id,
                        camera: shot.camera.id,
                        revision: shot.camera.revision,
                        frames: shot.frames,
                        views: (0..if shot.end.is_some() { shot.frames } else { 1 })
                            .map(|at| shot.view(at))
                            .collect(),
                    })
                    .collect()
            } else {
                vec![]
            },
            link_terrain: false,
            terrain: None,
            resume: None,
            origin,
            head: board.doc.pos.head,
            frames: board.doc.cut.duration().max(1),
            revision: board.doc.revision,
        }
    }
    fn encode(&self, atlas: &super::super::textures::Atlas) -> R<Vec<u8>> {
        use serde_json::json;
        self.cast.validate()?;
        if !(1..=4096).contains(&self.frames) || self.head >= self.frames {
            return Err("La copie animée accepte 4 096 images par scène.".into());
        }
        let mut count = 0;
        let mut items = Vec::new();
        for s in self.cast.items.iter().filter(|s| s.visible_in(&self.cast)) {
            let model = s.rig(0, 0.);
            let n = if s.actor() || s.link.is_some() {
                self.frames
            } else {
                1
            };
            count += model.bones.len() * n as usize;
            if count > 170_000 {
                return Err(
                    "Trop de poses pour cette copie. Raccourcis la scène ou masque des acteurs."
                        .into(),
                );
            }
            let bones = model
                .bones
                .iter()
                .map(|b| json!({"name":b.name,"parent":b.parent,"pivot":b.pivot}))
                .collect();
            let cubes = model
                .cubes
                .iter()
                .map(|c| json!({"bone":c.bone,"color":c.color,"size":c.size,"center":c.center}))
                .collect();
            let samples = (0..n)
                .map(|frame| Frame {
                    frame,
                    joints: self.cast.evaluate(s, frame).1,
                })
                .collect();
            let name = if s.name.trim().is_empty() {
                s.title()
            } else {
                &s.name
            };
            let (faces, images) = if let Some(surface) = s.surface(atlas, &model) {
                let images = surface.images();
                (surface.faces, images)
            } else {
                (vec![], vec![])
            };
            items.push(Instance {
                faces,
                images,
                id: s.id,
                name,
                model: s.title(),
                actor: s.actor(),
                bones,
                cubes,
                samples,
                attachment: s.link.as_ref(),
            });
        }
        let bytes = serde_json::to_vec(&Payload {
            version: 1,
            revision: self.revision,
            origin: self.origin,
            frames: self.frames,
            head: self.head,
            shots: &self.shots,
            items,
        })
        .map_err(|_| "Capture des poses impossible.")?;
        if bytes.len() > 64 * 1024 * 1024 {
            return Err("Animation trop volumineuse.".into());
        }
        Ok(bytes)
    }
    pub fn write(&self, path: &Path, p: &crate::project::Project) -> R<bool> {
        if self.cast.items.is_empty() && self.cast.changes.is_empty() {
            return Ok(false);
        }
        let atlas = self
            .terrain
            .as_ref()
            .map(|t| t.atlas.clone())
            .unwrap_or_else(|| {
                std::sync::Arc::new(super::super::textures::Atlas::read(p, &[]).unwrap_or_default())
            });
        let data = self.encode(&atlas)?;
        std::fs::File::create_new(path)
            .and_then(|mut f| f.write_all(&data))
            .map_err(|_| "Copie de l’animation impossible.")?;
        Ok(true)
    }
}

impl Bake {
    pub fn write_ground(&self, dir: &Path) -> R<Option<String>> {
        use base64::{Engine, engine::general_purpose::STANDARD};
        use sha2::{Digest, Sha256};
        let Some(source) = self.terrain.as_ref() else {
            return Ok(None);
        };
        if !self.cast.changes.iter().any(|(p, _)| source.contains(*p)) {
            return Ok(None);
        }
        let mesh = source.mesh(
            &self.cast.changes,
            &std::sync::atomic::AtomicBool::new(false),
        )?;
        let tiles:Vec<_>=mesh.atlas.images.iter().filter(|(name,_)|name.starts_with("block/")).map(|(_,tile)|{
            serde_json::json!({"rect":tile.rect,"width":tile.rect[2],"height":tile.rect[3],"rgba":STANDARD.encode(&tile.rgba)})
        }).collect();
        let data = serde_json::to_vec(&tiles).map_err(|_| "Textures du sol invalides.")?;
        let bytes = bytemuck::cast_slice::<Vertex, u8>(&mesh.vertices);
        let mut hash = Sha256::new();
        let mut file = std::fs::File::create_new(dir.join("terrain.gx"))
            .map_err(|_| "Capture du sol impossible.")?;
        for part in [&(data.len() as u32).to_le_bytes()[..], &data, bytes] {
            hash.update(part);
            file.write_all(part)
                .map_err(|_| "Capture du sol incomplète.")?;
        }
        Ok(Some(format!("{:x}", hash.finalize())))
    }
}
