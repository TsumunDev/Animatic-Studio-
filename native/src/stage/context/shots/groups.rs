//! Camera-only proposals. The transport writes receipts in the profile, never a project.
use super::*;
use story::ShotEdit;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Batch {
    pub request_id: String,
    pub session: String,
    pub share_id: u64,
    pub scope: String,
    pub cut_revision: u64,
    pub rig_revision: u64,
    pub actor_ids: Vec<u64>,
    pub alternatives: Vec<Alternative>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene_draft: Option<Draft>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crossing: Option<u32>,
}
const SCENE_MAX: usize = 16;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Draft {
    pub title: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unresolved: Vec<String>,
}
impl Draft {
    fn valid(&self) -> bool {
        prose(&self.title, 96)
            && self.unresolved.len() <= 8
            && self
                .unresolved
                .iter()
                .enumerate()
                .all(|(i, label)| prose(label, 96) && !self.unresolved[..i].contains(label))
    }
}

fn prose(text: &str, max: usize) -> bool {
    !text.trim().is_empty()
        && text.chars().count() <= max
        && text
            .chars()
            .all(|c| c.is_alphanumeric() || " .,;!?'-’()+%°–«»".contains(c))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Alternative {
    pub motivation: String,
    pub shots: Vec<Change>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Change {
    pub shot_id: u64,
    pub camera_id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<Movement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove_motion: Option<bool>,
}

impl Batch {
    fn request(&self, c: &Change) -> Request {
        Request {
            session: self.session.clone(),
            share_id: self.share_id,
            scope: self.scope.clone(),
            cut_revision: self.cut_revision,
            rig_revision: self.rig_revision,
            shot_id: c.shot_id,
            camera_id: Some(c.camera_id),
            roll: None,
            tracking: None,
            motion: c.motion.clone(),
        }
    }
    fn valid(&self) -> bool {
        let Some(first) = self.alternatives.first() else {
            return false;
        };
        (1..=48).contains(&self.request_id.len())
            && self
                .request_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            && self.scene_draft.as_ref().is_none_or(Draft::valid)
            && (1..=4).contains(&self.actor_ids.len())
            && self
                .actor_ids
                .iter()
                .enumerate()
                .all(|(i, id)| *id != 0 && !self.actor_ids[..i].contains(id))
            && self.rig_revision > 0
            && self.alternatives.len() <= 3
            && (1..=if self.scene_draft.is_some() {
                SCENE_MAX
            } else {
                4
            })
                .contains(&first.shots.len())
            && self.alternatives.iter().enumerate().all(|(i, a)| {
                prose(&a.motivation, 160)
                    && a.shots.len() == first.shots.len()
                    && !self.alternatives[..i].iter().any(|b| b.shots == a.shots)
                    && a.shots.iter().zip(&first.shots).all(|(change, base)| {
                        change.shot_id == base.shot_id
                            && change.keep != Some(false)
                            && (change.keep.is_none()
                                || self.scene_draft.is_some()
                                    && change.motion.is_none()
                                    && change.remove_motion.is_none())
                            && change.remove_motion != Some(false)
                            && !(change.remove_motion.is_some() && change.motion.is_some())
                            && self.request(change).valid()
                    })
            })
    }

    pub fn edits(
        &self,
        a: &Alternative,
        shots: &[Interval],
        cameras: &[Camera],
    ) -> R<Vec<ShotEdit>> {
        let first = shots
            .iter()
            .position(|s| s.id == a.shots[0].shot_id)
            .ok_or(ERROR)?;
        let rows = shots.get(first..first + a.shots.len()).ok_or(ERROR)?;
        let start = rows[0].start;
        let end = rows.last().ok_or(ERROR)?.end_exclusive;
        if end > MAX
            || self.scene_draft.is_some() && (first != 0 || start != 0 || rows.len() != shots.len())
            || rows.windows(2).any(|p| p[0].end_exclusive != p[1].start)
            || [self.line, self.contact, self.crossing]
                .into_iter()
                .flatten()
                .any(|at| !(start..end).contains(&at))
        {
            return Err(ERROR.into());
        }
        let get = |id: u64| {
            cameras
                .iter()
                .find(|c| c.id == id && c.revision > 0 && !c.locked)
                .ok_or(ERROR)
        };
        let mut edits = Vec::new();
        for (c, row) in a.shots.iter().zip(rows) {
            if c.shot_id != row.id || row.start >= row.end_exclusive {
                return Err(ERROR.into());
            }
            if c.keep == Some(true) {
                if c.camera_id != row.camera_id {
                    return Err(ERROR.into());
                }
                edits.push(ShotEdit {
                    shot_id: c.shot_id,
                    camera: None,
                    movement: None,
                    tracking: None,
                    roll: 0,
                });
                continue;
            }
            let cam = get(c.camera_id)?;
            let old = get(row.camera_id)?;
            if row.linked
                || row.locked
                || old.revision != row.camera_revision
                || (c.motion.is_none() && row.end_camera_id.is_some() != c.remove_motion.is_some())
                || old.view.ortho != cam.view.ortho
                || (cam.view.aspect - old.view.aspect).abs() > 0.0001
            {
                return Err(ERROR.into());
            }
            cam.view.validate()?;
            if let Some(id) = row.end_camera_id {
                get(id)?;
            }
            for &(_, id, revision) in &row.path {
                if get(id)?.revision != revision {
                    return Err(ERROR.into());
                }
            }
            let movement = self
                .request(c)
                .resolve_motion(cameras, row.end_exclusive - row.start)?;
            if let Some(m) = &movement
                && (m.arrival.locked || m.via.iter().any(|k| k.camera.locked))
            {
                return Err(ERROR.into());
            }
            edits.push(ShotEdit {
                shot_id: c.shot_id,
                camera: Some(cam.clone()),
                movement,
                tracking: None,
                roll: 0,
            });
        }
        // A no-op candidate must not make its siblings impossible to preview.
        if a.shots.iter().zip(rows).all(|(c, row)| {
            c.keep == Some(true)
                || c.camera_id == row.camera_id
                    && match &c.motion {
                        None => row.end_camera_id.is_none(),
                        Some(m) => {
                            row.end_camera_id == Some(m.end_camera_id)
                                && row.interpolation.as_deref() == Some(m.interpolation.label())
                                && m.keys
                                    .iter()
                                    .map(|k| (k.at, k.camera_id))
                                    .eq(row.path.iter().map(|&(at, id, _)| (at, id)))
                        }
                    }
        }) {
            return Err(ERROR.into());
        }
        Ok(edits)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Group {
    pub batch: Batch,
    pub project: Option<String>,
    pub id: String,
    // Zero is a rejection. A positive number identifies the approved alternative.
    pub decision: Option<u8>,
}
impl Group {
    fn key(&self) -> R<String> {
        Ok(format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&(&self.batch, &self.project)).map_err(|_| ERROR)?)
        ))
    }
    pub fn same_share(&self, session: &str, share_id: u64) -> bool {
        self.batch.session == session && self.batch.share_id == share_id
    }
    pub fn check(&self, live: &Value) -> R<Vec<Interval>> {
        let b = &self.batch;
        if live["session"] != b.session || live["scene"]["actor_details"]["share_id"] != b.share_id
        {
            return Err(ERROR.into());
        }
        let s: Scene = serde_json::from_value(live["scene"].clone()).map_err(|_| ERROR)?;
        if s.scope != b.scope
            || s.cut_revision != b.cut_revision
            || s.rig_revision != b.rig_revision
            || s.camera_pending
            || s.cut_pending
            || s.playing
            || s.proposal_preview
            || s.mode != Mode::Stage
            || !b.actor_ids.iter().all(|id| {
                s.actor_details
                    .as_ref()
                    .is_some_and(|cast| cast.contains_actor(*id))
                    && s.items.iter().any(|a| a.id == *id && a.visible)
            })
        {
            return Err(ERROR.into());
        }
        let rows = s.shots.ok_or(ERROR)?;
        let cams = s.cameras.ok_or(ERROR)?;
        for a in &b.alternatives {
            b.edits(a, &rows, &cams)?;
        }
        Ok(rows)
    }
}
impl Entry for Group {
    const FILE: &str = "shot-groups-v1.json";
    const LOCK: &str = "shot-groups.lock";
    const MAX_COUNT: usize = 16;
    const MAX_BYTES: u64 = 256 * 1024;
    fn id(&self) -> &str {
        &self.id
    }
    fn valid(&self) -> bool {
        self.batch.valid()
            && self
                .decision
                .is_none_or(|d| usize::from(d) <= self.batch.alternatives.len())
            && self.key().is_ok_and(|id| id == self.id)
    }
}
fn parse(args: Value, project: Option<String>) -> R<Group> {
    let batch: Batch = serde_json::from_value(args.clone()).map_err(|_| ERROR)?;
    if !batch.valid() || serde_json::to_value(&batch).map_err(|_| ERROR)? != args {
        return Err(ERROR.into());
    }
    let mut group = Group {
        batch,
        project,
        id: String::new(),
        decision: None,
    };
    group.id = group.key()?;
    Ok(group)
}

fn replay<'a>(offers: &'a [Group], offer: &Group) -> R<Option<&'a Group>> {
    if let Some(old) = offers.iter().find(|g| {
        g.same_share(&offer.batch.session, offer.batch.share_id)
            && g.batch.request_id == offer.batch.request_id
    }) {
        if old.id != offer.id {
            return Err(ERROR.into());
        }
        return Ok(Some(old));
    }
    Ok(None)
}
pub(in crate::stage::context) fn queue_group(
    root: &Path,
    project: Option<String>,
    live: &Value,
    share_id: u64,
    args: Value,
) -> R<Value> {
    let offer = parse(args, project)?;
    let b = &offer.batch;
    let mut result = json!({"status":"pending_desktop_review","proposal_id":offer.id,"request_id":b.request_id,"session":b.session,"share_id":share_id,"scope":b.scope,"cut_revision":b.cut_revision,"rig_revision":b.rig_revision,"actor_ids":b.actor_ids,"line":b.line,"contact":b.contact,"crossing":b.crossing,"alternatives":b.alternatives,"fps":24,"preserved":["actors","attachments","set","tracking","composition","timing","cues"]});
    update::<Group>(root, |offers| {
        if b.share_id != share_id
            || !gateway::owns_share(root, &b.session, share_id, offer.project.as_deref())
        {
            return Err(ERROR.into());
        }
        offers.retain(|g| {
            g.same_share(&b.session, share_id)
                || (g.project == offer.project
                    && g.decision.is_some_and(|d| d > 0)
                    && g.batch.scene_draft.is_some())
        });
        let old = replay(offers, &offer)?;
        if let Some(d) = old.and_then(|g| g.decision) {
            result["status"] = json!(if d == 0 { "rejected" } else { "accepted" });
            result["decision"] = json!(d);
            return Ok(());
        }
        let rows = offer.check(live)?;
        result["before"] = json!(
            rows.iter()
                .filter(|row| b.alternatives[0].shots.iter().any(|c| c.shot_id == row.id))
                .collect::<Vec<_>>()
        );
        if let Some(draft) = &b.scene_draft {
            result["scene_draft"] = json!(draft);
            if !draft.unresolved.is_empty() {
                result["status"] = json!("review_with_unresolved_resources");
            }
        }
        if old.is_none() {
            if offers.iter().filter(|g| g.decision.is_none()).count() >= 4 {
                return Err(ERROR.into());
            }
            while offers.len() >= Group::MAX_COUNT {
                let historical = offers
                    .iter()
                    .position(|g| !g.same_share(&b.session, share_id))
                    .ok_or(ERROR)?;
                offers.remove(historical);
            }
            enqueue(offers, offer.clone())?;
        }
        Ok(())
    })?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request() -> Value {
        json!({"request_id":"duo_1","session":"123-12","share_id":4,"scope":"a".repeat(64),"cut_revision":4,"rig_revision":7,"actor_ids":[1,2],"line":168,"crossing":167,"contact":169,
        "alternatives":[
            {"motivation":"Champ et contrechamp","shots":[{"shot_id":2,"camera_id":3},{"shot_id":3,"camera_id":4}]},
            {"motivation":"Le duo au bord de la rivière","shots":[{"shot_id":2,"camera_id":4},{"shot_id":3,"camera_id":4}]},
            {"motivation":"Accompagner le mouvement","shots":[{"shot_id":2,"camera_id":3,"motion":{"end_camera_id":4,"keys":[],"interpolation":"smooth"}},{"shot_id":3,"camera_id":3}]}
        ]})
    }
    #[test]
    fn ranges_camera_locks_and_explicit_motion_removal() {
        let mut batch = parse(request(), None).unwrap().batch;
        let mut cameras = vec![3, 4]
            .into_iter()
            .map(|id| Camera {
                id,
                revision: 1,
                view: View::default(),
                locked: false,
                name: format!("Caméra {id}"),
            })
            .collect::<Vec<_>>();
        let mut rows = vec![];
        for (id, start, end) in [(2, 72, 168), (3, 168, 216)] {
            rows.push(Interval {
                id,
                start,
                end_exclusive: end,
                camera_id: 3,
                camera_revision: 1,
                end_camera_id: None,
                tracking: None,
                cue_count: 1,
                path: vec![],
                interpolation: None,
                second_actor: None,
                locked: false,
                linked: false,
            });
        }
        let eval = |b: &Batch, shots: &[Interval], cams: &[Camera]| {
            b.edits(&b.alternatives[0], shots, cams)
        };
        assert!(eval(&batch, &rows, &cameras).is_ok());
        batch.line = Some(216);
        assert!(eval(&batch, &rows, &cameras).is_err());
        batch.line = Some(168);
        cameras[1].locked = true;
        assert!(eval(&batch, &rows, &cameras).is_err());
        cameras[1].locked = false;
        rows[0].end_camera_id = Some(4);
        assert!(eval(&batch, &rows, &cameras).is_err());
        batch.alternatives[0].shots[0].remove_motion = Some(true);
        assert!(eval(&batch, &rows, &cameras).is_ok());
        rows[1].linked = true;
        assert!(eval(&batch, &rows, &cameras).is_err());
    }
    #[test]
    fn full_scene_keeps_protected_shots_and_refuses_partial_coverage() {
        let cameras: Vec<_> = (3..=4)
            .map(|id| Camera {
                id,
                revision: 1,
                locked: false,
                name: format!("Caméra {id}"),
                view: View::default(),
            })
            .collect();
        let rows: Vec<Interval> = (0..6)
            .map(|i| {
                serde_json::from_value(json!({
                    "id":i+1, "start": i*40, "end_exclusive": (i+1)*40, "locked": i==0,
                    "camera_id":3, "camera_revision":1, "end_camera_id": null, "cue_count":0
                }))
                .unwrap()
            })
            .collect();
        let mut raw = request();
        raw["scene_draft"] = json!({"title":"Scène du retour","unresolved":["Clip de marche"]});
        raw["alternatives"] = json!([{"motivation":"Passage au plan large","shots":
            rows.iter().enumerate().map(|(i, row)| if i == 2 {
                json!({"shot_id":row.id,"camera_id":4})
            } else {
                json!({"shot_id":row.id,"camera_id":3,"keep":true})
            }).collect::<Vec<_>>()
        }]);
        let batch = parse(raw.clone(), None).unwrap().batch;
        let edits = batch
            .edits(&batch.alternatives[0], &rows, &cameras)
            .unwrap();
        assert_eq!(edits.len(), 6);
        assert!(edits[0].camera.is_none() && edits[2].camera.as_ref().unwrap().id == 4);
        let mut partial = batch.alternatives[0].clone();
        partial.shots.pop();
        assert!(batch.edits(&partial, &rows, &cameras).is_err());
        let mut wrong = batch.alternatives[0].clone();
        wrong.shots[0].keep = None;
        wrong.shots[0].camera_id = 4;
        assert!(batch.edits(&wrong, &rows, &cameras).is_err());
        raw["scene_draft"]["unresolved"] = json!(["../source privée"]);
        assert!(parse(raw, None).is_err());
    }
    #[test]
    fn replay_uses_identity_and_payload_even_after_closing() {
        let g = parse(request(), None).unwrap();
        assert!(g.valid());
        assert!(!g.same_share("123-12", 5));
        assert!(!g.same_share("124-12", 4));
        let mut inbox = vec![g.clone()];
        assert_eq!(replay(&inbox, &g).unwrap(), Some(&g));
        inbox[0].decision = Some(3);
        assert_eq!(replay(&inbox, &g).unwrap().unwrap().decision, Some(3));
        let mut changed = request();
        changed["line"] = json!(167);
        assert!(replay(&inbox, &parse(changed, None).unwrap()).is_err());
        inbox[0].batch.actor_ids = vec![2];
        assert!(!inbox[0].valid());
    }
    #[test]
    fn reject_unknown_fields_private_data_duplicates_and_partial_groups() {
        for value in [
            json!("C:/private"),
            json!("file:///tmp"),
            json!("..\\model"),
            json!(""),
        ] {
            let mut r = request();
            r["alternatives"][0]["motivation"] = value;
            assert!(parse(r, None).is_err());
        }
        let mut r = request();
        r["alternatives"][0]["shots"][1]["tracking"] = json!({});
        assert!(parse(r, None).is_err());
        let mut r = request();
        r["alternatives"][1]["shots"][1]["shot_id"] = json!(9);
        assert!(parse(r, None).is_err());
        let mut r = request();
        r["alternatives"][1] = r["alternatives"][0].clone();
        assert!(parse(r, None).is_err());
        let mut r = request();
        r["alternatives"]
            .as_array_mut()
            .unwrap()
            .push(request()["alternatives"][0].clone());
        assert!(parse(r, None).is_err());
        let mut r = request();
        r["line"] = Value::Null;
        assert!(parse(r, None).is_err());
    }
}
