//! The shared host can describe a cut. Only the desktop can apply it.
use super::*;
use inbox::{Entry, directory, enqueue, load, update};
use reports::Interval;
mod group_review;
mod groups;
mod review;
pub(super) use groups::queue_group;
pub(in crate::stage::context) use review::Review;

const ERROR: &str = "Le plan, le raccord ou le partage a changé.";
const MAX: u32 = 24 * 60 * 10;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Waypoint {
    at: u32,
    camera_id: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Movement {
    end_camera_id: u64,
    interpolation: story::Interpolation,
    keys: Vec<Waypoint>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    #[serde(skip_serializing_if = "Option::is_none")]
    motion: Option<Movement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tracking: Option<story::Tracking>,
    session: String,
    share_id: u64,
    scope: String,
    cut_revision: u64,
    rig_revision: u64,
    shot_id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    camera_id: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    roll: Option<i32>,
}

impl Request {
    fn resolve_motion(&self, cameras: &[Camera], frames: u32) -> R<Option<story::CameraMove>> {
        let Some(m) = &self.motion else {
            return Ok(None);
        };
        if frames < 2 || m.keys.len() > story::MAX_KEYS {
            return Err(ERROR.into());
        }
        let get = |id: u64| {
            cameras
                .iter()
                .find(|c| c.id == id && c.revision > 0)
                .ok_or(ERROR)
        };
        let source = get(self.camera_id.ok_or(ERROR)?)?;
        let compatible = |id: u64| -> R<Camera> {
            let c = get(id)?;
            c.view.validate()?;
            if c.view.ortho != source.view.ortho
                || (c.view.aspect - source.view.aspect).abs() > 0.0001
            {
                return Err(
                    "Les caméras doivent partager le même format et la même projection.".into(),
                );
            }
            Ok(c.clone())
        };
        let mut via = vec![];
        let mut prev = 0;
        for key in &m.keys {
            if key.at <= prev || key.at >= frames - 1 {
                return Err(ERROR.into());
            }
            via.push(story::CameraKey {
                at: key.at,
                camera: compatible(key.camera_id)?,
            });
            prev = key.at;
        }
        Ok(Some(story::CameraMove {
            arrival: compatible(m.end_camera_id)?,
            curve: m.interpolation,
            via,
        }))
    }
    fn valid(&self) -> bool {
        (1..=64).contains(&self.session.len())
            && self
                .session
                .bytes()
                .all(|c| c.is_ascii_digit() || c == b'-')
            && self.share_id > 0
            && self.shot_id > 0
            && self.cut_revision > 0
            && self.scope.len() == 64
            && self.scope.bytes().all(|c| c.is_ascii_hexdigit())
            && (self.camera_id.is_some() || self.roll.is_some() || self.tracking.is_some())
            && self
                .tracking
                .is_none_or(|t| t.actor > 0 && (0.0..=8.0).contains(&t.height) && t.lead <= 24)
            && self.camera_id != Some(0)
            && self.motion.as_ref().is_none_or(|m| {
                self.camera_id.is_some() && m.end_camera_id != 0 && m.keys.len() <= story::MAX_KEYS
            })
            && self.roll.is_none_or(|r| r != 0 && r.unsigned_abs() < MAX)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Delta {
    first: u32,
    cut: u32,
    last: u32,
    next: Option<u64>,
    original_camera: u64,
    original_revision: u64,
    proposed_revision: Option<u64>,
}

impl Delta {
    fn after(&self, r: &Request) -> R<u32> {
        let shifted = self
            .cut
            .checked_add_signed(r.roll.unwrap_or(0))
            .ok_or(ERROR)?;
        if self.first >= self.cut
            || self.cut > self.last
            || self.last > MAX
            || self.next.is_some() != (self.cut < self.last)
            || self.next == Some(r.shot_id)
            || self.proposed_revision.is_some() != r.camera_id.is_some()
            || r.roll.is_some()
                && (self.next.is_none() || shifted <= self.first || shifted >= self.last)
        {
            return Err(ERROR.into());
        }
        Ok(shifted)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Offer {
    id: String,
    project: Option<String>,
    request: Request,
    delta: Delta,
}

impl Offer {
    fn key(&self) -> R<String> {
        let bytes =
            serde_json::to_vec(&(&self.request, &self.delta, &self.project)).map_err(|_| ERROR)?;
        Ok(format!("{:x}", Sha256::digest(bytes)))
    }
    fn same_share(&self, session: &str, share_id: u64) -> bool {
        self.request.session == session && self.request.share_id == share_id
    }
}
impl Entry for Offer {
    const FILE: &'static str = "shot-inbox-v1.json";
    const LOCK: &'static str = "shot-inbox.lock";
    fn id(&self) -> &str {
        &self.id
    }
    fn valid(&self) -> bool {
        self.request.valid()
            && self.delta.after(&self.request).is_ok()
            && self.key().is_ok_and(|key| key == self.id)
    }
}

fn describe(r: &Request, shots: &[Interval], cameras: &[Camera]) -> R<Delta> {
    let i = shots.iter().position(|s| s.id == r.shot_id).ok_or(ERROR)?;
    let shot = &shots[i];
    let adjacent = shots.get(i + 1);
    if adjacent.is_some_and(|s| s.start != shot.end_exclusive) {
        return Err(ERROR.into());
    }
    let proposed_revision = if let Some(id) = r.camera_id {
        let camera = cameras.iter().find(|c| c.id == id).ok_or(ERROR)?;
        camera.view.validate()?;
        if camera.revision == 0
            || (shot.end_camera_id.is_some() && r.motion.is_none())
            || (r.motion.is_none()
                && r.roll.is_none()
                && r.tracking.is_none()
                && camera.id == shot.camera_id
                && camera.revision == shot.camera_revision)
        {
            return Err(ERROR.into());
        }
        Some(camera.revision)
    } else {
        None
    };
    let d = Delta {
        first: shot.start,
        cut: shot.end_exclusive,
        last: adjacent.map_or(shot.end_exclusive, |s| s.end_exclusive),
        next: adjacent.map(|s| s.id),
        original_camera: shot.camera_id,
        original_revision: shot.camera_revision,
        proposed_revision,
    };
    r.resolve_motion(cameras, d.after(r)? - d.first)?;
    Ok(d)
}

fn prepare(live: &Value, share_id: u64, project: Option<String>, request: Request) -> R<Offer> {
    let r = &request;
    if !r.valid()
        || r.share_id != share_id
        || live["session"] != r.session
        || live["scene"]["actor_details"]["share_id"] != share_id
    {
        return Err(ERROR.into());
    }
    let s: Scene = serde_json::from_value(live["scene"].clone()).map_err(|_| ERROR)?;
    if let Some(t) = r.tracking
        && (!s
            .actor_details
            .as_ref()
            .is_some_and(|cast| cast.contains_actor(t.actor))
            || !s
                .items
                .iter()
                .any(|item| item.id == t.actor && item.visible))
    {
        return Err(ERROR.into());
    }
    if s.scope != r.scope
        || s.cut_revision != r.cut_revision
        || s.rig_revision != r.rig_revision
        || s.camera_pending
        || s.cut_pending
        || s.playing
        || s.proposal_preview
        || s.mode != Mode::Stage
    {
        return Err(ERROR.into());
    }
    let delta = describe(
        r,
        s.shots.as_deref().ok_or(ERROR)?,
        s.cameras.as_deref().ok_or(ERROR)?,
    )?;
    let mut offer = Offer {
        id: String::new(),
        request,
        project,
        delta,
    };
    offer.id = offer.key()?;
    Ok(offer)
}

pub(super) fn queue(
    root: &Path,
    project: Option<String>,
    live: &Value,
    share_id: u64,
    args: Value,
) -> R<Value> {
    if ["camera_id", "roll", "motion", "tracking"]
        .iter()
        .any(|k| args.get(k).is_some_and(Value::is_null))
    {
        return Err(ERROR.into());
    }
    let r: Request = serde_json::from_value(args).map_err(|_| ERROR)?;
    let offer = prepare(live, share_id, project, r)?;
    let r = &offer.request;
    let d = &offer.delta;
    let response = json!({
        "status":"pending_desktop_review","proposal_id":offer.id,"session":r.session,"share_id":r.share_id,
        "scope":r.scope,"cut_revision":r.cut_revision,"rig_revision":r.rig_revision,"shot_id":r.shot_id,
        "next_shot_id":d.next,"roll":r.roll.unwrap_or(0),"fps":24,
        "tracking":r.tracking,"motion":r.motion,"before":{"camera_id":d.original_camera,"camera_revision":d.original_revision,"end_exclusive":d.cut},
        "after":{"camera_id":r.camera_id.unwrap_or(d.original_camera),"camera_revision":d.proposed_revision.unwrap_or(d.original_revision),"end_exclusive":d.after(r)?}
    });
    update::<Offer>(root, |offers| {
        // A retired session can never approve its old items. Verify the lease again
        // inside the inbox lock before discarding them.
        if !gateway::owns_share(
            root,
            &offer.request.session,
            share_id,
            offer.project.as_deref(),
        ) {
            return Err(ERROR.into());
        }
        offers.retain(|o| o.same_share(&offer.request.session, share_id));
        enqueue(offers, offer)
    })?;
    Ok(response)
}

#[cfg(test)]
mod tests;
