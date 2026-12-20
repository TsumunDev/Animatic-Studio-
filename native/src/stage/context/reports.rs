//! Bounded shared-stage reports. Only the desktop worker checks registered sources.
use super::*;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Interval {
    id: u64,
    start: u32,
    end_exclusive: u32,
    camera_id: u64,
    camera_revision: u64,
    end_camera_id: Option<u64>,
    cue_count: usize,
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
                id: s.id,
                start,
                end_exclusive: at,
                camera_id: s.camera.id,
                camera_revision: s.camera.revision,
                end_camera_id: s.end.as_ref().map(|c| c.id),
                cue_count: s.cues.len(),
            }
        })
        .collect()
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Resources {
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
            panel_variants: atlas.models.values().filter(|m| m.panel).count(),
            missing_chunks: l.missing,
            terrain_faces: l.quads,
            transfer_pending: l.transfer.is_some(),
        }
    }
    pub(super) fn check(&mut self, project: &Project) {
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
pub(super) fn report(name: &str, live: &Value) -> R<Value> {
    let s = &live["scene"];
    let mut result = json!({"version":1,"session":live["session"],"age_ms":live["age_ms"],"scope":s["scope"],"head":s["head"],"rig_revision":s["rig_revision"],"cut_revision":s["cut_revision"]});
    match name {
        "list_shots" if s["shots"].is_array() => {
            result["shots"] = s["shots"].clone();
            result["duration"] = s["duration"].clone();
            result["fps"] = json!(24);
            result["current"] = s["shot"]["id"].clone();
            result["cut_pending"] = s["cut_pending"].clone();
        }
        "list_cameras" if s["cameras"].is_array() => {
            result["cameras"] = s["cameras"].clone();
            result["selected"] = s["selected_camera"]["id"].clone();
            result["monitored"] = s["monitor"]["id"].clone();
            result["shot"] = s["shot"].clone();
            result["camera_pending"] = s["camera_pending"].clone();
            result["proposal_preview"] = s["proposal_preview"].clone();
        }
        "scene_dependencies" if s["resources"]["checked_ms"].as_u64().is_some_and(|v| v > 0) => {
            result["resources"] = s["resources"].clone();
            result["actors_and_props"]=Value::Array(s["items"].as_array().ok_or("Distribution absente.")?.iter()
                .map(|v|json!({"id":v["id"],"model":v["model"],"asset":v["asset"],"parent":v["parent"]})).collect());
        }
        _ => return Err("Rapport indisponible sur ce plateau.".into()),
    }
    Ok(result)
}
