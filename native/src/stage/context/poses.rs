//! Actor poses at the shared playhead. The Board owns every accepted edit.
use super::*;
use inbox::{Entry, enqueue, update};
use performance::validate_root_pose;
mod joints;
mod review;
pub(super) use review::Review;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct KeySpan {
    at_cursor: bool,
    previous: Option<u32>,
    next: Option<u32>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SharedCast {
    share_id: u64,
    ready: bool,
    selected: Option<u64>,
    keys: Vec<(u64, KeySpan)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    selected_rig: Option<joints::Rig>,
}

impl SharedCast {
    pub(super) fn contains_actor(&self, id: u64) -> bool {
        self.keys.iter().any(|(actor, _)| *actor == id)
    }
    pub(super) fn from_live(live: &Live, share_id: u64) -> Self {
        let frame = live.board.doc.pos.head;
        let keys: Vec<_> = live
            .board
            .doc
            .cut
            .cast
            .items
            .iter()
            .filter(|item| item.actor())
            .map(|item| {
                let i = item.keys.partition_point(|key| key.at < frame);
                let at_cursor = item.keys.get(i).is_some_and(|key| key.at == frame);
                let span = KeySpan {
                    at_cursor,
                    previous: i.checked_sub(1).map(|p| item.keys[p].at),
                    next: item.keys.get(i + usize::from(at_cursor)).map(|key| key.at),
                };
                (item.id, span)
            })
            .collect();
        let selected = live
            .editor
            .selected
            .filter(|id| keys.iter().any(|(actor, _)| actor == id));
        let selected_rig = live
            .board
            .doc
            .cut
            .cast
            .items
            .iter()
            .find(|item| Some(item.id) == selected)
            .and_then(|item| joints::Rig::from_item(item, frame));
        Self {
            share_id,
            ready: live.pose_ready(),
            selected,
            keys,
            selected_rig,
        }
    }

    fn span(&self, id: u64) -> Option<KeySpan> {
        self.keys
            .iter()
            .find(|(actor, _)| *actor == id)
            .map(|v| v.1)
    }
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pose {
    position: [f64; 3],
    yaw: f32,
}

impl Pose {
    fn from_subject(s: &Subject) -> Self {
        Self {
            position: s.position,
            yaw: s.yaw,
        }
    }

    fn same(self, other: Self) -> bool {
        self.yaw == other.yaw
            && self
                .position
                .iter()
                .zip(other.position)
                .all(|(a, b)| (a - b).abs() < 1e-8)
    }

    fn label(self) -> String {
        let [x, y, z] = self.position;
        format!("XYZ {x:.2}  {y:.2}  {z:.2} · lacet {:.1}°", self.yaw)
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    session: String,
    share_id: u64,
    scope: String,
    cut_revision: u64,
    head: u32,
    actor_id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pose: Option<Pose>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    articulation: Option<joints::Edit>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Offer {
    id: String,
    project: Option<String>,
    request: Request,
    actor_name: String,
    before: Pose,
    key_span: KeySpan,
    attached_items: Vec<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    joint_changes: Vec<joints::Change>,
}

impl Entry for Offer {
    const FILE: &str = "pose-inbox-v1.json";
    const LOCK: &str = "pose-inbox.lock";
    fn id(&self) -> &str {
        &self.id
    }
    fn valid(&self) -> bool {
        self.id.len() == 64
            && self.request.scope.len() == 64
            && self.request.session.len() <= 64
            && self.actor_name.len() <= 128
            && self.attached_items.len() <= 95
            && self.request.valid()
            && self.request.articulation.as_ref().map_or_else(
                || self.joint_changes.is_empty(),
                |edit| {
                    edit.rotations.len() == self.joint_changes.len()
                        && edit.rotations.iter().zip(&self.joint_changes).all(
                            |((id, rotation), change)| {
                                *id == change.bone_id
                                    && *rotation == change.after
                                    && change.name.len() <= 63
                            },
                        )
                },
            )
    }
}

impl Request {
    fn valid(&self) -> bool {
        (self.pose.is_some() || self.articulation.is_some())
            && self
                .pose
                .is_none_or(|pose| validate_root_pose(pose.position, pose.yaw).is_ok())
            && self.articulation.as_ref().is_none_or(joints::Edit::valid)
    }
}

impl Offer {
    fn after(&self) -> Pose {
        self.request.pose.unwrap_or(self.before)
    }
}

fn parse(live: &Value, share_id: u64) -> R<(Scene, SharedCast)> {
    let mut scene: Scene =
        serde_json::from_value(live["scene"].clone()).map_err(|_| "Scène absente.")?;
    let actors = scene
        .actor_details
        .take()
        .filter(|actors| actors.share_id == share_id && share_id != 0)
        .ok_or("Distribution non partagée.")?;
    Ok((scene, actors))
}

pub(super) fn report(live: &Value, share_id: u64) -> R<Value> {
    let (scene, actors) = parse(live, share_id)?;
    let cast = scene
        .items
        .iter()
        .filter_map(|item| {
            let keys = actors.span(item.id)?;
            Some(json!({
                "id": item.id, "name": item.name, "model": item.model, "clip": item.clip,
                "pose": Pose::from_subject(item), "visible": item.visible, "locked": item.locked,
                "key_span": keys, "attached_items": attached(&scene.items, item.id),
                "root_framing": framing::root(&scene, item)
            }))
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "version": 1, "session": live["session"], "age_ms": live["age_ms"],
        "share_id": share_id, "scope": scene.scope, "cut_revision": scene.cut_revision,
        "head": scene.head, "fps": 24, "selected": actors.selected, "ready": actors.ready,
        "actors": cast, "selected_rig": actors.selected_rig
    }))
}

fn attached(items: &[Subject], actor: u64) -> Vec<u64> {
    items
        .iter()
        .filter(|i| i.parent == Some(actor))
        .map(|i| i.id)
        .collect()
}

fn prepare(live: &Value, share_id: u64, project: Option<String>, mut r: Request) -> R<Offer> {
    if !r.valid() {
        return Err("Pose invalide.".into());
    }
    if live["session"] != r.session || share_id != r.share_id {
        return Err("Partage modifié.".into());
    }
    let (scene, actors) = parse(live, share_id)?;
    let actor = scene
        .items
        .iter()
        .find(|i| i.id == r.actor_id && i.visible && !i.locked && i.parent.is_none())
        .ok_or("Sélectionne un acteur visible et déverrouillé.")?;
    let key_span = actors.span(actor.id).ok_or("Acteur absent.")?;
    if !actors.ready
        || scene.scope != r.scope
        || scene.cut_revision != r.cut_revision
        || scene.head != r.head
        || actors.selected != Some(actor.id)
    {
        return Err("Sélection ou curseur modifié.".into());
    }
    let before = Pose::from_subject(actor);
    let joint_changes = if let Some(edit) = &mut r.articulation {
        edit.rotations.sort_by_key(|rotation| rotation.0);
        actors
            .selected_rig
            .as_ref()
            .filter(|rig| rig.actor_id == actor.id)
            .ok_or("Squelette indisponible.")?
            .changes(edit)?
    } else {
        Vec::new()
    };
    if r.pose.is_none_or(|pose| before.same(pose))
        && joint_changes
            .iter()
            .all(|change| change.before == change.after)
    {
        return Err("Pose inchangée.".into());
    }
    let id = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&r).map_err(|_| "Proposition invalide.")?)
    );
    Ok(Offer {
        id,
        project,
        request: r,
        actor_name: actor.name.clone(),
        before,
        key_span,
        attached_items: attached(&scene.items, actor.id),
        joint_changes,
    })
}

pub(super) fn queue(
    root: &Path,
    project: Option<String>,
    live: &Value,
    share_id: u64,
    args: Value,
) -> R<Value> {
    let request = serde_json::from_value(args).map_err(|_| "Pose invalide.")?;
    let offer = prepare(live, share_id, project, request)?;
    let r = &offer.request;
    let response = json!({
        "proposal_id": offer.id, "status": "pending_desktop_review",
        "actor_id": r.actor_id, "actor_name": offer.actor_name, "head": r.head,
        "session": r.session, "share_id": r.share_id, "scope": r.scope, "cut_revision": r.cut_revision,
        "before": offer.before, "after": offer.after(), "key_span": offer.key_span,
        "attached_items": offer.attached_items, "joint_changes": offer.joint_changes,
        "rig_id": r.articulation.as_ref().map(|edit| &edit.rig_id)
    });
    update::<Offer>(root, |offers| {
        let r = &offer.request;
        if !gateway::owns_share(root, &r.session, share_id, offer.project.as_deref()) {
            return Err("Partage périmé.".into());
        }
        offers.retain(|o| o.request.session == r.session && o.request.share_id == share_id);
        enqueue(offers, offer)
    })?;
    Ok(response)
}

#[cfg(test)]
mod tests;
