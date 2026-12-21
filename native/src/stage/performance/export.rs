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
    #[serde(skip_serializing_if = "Vec::is_empty")]
    camera_keys: Vec<u32>,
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
                    .enumerate()
                    .map(|(index, shot)| Shot {
                        name: shot.camera.name.clone(),
                        id: shot.id,
                        camera: shot.camera.id,
                        revision: shot.camera.revision,
                        frames: shot.frames,
                        camera_keys: shot.path.iter().map(|key| key.at).collect(),
                        views: (0..if shot.moving() { shot.frames } else { 1 })
                            .map(|at| board.doc.cut.shot_view(index, at))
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
        for s in &self.cast.items {
            let timed = s.has_handoffs();
            if !s.visible || !timed && !s.visible_in(&self.cast, 0) {
                continue;
            }
            if timed && (0..self.frames).any(|frame| !s.visible_in(&self.cast, frame)) {
                return Err("Un porteur d’accessoire est masqué sur la plage de transfert.".into());
            }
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
                attachment: if timed { None } else { s.link.as_ref() },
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
        if self.frames > 4096 {
            return Err("La copie animée accepte 4 096 images par scène.".into());
        }
        if self.cast.items.is_empty() && self.cast.changes.is_empty() && self.shots.is_empty() {
            return Ok(false);
        }
        let atlas = if self.cast.items.is_empty() {
            Default::default()
        } else {
            self.terrain
                .as_ref()
                .map(|t| t.atlas.clone())
                .unwrap_or_else(|| {
                    std::sync::Arc::new(
                        super::super::textures::Atlas::read(p, &[]).unwrap_or_default(),
                    )
                })
        };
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
        let patch = self.cast.patch(self.shots.first().map(|s| s.id));
        if self
            .shots
            .iter()
            .skip(1)
            .any(|s| self.cast.patch(Some(s.id)) != patch)
        {
            return Err("Les plans ont des retouches de sol différentes. Masque les calques de plan avant le transfert commun.".into());
        }
        if source.relief_revision.is_none() && !patch.iter().any(|(p, _)| source.contains(*p)) {
            return Ok(None);
        }
        let mesh = source.mesh(&patch, &std::sync::atomic::AtomicBool::new(false))?;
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

#[cfg(test)]
mod camera_tests {
    use super::*;
    use crate::stage::{Camera, Rig, transfer};

    fn test_camera(id: u64, x: f64) -> Camera {
        Camera {
            id,
            name: format!("CAM {id}"),
            revision: 1,
            locked: false,
            view: View {
                eye: [x, 1., 2.],
                yaw: x as f32,
                fov: 35. + x as f32,
                ..Default::default()
            },
        }
    }
    #[test]
    fn tracking_matches_the_export_at_absolute_actor_time() {
        use crate::stage::story::{Follow, Tracking};
        let mut board = Board::default();
        let cut = &mut board.doc.cut;
        cut.cast = super::super::tests::valley();
        cut.push(test_camera(1, 1.));
        cut.shots[0].frames = 72;
        cut.push(test_camera(2, 2.));
        cut.shots[1].frames = 96;
        let base = cut.shots[1].view(0);
        let travel = Tracking {
            actor: 1,
            mode: Follow::Travel,
            height: 1.55,
            lead: 0,
        };
        cut.shots[1].tracking = Some(travel);
        cut.validate().unwrap();
        assert_eq!(cut.shot_view(1, 0), base);
        assert!((cut.shot_view(1, 42).eye[2] - base.eye[2] + 1.775).abs() < 1e-6);
        for bad in [
            Tracking { actor: 4, ..travel },
            Tracking {
                actor: 999,
                ..travel
            },
            Tracking {
                height: f32::NAN,
                ..travel
            },
            Tracking { lead: 25, ..travel },
        ] {
            cut.shots[1].tracking = Some(bad);
            assert!(cut.validate().is_err());
        }
        let aim = Tracking {
            mode: Follow::Aim,
            lead: 24,
            ..travel
        };
        cut.shots[1].tracking = Some(aim);
        let end = cut.shot_view(1, 95);
        assert_eq!(end.eye, base.eye);
        assert_ne!(end.yaw, base.yaw);
        cut.shots[1].tracking = Some(Tracking { lead: 0, ..aim });
        assert_eq!(end, cut.shot_view(1, 95));
        let next = cut.shot_view(1, 24);
        for t in [aim, travel] {
            board.doc.cut.shots[1].tracking = Some(t);
            let restored: Tracking =
                serde_json::from_slice(&serde_json::to_vec(&t).unwrap()).unwrap();
            assert_eq!(t, restored);
            let bake = Bake::snapshot(&board, [0; 3]);
            assert_eq!(bake.shots[1].views.len(), 96);
            if t == aim {
                assert_eq!(next, bake.shots[1].views[0]);
            }
            for local in 0..96 {
                assert_eq!(
                    bake.shots[1].views[local as usize],
                    board.doc.cut.shot_view(1, local)
                );
            }
        }
        board.doc.cut.shots[1].tracking = None;
        assert_eq!(base, board.doc.cut.shot_view(1, 42));
    }

    #[test]
    fn camera_only_bake_matches_every_native_frame() {
        let mut board = Board::default();
        board.doc.cut.push(test_camera(1, 0.));
        board.doc.cut.push(test_camera(2, 2.));
        let shot = &mut board.doc.cut.shots[1];
        shot.frames = 25;
        shot.end = Some(test_camera(3, 14.));
        shot.set_camera_key(6, test_camera(4, 8.)).unwrap();
        shot.set_camera_key(18, test_camera(5, 1.)).unwrap();
        board.doc.pos.head = 78;
        let bake = Bake::snapshot(&board, [0; 3]);
        assert_eq!(bake.shots[0].views.len(), 1);
        assert_eq!(bake.shots[1].views.len(), 25);
        assert_eq!(bake.shots[1].camera_keys, [6, 18]);
        let encoded = bake.encode(&Default::default()).unwrap();
        let data: serde_json::Value = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(data["shots"][1]["camera_keys"], serde_json::json!([6, 18]));
        let views = &data["shots"][1]["views"];
        for i in 0..25 {
            let view: View = serde_json::from_value(views[i].clone()).unwrap();
            assert_eq!(view, board.doc.cut.shots[1].view(i as u32));
        }
    }

    #[test]
    #[ignore = "GX_CAST_DEMO disposable two-camera Vallée copy, GEONEXIS_BIN, GX_PIPELINE and Blender"]
    fn bake_valley_camera_path() {
        let (p, f) = super::super::tests::project();
        let rig = Rig::open(&p, &f, View::default()).unwrap();
        let mut board = Board::open(&p, &rig, None).unwrap();
        let registered = |id| rig.cameras.iter().find(|c| c.id == id).unwrap().clone();
        let shot = &mut board.doc.cut.shots[0];
        assert!(!shot.has_source() && shot.frames >= 12);
        shot.clear_motion();
        shot.camera = registered(9);
        shot.end = Some(registered(9));
        shot.set_camera_key(shot.frames / 3, registered(10))
            .unwrap();
        shot.set_camera_key(shot.frames * 2 / 3, registered(10))
            .unwrap();
        board.doc.pos.head = shot.frames / 3;
        board.doc.cut.validate().unwrap();
        let origin = f.preset.filters.as_ref().unwrap().origin.unwrap();
        let bake = Bake::snapshot(&board, origin);
        let path = transfer::export(p, f, rig, bake).unwrap();
        println!("Verified {}", path.display());
    }
}
