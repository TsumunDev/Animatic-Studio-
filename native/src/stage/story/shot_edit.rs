//! Reviewed shot changes use the same integer-frame cut and validation as manual edits.
use super::*;

#[derive(Clone, Debug, PartialEq)]
pub(in crate::stage) struct CameraMove {
    pub arrival: Camera,
    pub via: Vec<CameraKey>,
    pub curve: Interpolation,
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::stage) struct ShotEdit {
    pub movement: Option<CameraMove>,
    pub tracking: Option<Tracking>,
    pub shot_id: u64,
    pub camera: Option<Camera>,
    /// Positive values give frames to this shot, taking them from the next.
    pub roll: i32,
}

impl ShotEdit {
    // Only called on the private copy made by Board::prepare_edit.
    fn stage(&self, cut: &mut Cut, rig: &Rig) -> R<()> {
        let i = cut.shot_index(self.shot_id)?;
        // Proposals never own the composition. Changing its primary anchor requires a local edit.
        if cut.shots[i].composition.is_some()
            && let Some(requested) = self.tracking
            && cut.shots[i]
                .tracking
                .is_none_or(|current| current.actor != requested.actor)
        {
            return Err(
                "Cible incompatible avec la composition. Change la cible dans l’inspecteur.".into(),
            );
        }
        if let Some(t) = self.tracking {
            let shot = &mut cut.shots[i];
            if shot.has_source()
                || !cut
                    .cast
                    .items
                    .iter()
                    .any(|a| a.id == t.actor && a.visible && a.actor())
            {
                return Err("Le suivi exige un acteur visible et un plan sans rendu lié.".into());
            }
            shot.tracking = Some(t);
        }
        if let Some(camera) = &self.camera {
            let shot = &mut cut.shots[i];
            if shot.end.is_some() && self.movement.is_none() {
                return Err(
                    "Le plan comporte un mouvement. Choisis ses deux caméras dans l’inspecteur."
                        .into(),
                );
            }
            if shot.has_source() {
                return Err(
                    "Reviens à la caméra dans l’inspecteur avant de remplacer ce cadrage.".into(),
                );
            }
            shot.camera = camera.clone();
            if let Some(path) = &self.movement {
                shot.end = Some(path.arrival.clone());
                shot.path.clone_from(&path.via);
                shot.interpolation = path.curve;
            }
            rig.check_saved_cameras(shot.cameras())?;
        } else if self.movement.is_some() {
            return Err("Caméra de départ manquante.".into());
        }
        if self.roll != 0 {
            cut.roll(i + 1, self.roll)?;
        }
        Ok(())
    }
}

impl Board {
    fn check_shot_scope(&self, rig: &Rig) -> R<()> {
        if Self::rig_scope(rig)? != self.doc.scope.as_str() {
            return Err("Le registre des caméras ne correspond pas à cette scène.".into());
        }
        if self.shot_dialog_open() || self.duration_draft.is_some() {
            return Err("Termine la modification du plan dans l’inspecteur.".into());
        }
        Ok(())
    }

    pub(in crate::stage) fn preview_shot_edit(&self, rig: &Rig, edit: &ShotEdit) -> R<Cut> {
        self.check_shot_scope(rig)?;
        let (next, _) = self
            .prepare_edit(|cut, _| edit.stage(cut, rig))?
            .ok_or("Plan inchangé.")?;
        Ok(next)
    }

    pub(in crate::stage) fn apply_shot_edit(
        &mut self,
        project: &Project,
        rig: &Rig,
        edit: &ShotEdit,
        preview: &Cut,
    ) -> R<()> {
        self.check_shot_scope(rig)?;
        if rig.record_path().parent() != Some(project.root.as_path()) {
            return Err("Le registre des caméras appartient à un autre projet.".into());
        }
        // Keep the playhead and loop on scene time. Only the manual cut
        // inspector moves them to follow a boundary during an interactive roll.
        self.edit_saved(project, |cut, _| {
            edit.stage(cut, rig)?;
            if cut != preview {
                return Err("L’aperçu du plan a changé. Relance la comparaison.".into());
            }
            Ok(())
        })
    }
}

// Alternatives change snapshots only. Keep the edit boundary stricter than the single-shot inspector.
fn stage_group(cut: &mut Cut, rig: &Rig, edits: &[ShotEdit]) -> R<()> {
    let bad = "Sélection de plans invalide ou caméra verrouillée.";
    if !(1..=16).contains(&edits.len()) {
        return Err(bad.into());
    }
    let first = cut.shot_index(edits[0].shot_id)?;
    for (offset, edit) in edits.iter().enumerate() {
        let shot = cut.shots.get(first + offset).ok_or(bad)?;
        if edit.roll != 0 || edit.tracking.is_some() || shot.id != edit.shot_id {
            return Err(bad.into());
        }
        let Some(camera) = edit.camera.as_ref() else {
            if edit.movement.is_some() {
                return Err(bad.into());
            }
            continue;
        };
        if shot.card.protects_performance()
            || shot.cameras().any(|c| c.locked)
            || shot.camera.view.ortho != camera.view.ortho
            || (shot.camera.view.aspect - camera.view.aspect).abs() > 0.0001
        {
            return Err(bad.into());
        }
        rig.check_saved_cameras(shot.cameras())?;
        // A group describes the complete replacement. The group parser requires
        // remove_motion=true to submit a static replacement for a moving shot.
        if edit.movement.is_none() && shot.end.is_some() {
            cut.shots[first + offset].clear_motion();
        }
        edit.stage(cut, rig)?;
        if cut.shots[first + offset].cameras().any(|c| c.locked) {
            return Err(bad.into());
        }
    }
    Ok(())
}

impl Board {
    pub(in crate::stage) fn preview_camera_group(&self, rig: &Rig, edits: &[ShotEdit]) -> R<Cut> {
        self.check_shot_scope(rig)?;
        self.prepare_edit(|cut, _| stage_group(cut, rig, edits))?
            .map(|pair| pair.0)
            .ok_or_else(|| "Ce groupe ne change aucun plan.".into())
    }
    pub(in crate::stage) fn apply_camera_group(
        &mut self,
        project: &Project,
        rig: &Rig,
        edits: &[ShotEdit],
        preview: &Cut,
    ) -> R<()> {
        self.check_shot_scope(rig)?;
        let scope = self.doc.scope.clone();
        self.edit_saved(project, |cut, _| {
            if rig.record_path().parent() != Some(project.root.as_path())
                || Document::load(&project.root, &scope)?.cut != *cut
            {
                return Err("Montage ou registre modifié. Recharge la scène.".into());
            }
            stage_group(cut, rig, edits)?;
            if cut != preview {
                return Err("Comparaison périmée.".into());
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Frame, State, canonical};
    use std::fs;

    // Real lock and document publication, without opening any world or host application.
    struct Fixture {
        project: Project,
        rig: Rig,
        board: Board,
    }

    impl Fixture {
        fn new() -> Self {
            let time = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let root = std::env::temp_dir().join(format!("gx-shot-{}-{time}", std::process::id()));
            fs::create_dir(&root).unwrap();
            let root = canonical(&root).unwrap();
            let binding = serde_json::json!({"version":1,"world":root.join("unused"),"world_id":"ab".repeat(32),"assets":null,"packs":[]});
            fs::write(
                root.join("geonexis.json"),
                serde_json::to_vec(&binding).unwrap(),
            )
            .unwrap();
            fs::write(root.join("studio.lock"), []).unwrap();
            fs::write(
                root.join("locations.json"),
                serde_json::to_vec(&State::default()).unwrap(),
            )
            .unwrap();
            let frame = Frame {
                slate: Default::default(),
                dimension: "minecraft:overworld".into(),
                preset: crate::Preset {
                    bounds: Some([175, -64, 187, -54]),
                    ..Default::default()
                },
            };
            let project = Project {
                binding: serde_json::from_value(binding).unwrap(),
                dimensions: vec![crate::Dimension {
                    id: frame.dimension.clone(),
                    region_dir: root.clone(),
                    chunk_bounds: None,
                    chunk_count: 0,
                    regions: vec![],
                }],
                tools: crate::Tools {
                    engine: PathBuf::new(),
                    pipeline: PathBuf::new(),
                    python: None,
                    blender: None,
                },
                root,
            };
            let mut rig = Rig::open(&project, &frame, View::default()).unwrap();
            for index in 0..6 {
                rig.add(View {
                    eye: [f64::from(index), 5., 6.],
                    ..Default::default()
                })
                .unwrap();
            }
            rig.save().unwrap();
            let mut board = super::super::tests::example(&rig.cameras);
            board.doc.scope = Board::open(&project, &rig, None).unwrap().doc.scope;
            board.doc.cut.cast = crate::stage::performance::tests::valley();
            board.doc.pos.range = Some([144, 192]);
            board.doc.pos.repeat = true;
            board.doc.publish(&project.root).unwrap();
            Self {
                project,
                rig,
                board,
            }
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let root = &self.project.root;
            for name in ["studio.lock", "locations.json", "geonexis.json"] {
                let _ = fs::remove_file(root.join(name));
            }
            let _ = fs::remove_file(self.rig.record_path());
            let _ = fs::remove_file(root.join(format!("storyboard-{}.json", self.board.doc.scope)));
            let _ = fs::remove_dir(root);
        }
    }

    #[test]
    fn camera_groups_preserve_the_line_at_seven_seconds_and_undo_as_one() {
        let mut f = Fixture::new();
        let b = &mut f.board;
        let before = b.doc.cut.clone();
        let revision = b.doc.revision;
        let change = |index: usize, cam: usize| ShotEdit {
            shot_id: before.shots[index].id,
            camera: Some(f.rig.cameras[cam].clone()),
            movement: None,
            tracking: None,
            roll: 0,
        };
        let mut edits = [change(2, 1), change(3, 3)];
        let preview = b.preview_camera_group(&f.rig, &edits).unwrap();
        assert_eq!(b.doc.cut, before);
        assert_eq!(preview.start(2), 168);
        assert_eq!(preview.shots[2].cues[0].absolute(168), 168);
        assert_eq!(preview.cast, before.cast);
        assert_eq!(preview.marks, before.marks);
        assert_eq!(preview.total(), before.total());
        assert_eq!(preview.locate(167), Some((1, 95)));
        edits[1].roll = 1;
        assert!(
            b.apply_camera_group(&f.project, &f.rig, &edits, &preview)
                .is_err()
        );
        edits[1] = change(4, 3);
        assert!(b.preview_camera_group(&f.rig, &edits).is_err());
        edits[1] = change(3, 0);
        assert!(
            b.apply_camera_group(&f.project, &f.rig, &edits, &preview)
                .is_err()
        );
        assert_eq!(b.doc.cut, before);
        assert!(b.undo.is_empty());
        edits[1] = change(3, 3);
        b.apply_camera_group(&f.project, &f.rig, &edits, &preview)
            .unwrap();
        assert_eq!(b.undo.len(), 1);
        assert_eq!(b.doc.revision, revision + 1);
        assert_eq!(
            Board::open(&f.project, &f.rig, None).unwrap().doc.cut,
            preview
        );
        b.undo(false);
        assert_eq!(b.doc.cut, before);
        assert!(b.flush(&f.project));
        assert_eq!(
            Board::open(&f.project, &f.rig, None).unwrap().doc.cut,
            before
        );
    }

    #[test]
    fn proposals_keep_the_relay_and_refuse_to_retarget_or_truncate_it() {
        let mut f = Fixture::new();
        let b = &mut f.board;
        let first = &mut b.doc.cut.shots[0];
        let anchor = Tracking {
            actor: 1,
            mode: Follow::Aim,
            height: 1.5,
            lead: 0,
        };
        first.tracking = Some(anchor);
        first.composition = Some(super::super::model::Composition {
            second: Some(2),
            transition: Some([6, first.frames - 1]),
            ..Default::default()
        });
        let mut edit = ShotEdit {
            shot_id: first.id,
            movement: None,
            camera: None,
            tracking: Some(Tracking {
                mode: Follow::Travel,
                ..anchor
            }),
            roll: 1,
        };
        let original = b.doc.cut.clone();
        let updated = b.preview_shot_edit(&f.rig, &edit).unwrap();
        assert_eq!(updated.shots[0].composition, original.shots[0].composition);
        edit.roll = -1;
        assert!(b.preview_shot_edit(&f.rig, &edit).is_err());
        edit.roll = 1;
        edit.tracking = Some(Tracking { actor: 2, ..anchor });
        assert!(b.preview_shot_edit(&f.rig, &edit).is_err());
        assert_eq!(b.doc.cut, original);
        assert!(b.undo.is_empty());
    }
    #[test]
    fn valley_roll_at_167_168_preserves_scene_time_and_rejects_stale_preview() {
        let mut f = Fixture::new();
        let b = &mut f.board;
        let before = b.doc.cut.clone();
        let pos = b.doc.pos.clone();
        let edit = ShotEdit {
            shot_id: 2,
            camera: None,
            movement: None,
            tracking: None,
            roll: -1,
        };
        let next = b.preview_shot_edit(&f.rig, &edit).unwrap();
        assert_eq!(b.doc.cut, before);
        assert!(b.undo.is_empty());
        assert_eq!(before.locate(167), Some((1, 95)));
        assert_eq!(next.locate(167), Some((2, 0)));
        assert_eq!(next.locate(168), Some((2, 1)));
        assert_eq!(next.shots[2].cues[0].absolute(167), 168);
        assert_eq!(next.marks, before.marks);
        assert_eq!(next.cast, before.cast);
        assert_eq!((next.total(), next.start(3)), (432, 216));
        let mut peer = Board::open(&f.project, &f.rig, None).unwrap();
        b.apply_shot_edit(&f.project, &f.rig, &edit, &next).unwrap();
        assert_eq!(b.doc.pos, pos);
        assert_eq!(b.doc.cut, next);
        assert!(
            peer.apply_shot_edit(&f.project, &f.rig, &edit, &next)
                .is_err()
        );
        assert_eq!(peer.doc.cut, before);
        assert!(peer.undo.is_empty());
        assert_eq!(Board::open(&f.project, &f.rig, None).unwrap().doc.cut, next);
        b.undo(false);
        assert_eq!(b.doc.cut, before);
        assert!(b.flush(&f.project));
        assert_eq!(
            Board::open(&f.project, &f.rig, None).unwrap().doc.cut,
            before
        );
    }

    #[test]
    fn png_handles_and_relative_cues_are_checked_before_publication() {
        let mut f = Fixture::new();
        let b = &mut f.board;
        let s = &mut b.doc.cut.shots[2];
        s.source =
            Some(serde_json::from_str(r#"{"path":"frames/take0001.png","frames":64}"#).unwrap());
        s.trim = 3;
        s.cues.push(Cue {
            track: 0,
            label: "Voix".into(),
            file: String::new(),
            at: 40,
            locked: false,
        });
        let before = b.doc.cut.clone();
        let mut edit = ShotEdit {
            shot_id: 2,
            camera: None,
            movement: None,
            tracking: None,
            roll: -4,
        };
        assert!(b.preview_shot_edit(&f.rig, &edit).is_err());
        edit.roll = 8;
        assert!(b.preview_shot_edit(&f.rig, &edit).is_err());
        edit.roll = -3;
        let preview = b.preview_shot_edit(&f.rig, &edit).unwrap();
        assert_eq!(preview.shots[2].trim, 0);
        assert_eq!(preview.shots[2].cues[0].absolute(165), 168);
        assert_eq!(preview.shots[2].cues[1].absolute(165), 205);
        edit.shot_id = 3;
        edit.camera = Some(f.rig.cameras[4].clone());
        assert!(b.preview_shot_edit(&f.rig, &edit).is_err());
        assert_eq!(b.doc.cut, before);
    }

    #[test]
    fn camera_and_roll_commit_together_or_not_at_all() {
        let mut f = Fixture::new();
        let b = &mut f.board;
        let before = b.doc.cut.clone();
        let edit = ShotEdit {
            shot_id: 3,
            camera: Some(f.rig.cameras[4].clone()),
            movement: None,
            tracking: None,
            roll: 12,
        };
        let next = b.preview_shot_edit(&f.rig, &edit).unwrap();
        assert_eq!(next.shots[2].camera, f.rig.cameras[4]);
        assert_eq!((next.start(3), next.start(4)), (228, 288));
        let lock = f.project.lock_for_edit().unwrap();
        assert!(b.apply_shot_edit(&f.project, &f.rig, &edit, &next).is_err());
        drop(lock);
        assert!(
            b.apply_shot_edit(&f.project, &f.rig, &edit, &before)
                .is_err()
        );
        for roll in [i32::MIN, i32::MAX, -48, 72] {
            assert!(
                b.preview_shot_edit(
                    &f.rig,
                    &ShotEdit {
                        roll,
                        ..edit.clone()
                    }
                )
                .is_err()
            );
        }
        for shot_id in [2, 6, 999] {
            assert!(
                b.preview_shot_edit(
                    &f.rig,
                    &ShotEdit {
                        shot_id,
                        ..edit.clone()
                    }
                )
                .is_err()
            );
        }
        assert_eq!(b.doc.cut, before);
        assert!(b.undo.is_empty());
        b.apply_shot_edit(&f.project, &f.rig, &edit, &next).unwrap();
        assert_eq!(b.undo.len(), 1);
        assert_eq!(b.doc.cut, next);
        b.undo(false);
        assert_eq!(b.doc.cut, before);
        assert!(b.flush(&f.project));
        let mut peer = f.rig.clone();
        peer.edit(5, "Cadrage modifié".into(), View::default())
            .unwrap();
        peer.save().unwrap();
        assert!(b.apply_shot_edit(&f.project, &f.rig, &edit, &next).is_err());
        assert_eq!(b.doc.cut, before);
        assert!(b.undo.is_empty());
        assert_eq!(
            Board::open(&f.project, &f.rig, None).unwrap().doc.cut,
            before
        );
    }
}
