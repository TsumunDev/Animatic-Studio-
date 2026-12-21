//! Bounded shared-stage reports. Only the desktop worker checks registered sources.
use super::*;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Interval {
    #[serde(default)]
    pub(super) linked: bool,
    #[serde(default)]
    pub(super) locked: bool,
    #[serde(default)]
    pub(super) second_actor: Option<u64>,
    pub(super) id: u64,
    pub(super) start: u32,
    pub(super) end_exclusive: u32,
    pub(super) camera_id: u64,
    pub(super) camera_revision: u64,
    pub(super) end_camera_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) tracking: Option<story::Tracking>,
    pub(super) cue_count: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) path: Vec<(u32, u64, u64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) interpolation: Option<String>,
}
pub(super) fn intervals(l: &Live) -> Vec<Interval> {
    let mut at = 0;
    l.board
        .doc
        .cut
        .shots
        .iter()
        .map(|s| {
            let start = at;
            at += s.frames;
            Interval {
                linked: s.has_source(),
                locked: s.card.protects_performance() || s.cameras().any(|c| c.locked),
                second_actor: s.composition.and_then(|c| c.second),
                id: s.id,
                start,
                end_exclusive: at,
                camera_id: s.camera.id,
                camera_revision: s.camera.revision,
                end_camera_id: s.end.as_ref().map(|c| c.id),
                tracking: s.tracking,
                cue_count: s.cues.len(),
                path: s
                    .path
                    .iter()
                    .map(|k| (k.at, k.camera.id, k.camera.revision))
                    .collect(),
                interpolation: s.end.as_ref().map(|_| s.interpolation.label().to_owned()),
            }
        })
        .collect()
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Resources {
    #[serde(skip)]
    frame: Option<Frame>,
    #[serde(default)]
    location_state: Option<LocationState>,
    #[serde(default)]
    inspected_block: Option<([i32; 3], String)>,
    checked_ms: u64,
    world_present: bool,
    client_present: Option<bool>,
    pack_presence_by_priority: Vec<bool>,
    blender_present: bool,
    pipeline_present: bool,
    python_present: bool,
    loaded_png_by_rank: Vec<usize>,
    texture_fallbacks: usize,
    slab_variants: usize,
    #[serde(default)]
    stair_variants: usize,
    #[serde(default)]
    panel_variants: usize,
    missing_chunks: usize,
    terrain_faces: usize,
    transfer_pending: bool,
}
impl Resources {
    pub(super) fn from_live(l: &Live) -> Self {
        let atlas = &l.brush.source.atlas;
        let mut counts = vec![0; l.project.binding.packs.len() + 1];
        for image in atlas.images.values() {
            if let Some(n) = counts.get_mut(usize::from(image.rank)) {
                *n += 1;
            }
        }
        Self {
            frame: Some(l.frame.clone()),
            location_state: None,
            inspected_block: l.brush.inspected(),
            checked_ms: 0,
            world_present: false,
            client_present: None,
            pack_presence_by_priority: vec![],
            blender_present: false,
            pipeline_present: false,
            python_present: false,
            loaded_png_by_rank: counts,
            texture_fallbacks: atlas.fallback,
            slab_variants: atlas
                .models
                .values()
                .filter(|m| !m.panel && m.mask == 0)
                .count(),
            stair_variants: atlas.models.values().filter(|m| m.mask != 0).count(),
            panel_variants: atlas
                .models
                .iter()
                .filter(|(key, m)| m.panel && !key.contains("_fence/"))
                .count(),
            missing_chunks: l.missing,
            terrain_faces: l.quads,
            transfer_pending: l.transfer.is_some(),
        }
    }
    pub(super) fn check(&mut self, project: &Project, cache: &mut LocationCache) {
        if let Some(frame) = self.frame.take() {
            self.location_state = cache.get(project, frame);
        }
        let binding = &project.binding;
        let valid = |p: &PathBuf| canonical(p).as_ref() == Ok(p) && (p.is_file() || p.is_dir());
        self.world_present = binding.world.is_dir();
        self.client_present = binding.assets.as_ref().map(valid);
        self.pack_presence_by_priority = binding.packs.iter().map(valid).collect();
        self.blender_present = project.tools.blender.as_ref().is_some_and(|p| p.is_file());
        self.pipeline_present = project.tools.pipeline.is_file();
        self.python_present = project.tools.python.as_ref().is_some_and(|p| p.is_file());
        self.checked_ms = now();
    }
}
// Re-read at most every two seconds on the telemetry worker. No file paths leave the desktop.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LocationState {
    checked_ms: u64,
    map_revision: u64,
    draft_matches: bool,
    saved_matches: usize,
    location_id: Option<String>,
}
#[derive(Default)]
pub(super) struct LocationCache {
    latest: Option<(Instant, Frame, Option<LocationState>)>,
}
impl LocationCache {
    fn get(&mut self, p: &Project, frame: Frame) -> Option<LocationState> {
        if let Some((at, old, info)) = &self.latest
            && old == &frame
            && at.elapsed() < Duration::from_secs(2)
        {
            return info.clone();
        }
        let info = p.state().ok().map(|state| {
            let matches = state
                .locations
                .iter()
                .filter(|l| l.frame == frame && l.world_id == p.binding.world_id)
                .collect::<Vec<_>>();
            let location_id = match matches.as_slice() {
                [one] if one.id.len() == 64 && one.id.bytes().all(|c| c.is_ascii_hexdigit()) => {
                    Some(one.id.clone())
                }
                _ => None,
            };
            LocationState {
                checked_ms: now(),
                map_revision: state.revision,
                draft_matches: state.draft.as_ref() == Some(&frame),
                saved_matches: matches.len(),
                location_id,
            }
        });
        self.latest = Some((Instant::now(), frame, info.clone()));
        info
    }
}
pub(super) fn here(scene: &serde_json::Map<String, Value>) -> Value {
    let get = |name: &str| scene.get(name).unwrap_or(&Value::Null);
    let r = get("resources");
    let cast = get("actor_details");
    let mut warnings = Vec::new();
    if r["checked_ms"].as_u64().unwrap_or_default() == 0 {
        warnings.push("dependencies_unavailable");
    } else {
        if r["world_present"] != true {
            warnings.push("world_missing");
        }
        if r["client_present"] == false {
            warnings.push("client_missing");
        }
        if r["pack_presence_by_priority"]
            .as_array()
            .is_some_and(|items| items.iter().any(|v| v == false))
        {
            warnings.push("pack_missing");
        }
        if r["texture_fallbacks"].as_u64().unwrap_or_default() > 0 {
            warnings.push("texture_fallbacks");
        }
        if r["missing_chunks"].as_u64().unwrap_or_default() > 0 {
            warnings.push("missing_chunks");
        }
        if r["location_state"].is_null() {
            warnings.push("location_unavailable");
        }
        if r["location_state"]["saved_matches"]
            .as_u64()
            .unwrap_or_default()
            > 1
        {
            warnings.push("ambiguous_saved_location");
        }
    }
    let status = |key: &str| match r[key].as_bool() {
        Some(true) => "installed",
        Some(false) => "absent",
        None => "unavailable",
    };
    let origin = |rev: &str, dirty: &str| {
        if get(dirty) == true {
            "live_unsaved"
        } else if get(rev).as_u64().is_some_and(|v| v > 0) {
            "saved_revision"
        } else {
            "unsaved"
        }
    };
    json!({"source":"live","location":r["location_state"],"cut":origin("cut_revision","cut_pending"),"registry":origin("rig_revision","camera_pending"),
    "selected_actor":cast["selected"],"selected_rig":cast["selected_rig"]["id"],"shot_id":get("shot")["id"],"camera_id":get("monitor")["id"],
    "warnings":warnings,"tools":{"blender":status("blender_present"),"pipeline":status("pipeline_present"),"python":status("python_present"),
    "artcraft":"unverified","mcp":"reachable"},"groups":{"max_alternatives":3,"max_shots":4,"max_scene_shots":16,"max_pending":4,"max_requests_per_share":16,"changes":"saved_camera_snapshots_only"}})
}
pub(super) fn report(name: &str, live: &Value) -> R<Value> {
    let s = &live["scene"];
    let mut result = json!({"version":1,"session":live["session"],"age_ms":live["age_ms"],"scope":s["scope"],"head":s["head"],"rig_revision":s["rig_revision"],"cut_revision":s["cut_revision"]});
    result["share_id"] = s["actor_details"]["share_id"].clone();
    match name {
        "list_shots" if s["shots"].is_array() => {
            result["share_id"] = s["actor_details"]["share_id"].clone();
            result["playing"] = s["playing"].clone();
            result["camera_pending"] = s["camera_pending"].clone();
            result["shots"] = framing::compare(&s["shots"], &s["cameras"])?;
            result["duration"] = s["duration"].clone();
            result["fps"] = json!(24);
            result["current"] = s["shot"]["id"].clone();
            result["cut_pending"] = s["cut_pending"].clone();
        }
        "list_cameras" if s["cameras"].is_array() => {
            result["cameras"] = s["cameras"].clone();
            result["selected"] = s["selected_camera"]["id"].clone();
            result["monitored"] = s["monitor"]["id"].clone();
            for key in ["follows_cut", "monitor_visible", "monitor_solo"] {
                result[key] = s[key].clone();
            }
            result["shot"] = s["shot"].clone();
            result["camera_pending"] = s["camera_pending"].clone();
            result["proposal_preview"] = s["proposal_preview"].clone();
        }
        "scene_dependencies" if s["resources"]["checked_ms"].as_u64().is_some_and(|v| v > 0) => {
            result["here"] = here(s.as_object().ok_or("Contexte absent.")?);
            result["resources"] = s["resources"].clone();
            result["actors_and_props"]=Value::Array(s["items"].as_array().ok_or("Distribution absente.")?.iter()
                .map(|v|json!({"id":v["id"],"model":v["model"],"asset":v["asset"],"parent":v["parent"]})).collect());
        }
        _ => return Err("Rapport indisponible sur ce plateau.".into()),
    }
    Ok(result)
}
