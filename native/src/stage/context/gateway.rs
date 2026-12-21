//! Explicit live sharing. The host can only address the stage currently shared in this profile.
use super::*;
mod frame;
const TARGET_LIMIT: u64 = 4096;
pub(crate) const NAMES: [&str; 10] = [
    "preview_frame",
    "list_shots",
    "scene_context",
    "propose_camera",
    "scene_dependencies",
    "list_cameras",
    "list_actors",
    "propose_pose",
    "propose_shot",
    "propose_shot_group",
];
use std::fs::File;
const TARGET: &str = "shared-stage-v1.json";
const LOCK: &str = "shared-stage-v1.lock";
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    frame: Option<frame::Still>,
    #[serde(default)]
    share_id: u64,
    directory: String,
    session: String,
    world: String,
    project: Option<String>,
}
pub(super) struct Share {
    profile: PathBuf,
    target: Target,
    pending: Option<frame::Pending>,
    _lease: File,
}
impl Drop for Share {
    fn drop(&mut self) {
        if canonical(&self.profile).as_deref() == Ok(self.profile.as_path()) {
            let _ = fs::remove_file(self.profile.join(TARGET));
            let _ = fs::remove_file(self.profile.join(frame::FILE));
        }
    }
}
fn profile_root() -> R<PathBuf> {
    let path = home::profile().ok_or("Profil absent.")?;
    if canonical(&path)? != path {
        return Err("Profil inaccessible.".into());
    }
    Ok(path)
}
impl Share {
    pub(super) fn id(&self) -> u64 {
        self.target.share_id
    }

    fn start(p: &Project, session: &str, share_id: u64) -> R<Self> {
        let profile = profile_root()?;
        let lease =
            presence::file(&profile.join(LOCK), true).map_err(|_| "Verrou indisponible.")?;
        lease
            .try_lock()
            .map_err(|_| "Un autre plateau est partagé. Arrête son partage.")?;
        let _ = fs::remove_file(profile.join(frame::FILE));
        let dir = presence::directory(&profile, &p.root);
        let target = Target {
            frame: None,
            share_id,
            directory: dir
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or("Profil absent.")?
                .into(),
            session: session.to_owned(),
            world: p.binding.world_id.clone(),
            project: identity::load(&p.root)?,
        };
        atomic(
            &profile,
            TARGET,
            &serde_json::to_vec(&target).map_err(|_| "Partage impossible.")?,
        )?;
        Ok(Self {
            profile,
            target,
            pending: None,
            _lease: lease,
        })
    }
}
impl Live {
    pub(in crate::stage) fn sharing_key(&self) -> Option<PathBuf> {
        self.stream.as_ref()?.share.as_ref()?;
        presence::studio_key()
    }
    pub(in crate::stage) fn share_button(&mut self, ui: &mut egui::Ui) {
        let Some(stream) = &mut self.stream else {
            return;
        };
        let on = stream.share.is_some();
        let label = if on {
            "Arrêter le partage"
        } else {
            "Partager avec Codex"
        };
        if ui.selectable_label(on,label)
            .on_hover_text("Ce plateau uniquement · scène, plans, caméras, acteurs et ressources sans chemins. Les propositions attendent ta validation. Image sur demande manuelle. Le partage cesse à la fermeture du plateau.")
            .clicked() {
            self.toggle_share();
        }
    }

    pub(in crate::stage) fn toggle_share(&mut self) {
        if let Some(stream) = &mut self.stream {
            if stream.share.is_some() {
                stream.share = None;
                self.review.preview = None;
            } else {
                stream.share_generation += 1;
                match Share::start(&self.project, &stream.session, stream.share_generation) {
                    Ok(share) => stream.share = Some(share),
                    Err(message) => self.board.error(message),
                }
            }
        }
    }
}

fn target(profile: &Path) -> Option<(Target, PathBuf)> {
    let guard = presence::file(&profile.join(LOCK), false).ok()?;
    if !matches!(
        guard.try_lock_shared(),
        Err(std::fs::TryLockError::WouldBlock)
    ) {
        return None;
    }
    let mut bytes = Vec::new();
    presence::file(&profile.join(TARGET), false)
        .ok()?
        .take(TARGET_LIMIT + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > TARGET_LIMIT as usize {
        return None;
    }
    let t: Target = serde_json::from_slice(&bytes).ok()?;
    if t.directory.len() != 64 || !t.directory.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let root = profile.join("mcp-v1").join(&t.directory);
    if canonical(&root).ok()? != root {
        return None;
    }
    Some((t, root))
}
pub(super) fn owns_share(root: &Path, session: &str, share_id: u64, project: Option<&str>) -> bool {
    profile_root()
        .ok()
        .and_then(|p| target(&p))
        .is_some_and(|(t, path)| {
            root == path
                && t.session == session
                && t.share_id == share_id
                && t.project.as_deref() == project
        })
}

pub(crate) fn call(name: &str, args: Value, png: &mut Option<Vec<u8>>) -> R<Value> {
    let Some((t, root)) = profile_root().ok().and_then(|p| target(&p)) else {
        return if name == "scene_context" {
            Ok(
                json!({"version":1,"live_status":"not_shared","live":null,"hint":"Open Plateau 3D and choose Partager avec Codex."}),
            )
        } else {
            Err("Partage absent.".into())
        };
    };
    let (mut status, mut live) = windows(&root, &t.world, t.project.as_deref());
    if status == "live"
        && (live["session"] != t.session
            || live["scene"]["actor_details"]["share_id"].as_u64() != Some(t.share_id))
    {
        status = "stale_or_starting".into();
        live = Value::Null;
    }
    if name == "scene_context" {
        if let Some(scene) = live.get_mut("scene").and_then(Value::as_object_mut) {
            scene.insert("share_id".into(), json!(t.share_id));
            let here = reports::here(scene);
            scene.insert("here".into(), here);
            scene.remove("actor_details");
            scene.remove("resources");
            scene.remove("shots");
            scene.insert("shared_frame".into(), json!(t.frame));
            scene.remove("cameras");
        }
        return Ok(
            json!({"version":1,"live_status":status,"live":live,"project_id":t.project,"world_id":t.world,
            "fps":24,"units":"Java XYZ, absolute frames, end exclusive. Attached positions are authored roots."}),
        );
    }
    if status != "live" {
        return Err("Partage indisponible.".into());
    }
    match name {
        "preview_frame" => {
            let (meta, image) = frame::read(&t, &live)?;
            *png = Some(image);
            Ok(meta)
        }
        "scene_dependencies" | "list_cameras" | "list_shots" => reports::report(name, &live),
        "list_actors" => poses::report(&live, t.share_id),
        "propose_shot_group" => shots::queue_group(&root, t.project, &live, t.share_id, args),
        "propose_shot" => shots::queue(&root, t.project, &live, t.share_id, args),
        "propose_pose" => poses::queue(&root, t.project, &live, t.share_id, args),
        "propose_camera" => proposals::queue(&root, t.project, live, args, Some(t.share_id)),
        _ => Err("Outil indisponible.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn abandoned_or_redirected_share_is_not_readable() {
        let path = std::env::temp_dir().join(format!("gx-share-{}-{}", std::process::id(), now()));
        fs::create_dir(&path).unwrap();
        let profile = canonical(&path).unwrap();
        let d = "a".repeat(64);
        fs::create_dir_all(profile.join("mcp-v1").join(&d)).unwrap();
        let lock = presence::file(&profile.join(LOCK), true).unwrap();
        let save = |dir: &str| {
            fs::write(
                profile.join(TARGET),
                json!({"directory":dir,"session":"1","world":"w","project":null}).to_string(),
            )
            .unwrap()
        };
        save(&d);
        assert!(target(&profile).is_none());
        lock.try_lock().unwrap();
        assert!(target(&profile).is_some());
        save(&format!("../{}", "x".repeat(61)));
        assert!(target(&profile).is_none());
        save(&d);
        drop(lock);
        assert!(target(&profile).is_none());
        fs::remove_dir_all(path).unwrap();
    }
}
