//! Read-only scene telemetry. One writer per live window. No project-provided paths.
use super::*;
mod framing;
pub(crate) mod gateway;
mod inbox;
mod poses;
pub(crate) mod proposals;
mod reports;
mod shots;
use crate::{
    connector::presence,
    project::{State, atomic, canonical, identity},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::Read,
    sync::mpsc::{SyncSender, sync_channel},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_AGE: u64 = 2500;
const SLOTS: usize = 8;
const LIMIT: u64 = 160 * 1024;
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Subject {
    pub id: u64,
    pub name: String,
    pub model: String,
    pub asset: Option<[u8; 32]>,
    pub position: [f64; 3],
    pub yaw: f32,
    pub clip: String,
    pub parent: Option<u64>,
    pub visible: bool,
    pub locked: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Shot {
    id: u64,
    start: u32,
    end_exclusive: u32,
    camera: Camera,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Scene {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    actor_details: Option<poses::SharedCast>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shots: Option<Vec<reports::Interval>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cameras: Option<Vec<Camera>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    resources: Option<reports::Resources>,
    scope: String,
    slate: crate::project::Slate,
    dimension: String,
    chunks: [i32; 4],
    blocks: Option<[i32; 4]>,
    cut_revision: u64,
    rig_revision: u64,
    head: u32,
    range: [u32; 2],
    duration: u32,
    mode: Mode,
    shot: Option<Shot>,
    free: Option<View>,
    selected_camera: Option<Camera>,
    monitor: Option<Camera>,
    #[serde(default)]
    preview_light: gpu::Light,
    #[serde(default = "default_cast_shadow")]
    cast_shadow: u8,
    proposal_preview: bool,
    follows_cut: bool,
    selected_item: Option<u64>,
    items: Vec<Subject>,
    edited_cells: usize,
    playing: bool,
    monitor_visible: Option<bool>,
    monitor_solo: Option<bool>,
    cut_pending: bool,
    camera_pending: bool,
    view_pending: bool,
}
fn default_cast_shadow() -> u8 {
    gpu::DEFAULT_CAST_SHADOW
}

fn snapshot(f: &Frame, rig: &Rig, b: &story::Board, live: Option<&Live>) -> Scene {
    let doc = &b.doc;
    let cut = &doc.cut;
    let head = doc.pos.head;
    let shot = cut.locate(head).map(|(i, t)| {
        let s = &cut.shots[i];
        let mut camera = s.camera.clone();
        camera.view = cut.shot_view(i, t);
        Shot {
            id: s.id,
            start: head - t,
            end_exclusive: head - t + s.frames,
            camera,
        }
    });
    let selected_camera = rig
        .cameras
        .iter()
        .find(|c| Some(c.id) == rig.selected)
        .cloned();
    let monitor = live.and_then(|l| l.active_camera()).or_else(|| {
        b.monitor()
            .or_else(|| live.map_or_else(|| selected_camera.clone(), |l| l.edit.clone()))
    });
    Scene {
        actor_details: None,
        shots: None,
        cameras: None,
        resources: None,
        scope: doc.scope.clone(),
        slate: f.slate.clone(),
        dimension: f.dimension.clone(),
        chunks: f.bounds(),
        blocks: f.preset.block_bounds,
        cut_revision: doc.revision,
        rig_revision: rig.revision(),
        head,
        range: doc.pos.bounds(cut.duration()),
        duration: cut.duration(),
        mode: b.mode(),
        shot,
        free: (live.is_some() || rig.revision() != 0).then_some(rig.free),
        selected_camera,
        monitor,
        preview_light: live
            .filter(|_| b.mode() == Mode::Stage)
            .map_or(gpu::Light::Day, |l| l.light),
        cast_shadow: live
            .filter(|_| b.mode() == Mode::Stage)
            .map_or_else(default_cast_shadow, |l| l.cast_shadow),
        proposal_preview: live.is_some_and(|l| l.review.preview.is_some()),
        follows_cut: b.follows()
            && !live.is_some_and(|l| l.review.preview.is_some() || l.audition().is_some()),
        selected_item: live
            .and_then(|l| l.editor.selected)
            .filter(|id| cut.cast.items.iter().any(|i| i.id == *id)),
        items: cut.cast.items.iter().map(|i| i.context(head)).collect(),
        edited_cells: cut.cast.changes.len(),
        playing: b.playing.is_some(),
        monitor_visible: live.map(|l| l.monitor || l.solo),
        monitor_solo: live.map(|l| l.solo),
        cut_pending: b.pending,
        camera_pending: live.is_some_and(Live::dirty),
        view_pending: rig.moved(),
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Packet {
    version: u8,
    session: String,
    stamp: u64,
    project_id: Option<String>,
    world_id: String,
    scene: Scene,
}
pub(super) struct Stream {
    pub(super) session: String,
    share: Option<gateway::Share>,
    share_generation: u64,
    tx: SyncSender<(u64, Scene, bool)>,
    next: Instant,
}
impl Stream {
    pub(super) fn start(p: &Project) -> Option<Self> {
        let root = presence::directory(&home::profile()?, &p.root);
        let project = p.clone();
        let path = p.root.clone();
        let world_id = p.binding.world_id.clone();
        let session_id = format!(
            "{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .ok()?
                .as_nanos()
        );
        let session = session_id.clone();
        let (tx, rx) = sync_channel::<(u64, Scene, bool)>(1);
        thread::Builder::new()
            .name("stage-context".into())
            .spawn(move || {
                if fs::create_dir_all(&root).is_err()
                    || canonical(&root).as_deref() != Ok(root.as_path())
                {
                    return;
                }
                let Some((slot, _lock)) = (0..SLOTS).find_map(|i| {
                    let lock = presence::file(&root.join(format!("stage-{i}.lock")), true).ok()?;
                    lock.try_lock().ok()?;
                    Some((i, lock))
                }) else {
                    return;
                };

                let name = format!("stage-{slot}.json");
                let _ = fs::remove_file(root.join(&name));
                let mut wrote = false;
                let mut locations = reports::LocationCache::default();
                while let Ok((stamp, mut scene, sharing)) = rx.recv() {
                    if canonical(&root).as_deref() != Ok(root.as_path()) {
                        break;
                    }
                    if !sharing && presence::active(&path).is_none() {
                        if wrote {
                            let _ = fs::remove_file(root.join(&name));
                            wrote = false;
                        }
                        continue;
                    }
                    let Ok(project_id) = identity::load(&path) else {
                        break;
                    };
                    if sharing && let Some(resources) = &mut scene.resources {
                        resources.check(&project, &mut locations);
                    }
                    let packet = Packet {
                        version: 1,
                        session: session.clone(),
                        stamp,
                        project_id,
                        world_id: world_id.clone(),
                        scene,
                    };
                    if let Ok(bytes) = serde_json::to_vec(&packet)
                        && bytes.len() <= LIMIT as usize
                    {
                        wrote = atomic(&root, &name, &bytes).is_ok() || wrote;
                    }
                }
                if wrote && canonical(&root).as_deref() == Ok(root.as_path()) {
                    let _ = fs::remove_file(root.join(name));
                }
            })
            .ok()?;
        Some(Self {
            share: None,
            share_generation: 0,
            session: session_id,
            tx,
            next: Instant::now(),
        })
    }
}
impl Live {
    pub(super) fn publish_context(&mut self, ctx: &egui::Context) {
        let Some(stream) = &self.stream else { return };
        let now_at = Instant::now();
        ctx.request_repaint_after(
            stream
                .next
                .saturating_duration_since(now_at)
                .max(Duration::from_millis(250)),
        );
        if stream.next > now_at {
            return;
        }
        self.review.poll(&self.project);
        let mut scene = snapshot(&self.frame, &self.rig, &self.board, Some(self));
        if let Some(share) = &stream.share {
            scene.actor_details = Some(poses::SharedCast::from_live(self, share.id()));
            scene.shots = Some(reports::intervals(self));
            scene.cameras = Some(self.rig.cameras.clone());
            scene.resources = Some(reports::Resources::from_live(self));
        }
        if let Some(stream) = &mut self.stream {
            stream.next = now_at + Duration::from_millis(250);
            let _ = stream.tx.try_send((now(), scene, stream.share.is_some()));
        }
    }
}

fn packet(path: &Path) -> Option<Packet> {
    let f = presence::file(path, false).ok()?;
    let mut buf = vec![];
    f.take(LIMIT + 1).read_to_end(&mut buf).ok()?;
    if buf.len() > LIMIT as usize {
        return None;
    }
    serde_json::from_slice(&buf).ok()
}
fn fresh(stamp: u64, at: u64) -> bool {
    at.checked_sub(stamp).is_some_and(|age| age <= MAX_AGE)
}
fn windows(root: &Path, world: &str, id: Option<&str>) -> (String, Value) {
    let mut count = 0;
    let mut active = None;
    if canonical(root).as_deref() == Ok(root) {
        for i in 0..SLOTS {
            let Ok(lock) = presence::file(&root.join(format!("stage-{i}.lock")), false) else {
                continue;
            };
            if !matches!(
                lock.try_lock_shared(),
                Err(std::fs::TryLockError::WouldBlock)
            ) {
                continue;
            }
            count += 1;
            if let Some(p) = packet(&root.join(format!("stage-{i}.json")))
                && p.version == 1
                && p.world_id == world
                && p.project_id.as_deref() == id
                && fresh(p.stamp, now())
            {
                active = Some(p);
            }
        }
    }
    match (count, active) {
        (0, _) => ("unavailable".into(), Value::Null),
        (1, Some(p)) => (
            "live".into(),
            json!({"session":p.session,"age_ms":now().saturating_sub(p.stamp),"scene":p.scene}),
        ),
        (1, None) => ("stale_or_starting".into(), Value::Null),
        _ => ("multiple_windows".into(), Value::Null),
    }
}
pub(crate) fn inspect(p: &Project, st: &State) -> R<Value> {
    let id = identity::load(&p.root)?;
    let (status, mut live) = home::profile().map_or_else(
        || ("unavailable".into(), Value::Null),
        |profile| {
            windows(
                &presence::directory(&profile, &p.root),
                &p.binding.world_id,
                id.as_deref(),
            )
        },
    );
    if let Some(scene) = live.get_mut("scene").and_then(Value::as_object_mut) {
        scene.remove("actor_details");
    }
    let mut result = json!({"version":1,"fps":24,"units":"Java blocks XYZ, absolute frames, end exclusive; attached positions are authored roots",
        "project_id":id,"world_id":p.binding.world_id,"map_revision":st.revision,
        "live_status":status,"live":live,"saved":null,"saved_status":"no_draft"});
    if let Some(f) = &st.draft {
        let saved = Rig::open(p, f, View::default()).and_then(|rig| {
            let board = story::Board::open(p, &rig, None)?;
            Ok(snapshot(f, &rig, &board, None))
        });
        if let Ok(s) = saved {
            result["saved_status"] = json!(if s.rig_revision == 0 && s.cut_revision == 0 {
                "empty"
            } else {
                "saved"
            });
            result["saved"] = json!(s);
        } else {
            result["saved_status"] = json!("unreadable")
        }
        result["shared_set"] = match performance::sets::revision(p, f) {
            Ok(rev) => json!({"revision":rev,"scope":"map_draft"}),
            Err(_) => json!({"status":"unreadable"}),
        };
    }
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_future_and_expired_telemetry() {
        assert!(!fresh(21, 20));
        assert!(!fresh(10, 11 + MAX_AGE));
        assert!(fresh(10, 10 + MAX_AGE));
    }
    #[test]
    fn multiple_live_windows_never_choose_one_implicitly() {
        let root =
            std::env::temp_dir().join(format!("gx-windows-{}-{}", std::process::id(), now()));
        fs::create_dir(&root).unwrap();
        let root = canonical(&root).unwrap();
        let claim = |i| {
            let f = presence::file(&root.join(format!("stage-{i}.lock")), true).unwrap();
            f.try_lock().unwrap();
            f
        };
        let a = claim(0);
        let b = claim(1);
        fs::write(root.join("stage-0.json"), b"{").unwrap();
        assert_eq!(windows(&root, "x", None).0, "multiple_windows");
        drop(b);
        assert_eq!(windows(&root, "x", None).0, "stale_or_starting");
        drop(a);
        assert_eq!(windows(&root, "x", None).0, "unavailable");
        fs::remove_dir_all(root).unwrap();
    }
}
