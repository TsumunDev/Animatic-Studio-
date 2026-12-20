use super::*;
use crate::{Format, Visual};
use serde_json::json;
use std::time::{SystemTime, UNIX_EPOCH};

const ID: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn preset() -> Preset {
    Preset {
        bounds: Some([-1, -1, 0, 0]),
        block_bounds: Some([-3, -3, 5, 5]),
        crop_y: Some(true),
        y_bounds: Some([0, 7]),
        format: Some(Format::Blend),
        visual: Some(Visual::Textured),
        compact: Some(true),
        tile_side: Some(1),
        ..Preset::default()
    }
}

fn temp() -> PathBuf {
    let tick = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("gx-take-{}-{tick}", std::process::id()));
    fs::create_dir(&path).unwrap();
    path.canonicalize().unwrap()
}

#[test]
fn estimate_uses_compact_planner_rules() {
    let mut p = preset();
    p.focus = Some(true);
    assert!(estimate(&p).is_err());
    p.foreground = Some(vec![(0, 0)]);
    let result = estimate(&p).unwrap();
    assert_eq!(result["chunks"], 4);
    assert_eq!(result["visible_chunks"], 1);
    p.y_bounds = None;
    assert!(estimate(&p).is_err());
}

#[test]
fn plan_lock_releases_and_manifest_is_never_replaced() {
    let output = temp();
    let root = files::root(&output, ID).unwrap();
    assert!(files::root(&output, "../scene").is_err());
    assert!(files::root(&output, &ID.to_uppercase()).is_err());
    let lock = files::lock(&root).unwrap();
    assert!(files::lock(&root).is_err());
    drop(lock);
    let lock = files::lock(&root).unwrap();
    let target = root.join("manifest.json");
    let first = files::stage_manifest(&target, &json!({"revision": 1})).unwrap();
    assert!(!target.exists());
    first.publish(&target).unwrap();
    let second = files::stage_manifest(&target, &json!({"revision": 2})).unwrap();
    assert!(second.publish(&target).is_err());
    assert_eq!(
        files::read_manifest::<Value>(&target).unwrap(),
        Some(json!({"revision": 1}))
    );
    drop(lock);
    fs::remove_file(target).unwrap();
    fs::remove_file(root.join(".lock")).unwrap();
    fs::remove_dir(root).unwrap();
    fs::remove_dir(output.join("takes")).unwrap();
    fs::remove_dir(output).unwrap();
}

#[test]
fn cancellation_has_precedence_until_manifest_commit() {
    let cancelled = Progress::new().unwrap();
    cancelled.cancel().unwrap();
    assert!(cancelled.publish_take(|| Ok(())).is_err());
    let committed = Progress::new().unwrap();
    committed.publish_take(|| Ok(())).unwrap();
    committed.cancel().unwrap();
    assert!(!committed.cancelled());
}

#[test]
#[ignore = "requires a synthetic gallery, matching local assets, Blender and an existing empty GX_TAKE_DIR"]
fn real_take_reopens_retries_and_recovers_before_manifest() {
    let path = |name| PathBuf::from(std::env::var_os(name).unwrap());
    let tools = Tools::discover(
        Some(path("GEONEXIS_BIN")),
        Some(path("BLENDER_BIN")),
        None,
        Some(path("GX_PIPELINE")),
    )
    .unwrap();
    let output = path("GX_TAKE_DIR");
    assert!(fs::read_dir(&output).unwrap().next().is_none());
    let root = files::root(&output, ID).unwrap();
    drop(files::lock(&root).unwrap());
    files::directory(&root.join("work")).unwrap();
    let staging = root.join("work/export.blend");
    fs::write(&staging, b"unchecked output from an interrupted exporter").unwrap();
    let try_take = || {
        run(
            Input {
                tools: tools.clone(),
                world: path("GX_WORLD"),
                assets: path("GX_ASSETS"),
                packs: Vec::new(),
                preset: preset(),
                output: output.clone(),
                plan_id: ID.into(),
            },
            progress(&output, ID).unwrap(),
        )
    };
    let first = try_take().unwrap();
    assert!(first["quads"].as_u64().unwrap() > 0);
    assert_eq!(first["bounds"], json!([-1, -1, 0, 0]));
    assert!(!staging.exists());
    let blend = root.join("scene.blend");
    let manifest = root.join("manifest.json");
    assert!(output.join(first["blend"].as_str().unwrap()).is_file());
    assert_eq!(try_take().unwrap(), first);
    // Simulate exit after the final blend link but before the manifest link.
    fs::hard_link(&blend, root.join("candidate.blend")).unwrap();
    fs::remove_file(&manifest).unwrap();
    let recovered = try_take().unwrap();
    assert_eq!(recovered["sha256"], first["sha256"]);
    assert!(manifest.is_file());
    assert!(!root.join("candidate.blend").exists());
    let bytes = fs::read(&manifest).unwrap();
    fs::write(&blend, b"corrupted process output").unwrap();
    assert!(try_take().is_err());
    assert_eq!(fs::read(&manifest).unwrap(), bytes);
}
