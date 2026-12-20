use super::{active, files};
use crate::{
    Tools,
    backend::{quiet_command, run_inner},
    compact::Progress,
    studio::regions::Job,
};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

const REOPEN: &str = include_str!("validate_blend.py");
const MAX_BLEND: u64 = 8 * 1024 * 1024 * 1024;
const MAX_REPORT: u64 = 32 * 1024;

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct Scene {
    pub quads: u64,
    meshes: u64,
    stored: u64,
    instances: u64,
    prototypes: u64,
    tiles: u64,
    bytes: u64,
    sha256: String,
    bounds: [i32; 4],
    block_bounds: Option<[i32; 4]>,
    y_bounds: Option<[i32; 2]>,
    origin: [i32; 3],
    side: u8,
    focus: bool,
    dense: bool,
    ray_partition: bool,
    scene_preset: String,
}

#[derive(Deserialize)]
struct Opened {
    scene: Scene,
    rules: Option<String>,
}

pub(super) fn scene(
    tools: &Tools,
    path: &Path,
    job: &Job,
    progress: &Progress,
) -> Result<Scene, String> {
    active(progress)?;
    if !files::regular_file(path)? {
        return Err("Le .blend de prise est introuvable.".into());
    }
    let len = fs::metadata(path).map_err(|e| e.to_string())?.len();
    if !(16..=MAX_BLEND).contains(&len) {
        return Err("Le .blend de prise est vide ou dépasse 8 Gio.".into());
    }
    progress.begin_validation();
    let blender = tools
        .blender
        .as_deref()
        .ok_or("Choisis Blender dans Outils.")?;
    let mut command = quiet_command(blender);
    command
        .args([
            "-b",
            "--factory-startup",
            "--disable-autoexec",
            "--offline-mode",
            "--python-exit-code",
            "1",
            "--python-expr",
            REOPEN,
            "--",
        ])
        .arg(path)
        .arg(progress.path());
    let report = run_inner(
        command,
        "Réouverture de la prise dans Blender",
        MAX_REPORT,
        Some(progress),
    );
    active(progress)?;
    let report = report?;
    let line = report
        .split(|&v| v == b'\n')
        .find_map(|line| line.strip_prefix(b"GX_TAKE_VALIDATED "))
        .ok_or("Rapport de réouverture Blender absent.")?;
    let opened: Opened = serde_json::from_slice(line).map_err(|e| e.to_string())?;
    let scene = opened.scene;
    let [x, z, ..] = job.request.bounds;
    let origin = job.request.origin.unwrap_or([x * 16, 0, z * 16]);
    if scene.bytes != len
        || !files::hex_id(&scene.sha256)
        || scene.quads == 0
        || scene.meshes == 0
        || scene.tiles == 0
        || scene.tiles > crate::count_chunks(job.request.bounds)
        || scene.bounds != job.request.bounds
        || scene.block_bounds != job.options.block_bounds
        || scene.y_bounds != job.request.y_bounds
        || scene.origin != origin
        || scene.side != job.side
        || scene.focus != job.options.focus
        || scene.dense != job.options.dense
        || scene.ray_partition != job.options.ray_partition
        || scene.scene_preset != job.request.scene_preset.cli()
        || opened.rules != job.request.rules
    {
        return Err("La scène rouverte ne correspond pas au plan de prise.".into());
    }
    Ok(scene)
}
