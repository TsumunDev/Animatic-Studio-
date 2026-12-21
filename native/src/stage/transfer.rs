//! A camera export always writes to a new subdirectory and never saves over the take.
use super::*;
use crate::{
    backend::{quiet_command, run_inner},
    project::canonical,
};
use std::{
    fs,
    io::Read,
    time::{SystemTime, UNIX_EPOCH},
};

#[path = "cameras/continuity.rs"]
mod continuity;
#[path = "cameras/production.rs"]
pub(super) mod production;

const IMPORT: &str = include_str!("cameras/import_cameras.py");
const EXPORT: &str = r#"
registry, target, source, digest, base, base_digest, origin, *poses = sys.argv[sys.argv.index("--") + 1:]
if base != "-":
    resume_working_copy(registry, target, source, digest, base, base_digest, json.loads(origin))
    print("GX_PLATEAU_OK", flush=True)
    sys.exit(0)

scene = bpy.context.scene
scene[_WORK_SCOPE] = working_location(registry)
cameras = import_cameras(scene, registry)
if poses:
    import_performance(bpy.context.scene, poses[0])
    snapshot = _performance_read(bpy.context.scene, poses[0])
    import_shots(bpy.context.scene, snapshot)
    if len(poses)>1: import_retouched(scene, poses[0], poses[1])
if Path(target).exists():
    raise RuntimeError("Output occupied")
if "FINISHED" not in bpy.ops.wm.save_as_mainfile(filepath=target, copy=True):
    raise RuntimeError("Cannot save camera copy")
if "FINISHED" not in bpy.ops.wm.open_mainfile(filepath=target, load_ui=False, use_scripts=False):
    raise RuntimeError("Cannot reopen camera copy")
if digest != "-":
    link_candidate(bpy.context.scene, source, digest)
    bpy.context.preferences.filepaths.save_version = 0
    if "FINISHED" not in bpy.ops.wm.save_as_mainfile(filepath=target):
        raise RuntimeError("Cannot save linked candidate")
    if "FINISHED" not in bpy.ops.wm.open_mainfile(filepath=target, load_ui=False, use_scripts=False):
        raise RuntimeError("Cannot reopen linked candidate")
    verify_candidate(bpy.context.scene, digest)
if poses and snapshot.get("shots"):
    folder = Path(target).parent
    _prod_seal(bpy.context.scene, folder, snapshot, _prod_read(folder / "delivery.json"))
    _work_save(target)
    if "FINISHED" not in bpy.ops.wm.open_mainfile(filepath=target, load_ui=False, use_scripts=False):
        raise RuntimeError("Cannot reopen production manifest")
    if digest != "-":
        verify_candidate(bpy.context.scene, digest)
saved = [o for o in bpy.context.scene.objects if o.type == "CAMERA" and "geonexis_camera_id" in o]
if len(saved) != len(cameras) or (bpy.context.scene.camera not in saved and not (poses and snapshot["shots"])):
    raise RuntimeError("Missing selected camera")
if poses:
    verify_performance(bpy.context.scene, poses[0])
    verify_shots(bpy.context.scene, snapshot)
    if snapshot.get("shots"):
        _prod_load(bpy.context.scene, Path(target).parent)
    if len(poses)>1: verify_retouched(bpy.context.scene,poses[1])
print("GX_PLATEAU_OK",flush=True)
"#;

pub(super) fn export(
    project: Project,
    frame: Frame,
    rig: Rig,
    bake: performance::Bake,
) -> R<PathBuf> {
    let state = project.state()?;
    let take = state
        .history
        .iter()
        .rev()
        .find(|t| {
            let f = &t.plan.frame;
            rig.matches(&project, f)
                && f.bounds() == frame.bounds()
                && f.preset.block_bounds == frame.preset.block_bounds
                && f.preset.crop_y.unwrap_or(false) == frame.preset.crop_y.unwrap_or(false)
                && (f.preset.crop_y != Some(true) || f.preset.y_bounds == frame.preset.y_bounds)
                && f.preset.filters.as_ref().and_then(|f| f.origin)
                    == frame.preset.filters.as_ref().and_then(|f| f.origin)
        })
        .ok_or("Exporte d’abord une prise de ce lieu avec le même cadre et la même origine.")?;
    let id = &take.plan.id;
    if id.len() != 64
        || !id.bytes().all(|c| c.is_ascii_hexdigit())
        || project.inputs_changed(&take.plan)?
    {
        return Err("La prise appartient à une autre révision du décor.".into());
    }
    let blend = project.root.join("takes").join(id).join("scene.blend");
    let registry = rig.record_path();
    if canonical(&blend)? != blend
        || !blend.is_file()
        || (bake.resume.is_none() && (canonical(registry)? != registry || !registry.is_file()))
    {
        return Err("Chemin de prise ou registre invalide.".into());
    }
    let mut hash = Sha256::new();
    let mut file = fs::File::open(&blend)
        .map_err(|_| "Prise absente.")?
        .take((8u64 << 30) + 1);
    let n = std::io::copy(&mut file, &mut hash).map_err(|_| "Lecture de la prise impossible.")?;
    let digest = format!("{:x}", hash.finalize());
    if n > 8u64 << 30 || take.result["sha256"] != digest {
        return Err("Prise modifiée. Conserve le fichier initial.".into());
    }
    let reload = Rig::open(&project, &frame, rig.free)?;
    if rig.cameras != reload.cameras || rig.selected != reload.selected {
        return Err("Registre modifié. Recharge la scène.".into());
    }
    let blender = project
        .tools
        .blender
        .as_deref()
        .ok_or("Sélectionne Blender dans Outils.")?;
    let bytes = reload.snapshot()?;
    let resume = bake
        .resume
        .as_deref()
        .map(|path| continuity::WorkingCopy::open(&project.root, path, &bytes))
        .transpose()?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "Horloge invalide.")?
        .as_millis();
    let dir = project.root.join(format!("plateau-{stamp}"));
    fs::create_dir(&dir).map_err(|_| "Dossier de cadrage indisponible.")?;
    // Keep an immutable copy of the exact reviewed revision for the background job.
    let snapshot = dir.join("cameras.json");
    use std::io::Write;
    fs::File::create_new(&snapshot)
        .and_then(|mut f| {
            f.write_all(
                resume
                    .as_ref()
                    .map_or(bytes.as_slice(), |base| &base.cameras),
            )
        })
        .map_err(|_| "Copie du registre impossible.")?;
    let output = dir.join("Cameras.blend");
    let staged = dir.join(".Cameras.partial.blend");
    let poses = dir.join("performance.json");
    let animated = resume.is_none() && bake.write(&poses, &project)?;
    if animated {
        let context = serde_json::json!({
            "project":crate::project::identity::load(&project.root)?.unwrap_or_else(||"legacy".into()),
            "world":take.plan.world_id,"dimension":frame.dimension,"slate":frame.slate,
            "crop":{"chunks":frame.bounds(),"blocks":frame.preset.block_bounds,"y":frame.preset.y_bounds,"crop_y":frame.preset.crop_y},
            "take":id,"set_revision":take.plan.revision,"packs":take.plan.packs,
            "terrain_sha256":digest,"source":format!("takes/{id}/scene.blend"),
            "scene":"performance.json","registry":"cameras.json",
        });
        fs::File::create_new(dir.join("delivery.json"))
            .and_then(|mut file| file.write_all(context.to_string().as_bytes()))
            .map_err(|_| "Manifeste de livraison inaccessible.")?;
    }
    let animation = if animated {
        concat!(
            include_str!("cameras/import_performance.py"),
            "\n",
            include_str!("cameras/retouched.py")
        )
    } else {
        ""
    };
    // Keep the command line short. Only the embedded bridge is executable.
    let script = std::env::temp_dir().join(format!("gx-stage-{}-{stamp}.py", std::process::id()));
    let mut opts = fs::OpenOptions::new();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.share_mode(1);
    }
    let mut file = opts
        .create_new(true)
        .write(true)
        .open(&script)
        .map_err(|_| "Script de transfert indisponible.")?;
    writeln!(
        file,
        "{}\n{}\n{}\n{}\n{}\n{}\n{}",
        IMPORT.split_once("if __name__").unwrap().0,
        animation,
        include_str!("cameras/import_shots.py"),
        include_str!("cameras/link_candidate.py"),
        include_str!("cameras/continuity.py"),
        include_str!("cameras/production.py"),
        EXPORT
    )
    .and_then(|_| file.flush())
    .map_err(|_| "Script de transfert inaccessible.")?;
    let mut cmd = quiet_command(blender);
    cmd.args([
        "-b",
        "--factory-startup",
        "--disable-autoexec",
        "--offline-mode",
        "--python-exit-code",
        "1",
    ]);
    if resume.is_none() {
        cmd.arg(&blend);
    }
    cmd.arg("--python")
        .arg(&script)
        .arg("--")
        .arg(&snapshot)
        .arg(&staged)
        .arg(&blend)
        .arg(if bake.link_terrain || resume.is_some() {
            &digest
        } else {
            "-"
        })
        .arg(resume.as_ref().map_or(Path::new("-"), |base| &base.path))
        .arg(resume.as_ref().map_or("-", |base| &base.sha256))
        .arg(take.result["origin"].to_string());
    if animated {
        cmd.arg(&poses);
        if let Some(hash) = bake.write_ground(&dir)? {
            cmd.arg(hash);
        }
    }
    let report = run_inner(cmd, "Import de la scène", 512 * 1024, None);
    drop(file);
    let _ = fs::remove_file(script);
    let valid = staged.is_file()
        && report.as_ref().is_ok_and(|report| {
            report
                .split(|b| *b == b'\n')
                .any(|line| line.strip_suffix(b"\r").unwrap_or(line) == b"GX_PLATEAU_OK")
        });
    if !valid {
        let _ = fs::remove_file(&staged);
        report?;
        return Err("Copie Blender non vérifiée.".into());
    }
    let publish = fs::hard_link(&staged, &output);
    let _ = fs::remove_file(&staged);
    publish.map_err(|_| "Impossible de publier la nouvelle copie Blender.")?;
    Ok(output)
}

#[test]
#[ignore = "GX_STAGE_DEMO must be a fresh, disposable copy of the Vallée project with a verified take"]
fn copy_valley_with_two_cameras() {
    let dir = PathBuf::from(std::env::var_os("GX_STAGE_DEMO").unwrap());
    let tools = crate::Tools::discover(
        None,
        None,
        None,
        std::env::var_os("GX_PIPELINE").map(PathBuf::from),
    )
    .unwrap();
    let p = Project::open(&dir, tools).unwrap();
    let frame = p.state().unwrap().draft.unwrap();
    assert_eq!(frame.bounds(), [175, -64, 187, -54]);
    let initial = View {
        eye: [3000., 151., -1006.],
        yaw: 27.,
        pitch: 17.,
        fov: 59.,
        ..Default::default()
    };
    let mut rig = Rig::open(&p, &frame, initial).unwrap();
    assert!(
        !rig.record_path().exists(),
        "Refusing to edit an existing camera registry"
    );
    let valley = View {
        eye: [2952., 145., -1003.],
        yaw: -34.,
        pitch: 23.,
        fov: 48.,
        ..initial
    };
    let portrait = View {
        eye: [2893., 204., -980.],
        yaw: -20.,
        pitch: 31.,
        ortho: true,
        scale: 104.,
        aspect: 9. / 16.,
        ..initial
    };
    let a = rig.add(valley).unwrap();
    rig.edit(a, "Le village".into(), valley).unwrap();
    rig.lock(a, true).unwrap();
    let b = rig.add(portrait).unwrap();
    rig.edit(b, "La crête".into(), portrait).unwrap();
    rig.selected = Some(a);
    rig.save().unwrap();
    let reopened = Rig::open(&p, &frame, View::default()).unwrap();
    assert_eq!(rig.cameras, reopened.cameras);
    assert_eq!(reopened.selected, Some(a));
    assert_eq!(reopened.free, initial);
    let path = export(p, frame, reopened, Default::default()).unwrap();
    assert!(path.is_file());
    println!("Verified {}", path.display());
}
