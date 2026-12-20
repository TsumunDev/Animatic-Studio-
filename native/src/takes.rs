//! Controlled compact exports. The caller owns approval, the input revision and promotion.
mod files;
mod validate;

use crate::{
    Preset, Tools,
    compact::Progress,
    studio::regions::{compact_settings, plan_one},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

const SCHEMA: &str = "geonexis-take-v1";

pub(crate) struct Input {
    pub tools: Tools,
    pub world: PathBuf,
    pub assets: PathBuf,
    pub packs: Vec<PathBuf>,
    pub preset: Preset,
    pub output: PathBuf,
    pub plan_id: String,
}

#[derive(Deserialize, Serialize)]
struct Manifest {
    schema: String,
    plan_id: String,
    blend: String,
    manifest: String,
    resumed: Option<u64>,
    #[serde(flatten)]
    scene: validate::Scene,
}

pub(crate) fn estimate(preset: &Preset) -> Result<Value, String> {
    let (bounds, side) = compact_settings(preset)?;
    Ok(crate::estimate::for_preset(preset, bounds, side).data())
}

pub(crate) fn progress(output: &Path, plan_id: &str) -> Result<Arc<Progress>, String> {
    let root = files::root(output, plan_id)?;
    Progress::in_folder(Some(root.join("work")), false)
}

fn active(progress: &Progress) -> Result<(), String> {
    if progress.cancelled() || !progress.path().is_dir() {
        return Err(progress.cancellation_notice());
    }
    Ok(())
}

pub(crate) fn run(input: Input, progress: Arc<Progress>) -> Result<Value, String> {
    let root = files::root(&input.output, &input.plan_id)?;
    let work = root.join("work");
    if progress.work.as_ref() != Some(&work) || progress.progressive {
        return Err("Suivi d’export étranger au plan de prise.".into());
    }
    active(&progress)?;
    if input.packs.len() > crate::MAX_PACKS {
        return Err("Trop de packs de ressources.".into());
    }
    files::check_sources(&root, &input)?;
    let candidate = root.join("candidate.blend");
    let blend = root.join("scene.blend");
    let manifest = root.join("manifest.json");
    let staging = work.join("export.blend");
    let job = plan_one(
        &input.preset,
        &input.world,
        &input.assets,
        &input.packs,
        staging.clone(),
        None,
    )?;
    let relative = format!("takes/{}", input.plan_id);
    let relative_blend = format!("{relative}/scene.blend");
    let relative_manifest = format!("{relative}/manifest.json");
    let _lock = files::lock(&root)?;
    active(&progress)?;

    if let Some(record) = files::read_manifest::<Manifest>(&manifest)? {
        if record.schema != SCHEMA
            || record.plan_id != input.plan_id
            || record.blend != relative_blend
            || record.manifest != relative_manifest
        {
            return Err("Manifeste étranger au plan de prise.".into());
        }
        let current = validate::scene(&input.tools, &blend, &job, &progress)?;
        if current != record.scene {
            return Err("Le .blend publié a changé depuis sa validation.".into());
        }
        return progress.publish_take(|| serde_json::to_value(record).map_err(|e| e.to_string()));
    }

    let have_blend = files::regular_file(&blend)?;
    let have_candidate = files::regular_file(&candidate)?;
    if have_blend && !have_candidate {
        return Err(
            "La destination contient un .blend sans manifeste ni candidat de reprise.".into(),
        );
    }
    let export = if have_candidate {
        None
    } else {
        files::directory(&work)?;
        // A crash can leave a blend before the bridge has checked its report.
        // The journal belongs to this plan, while that unchecked output is disposable.
        if files::regular_file(&staging)? {
            fs::remove_file(&staging).map_err(|e| e.to_string())?;
        }
        progress.begin_region();
        let result = input.tools.export_compact(
            &job.request,
            job.side,
            &job.foreground,
            job.options.clone(),
            &progress,
        );
        if result.is_ok() {
            files::link(&staging, &candidate)?;
        }
        let _ = fs::remove_file(&staging);
        active(&progress)?;
        Some(result?)
    };
    let scene = validate::scene(&input.tools, &candidate, &job, &progress)?;
    if export
        .as_ref()
        .is_some_and(|result| scene.quads != result.quads)
    {
        return Err("Le nombre de faces rouvert diffère du rapport d’export.".into());
    }
    // A previous process may have stopped between linking the blend and its manifest.
    if have_blend && validate::scene(&input.tools, &blend, &job, &progress)? != scene {
        return Err("Le .blend de destination ne correspond pas au candidat de reprise.".into());
    }
    fs::File::options()
        .write(true)
        .open(&candidate)
        .and_then(|file| file.sync_all())
        .map_err(|e| format!("Synchronisation du .blend de prise impossible : {e}"))?;
    let record = Manifest {
        schema: SCHEMA.into(),
        plan_id: input.plan_id,
        blend: relative_blend,
        manifest: relative_manifest,
        resumed: export.and_then(|result| result.resumed),
        scene,
    };
    let json = serde_json::to_value(record).map_err(|e| e.to_string())?;
    let staged = files::stage_manifest(&manifest, &json)?;
    progress.publish_take(|| {
        if !have_blend {
            files::link(&candidate, &blend)?;
        }
        staged.publish(&manifest)?;
        Ok(())
    })?;
    // Removing only this known staging link leaves the committed scene intact.
    let _ = fs::remove_file(candidate);
    Ok(json)
}

#[cfg(test)]
mod tests;
