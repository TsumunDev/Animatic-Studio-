use crate::Format;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

#[derive(Default, Debug, Clone)]
pub struct Options {
    pub block_bounds: Option<[i32; 4]>,
    pub instances: bool,
    pub dense: bool,
    pub focus: bool,
    pub entity_types: Vec<String>,
    pub motion: crate::motion::Motion,
    pub appearance: animatic_studio_engine::appearance::Appearance,
    pub ray_partition: bool,
    pub disable_fusion: bool,
    pub exceptions: Vec<String>,
}

// The worker only reads the presence of this private, empty directory. Removing
// it requests cancellation. No process enumeration, signals or shell commands.
pub struct Progress {
    path: PathBuf,
    pub work: Option<PathBuf>,
    pub progressive: bool,
    cancelled: AtomicBool,
    steps: AtomicU64,
    validating: AtomicBool,
    published: Mutex<bool>,
}

impl Progress {
    #[cfg(test)]
    pub fn new() -> Result<Arc<Self>, String> {
        Self::in_folder(None, false)
    }
    pub fn in_folder(work: Option<PathBuf>, progressive: bool) -> Result<Arc<Self>, String> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let tick = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("geonexis-{}-{tick}-{id}", std::process::id()));
        fs::create_dir(&path).map_err(|e| format!("Suivi de l’export impossible : {e}"))?;
        Ok(Arc::new(Self {
            path,
            work,
            progressive,
            cancelled: AtomicBool::new(false),
            steps: AtomicU64::new(0),
            validating: AtomicBool::new(false),
            published: Mutex::new(false),
        }))
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
    // A region batch shares a cancellation token, but each file has its own
    // sector count. The previous region may already have been published.
    pub fn begin_region(&self) {
        self.steps.store(0, Ordering::Relaxed);
    }
    pub(crate) fn begin_validation(&self) {
        self.validating.store(true, Ordering::Relaxed);
    }
    pub fn storage_failure(&self, output: &[u8]) -> Option<String> {
        if !output
            .split(|&v| v == b'\n')
            .any(|line| matches!(line, b"GX_STORAGE_FULL" | b"GX_STORAGE_FULL\r"))
        {
            return None;
        }
        let mut message = String::from(
            "Espace disque insuffisant. Libère de la place sur les disques de travail et de sortie.",
        );
        if self.work.is_some() {
            message.push_str(
                " Garde le même dossier de travail pour vérifier les secteurs réutilisables.",
            );
        }
        Some(message)
    }
    pub fn cancellation_notice(&self) -> String {
        let mut message = String::from("Export annulé. Aucun fichier publié.");
        if self.work.is_some() {
            let steps = self.steps.load(Ordering::Relaxed);
            let done = steps & 0xffff_ffff;
            if done > 0 {
                message.push_str(&format!(" Secteurs terminés : {done} / {}.", steps >> 32));
            }
            message.push_str(" Relance le même export avec le même dossier de travail.");
        }
        message
    }
    pub fn cancel(&self) -> Result<(), String> {
        let published = self.published.lock().map_err(|e| e.to_string())?;
        if !*published && !self.cancelled() {
            fs::remove_dir(&self.path).map_err(|e| format!("Annulation impossible : {e}"))?;
            self.cancelled.store(true, Ordering::Release);
        }
        Ok(())
    }
    pub(crate) fn publish_take<T>(
        &self,
        publish: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let mut published = self.published.lock().map_err(|e| e.to_string())?;
        if self.cancelled() {
            return Err(self.cancellation_notice());
        }
        let result = publish()?;
        *published = true;
        Ok(result)
    }
    pub fn line(&self, line: &[u8]) {
        let Some(raw) = line.strip_prefix(b"GX_STEP ") else {
            return;
        };
        let Ok(line) = std::str::from_utf8(raw) else {
            return;
        };
        let Some((a, b)) = line.trim().split_once(' ') else {
            return;
        };
        if let (Ok(done), Ok(total)) = (a.parse::<u64>(), b.parse::<u64>())
            && done <= total
            && total <= animatic_studio_engine::blocks::compact::MAX_CHUNKS
            && total > 0
        {
            self.steps.store((total << 32) | done, Ordering::Relaxed);
        }
    }
    pub fn label(&self) -> String {
        if self.cancelled() {
            return "Annulation en cours…".into();
        }
        if self.validating.load(Ordering::Relaxed) {
            return "Réouverture de la prise dans Blender…".into();
        }
        let value = self.steps.load(Ordering::Relaxed);
        let total = value >> 32;
        let done = value & 0xffff_ffff;
        if total == 0 {
            "Lecture des chunks et des textures…".into()
        } else if done == total {
            format!("{total} secteurs · enregistrement et vérification…")
        } else {
            format!("{done} / {total} secteurs terminés")
        }
    }
}
impl Drop for Progress {
    fn drop(&mut self) {
        if !self.cancelled() {
            let _ = fs::remove_dir(&self.path);
        }
    }
}

pub fn enabled(format: Format, textured: bool, compact: bool) -> bool {
    format == Format::Blend && textured && compact
}

pub fn chunks([x, z, ex, ez]: [i32; 4]) -> Result<[i32; 4], String> {
    let bounds = [x, z, ex, ez].map(|v| v.div_euclid(16));
    if x > ex
        || z > ez
        || !bounds
            .iter()
            .all(|v| (crate::MIN_CHUNK..=crate::MAX_CHUNK).contains(v))
    {
        return Err("Bornes de blocs inversées ou hors du monde Java.".into());
    }
    Ok(bounds)
}

pub fn validate_crop(blocks: Option<[i32; 4]>, bounds: [i32; 4]) -> Result<(), String> {
    if let Some(blocks) = blocks
        && chunks(blocks)? != bounds
    {
        return Err("La coupe en blocs ne correspond plus aux chunks sélectionnés.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ExportRequest, ScenePreset, Tools};
    use std::{env, path::PathBuf};
    #[test]
    fn cancellation_and_progress_are_per_job() {
        let p = Progress::new().unwrap();
        let q = Progress::new().unwrap();
        p.line(b"GX_STEP 50 1024\r");
        p.line(b"GX_STEP 5000 4000");
        assert!(p.label().starts_with("50 / 1024"));
        p.cancel().unwrap();
        p.cancel().unwrap();
        assert!(!p.path().exists() && q.path().exists());
        let path = q.path().to_owned();
        drop(q);
        assert!(!path.exists());
    }
    #[test]
    fn cancellation_distinguishes_confirmed_progress_from_possible_reuse() {
        let plain = Progress::new().unwrap();
        plain.line(b"GX_STEP 2 4");
        assert_eq!(
            plain.cancellation_notice(),
            "Export annulé. Aucun fichier publié."
        );
        let tracked = Progress::in_folder(Some(env::temp_dir()), false).unwrap();
        assert!(!tracked.cancellation_notice().contains("terminés"));
        tracked.line(b"GX_STEP 1 4");
        tracked.cancel().unwrap();
        let message = tracked.cancellation_notice();
        assert!(message.contains("1 / 4") && message.contains("même dossier"));
    }
    #[test]
    fn a_new_region_never_reports_the_previous_file_as_recoverable() {
        let progress = Progress::in_folder(Some(env::temp_dir()), false).unwrap();
        progress.line(b"GX_STEP 4 4");
        progress.begin_region();
        assert!(progress.label().starts_with("Lecture"));
        progress.cancel().unwrap();
        assert!(!progress.cancellation_notice().contains("terminés"));
    }
    #[test]
    fn storage_notice_requires_a_complete_marker_and_an_enabled_journal_for_retry_advice() {
        let plain = Progress::new().unwrap();
        assert!(plain.storage_failure(b"file GX_STORAGE_FULL\n").is_none());
        assert!(
            !plain
                .storage_failure(b"GX_STORAGE_FULL\n")
                .unwrap()
                .contains("même dossier")
        );
        let tracked = Progress::in_folder(Some(env::temp_dir()), false).unwrap();
        let message = tracked
            .storage_failure(b"GX_STEP 1 4\r\nGX_STORAGE_FULL\r\n")
            .unwrap();
        assert!(message.contains("disque") && message.contains("même dossier"));
    }
    #[test]
    fn routing() {
        assert!(enabled(Format::Blend, true, true));
        assert!(!enabled(Format::Blend, false, true));
        assert!(!enabled(Format::Blend, true, false));
        assert!(!enabled(Format::Tiled, true, true));
        assert!(!enabled(Format::Obj, true, true));
    }
    #[test]
    #[ignore = "requires a closed Java 26.3 fixture, matching assets, Blender and a fresh output directory"]
    fn real_compact_recovery() {
        let path = |k: &str| PathBuf::from(env::var_os(k).unwrap());
        let tools = Tools::discover(
            Some(path("GEONEXIS_BIN")),
            Some(path("BLENDER_BIN")),
            None,
            Some(path("GX_PIPELINE")),
        )
        .unwrap();
        let folder = path("GX_RECOVERY_DIR");
        fs::create_dir(&folder).unwrap();
        let work = folder.join("work");
        fs::create_dir(&work).unwrap();
        // All 64 chunks fit in one region. Only mutate our private copy.
        let world = folder.join("snapshot");
        fs::create_dir(&world).unwrap();
        let region = world.join("r.4.-2.mca");
        let source = animatic_studio_engine::world::region_dir(&path("GX_WORLD"))
            .unwrap()
            .join("r.4.-2.mca");
        fs::copy(&source, &region).unwrap();
        let pack = folder.join("overlay");
        let models = pack.join("assets/minecraft/models/block");
        fs::create_dir_all(&models).unwrap();
        // An unused resource isolates pack identity from the resolved palette.
        let model = models.join("gx_probe.json");
        let original = br#"{"parent":"block/stone"}"#;
        fs::write(&model, original).unwrap();
        let mut request = ExportRequest {
            world,
            out: folder.join("resumed.blend"),
            bounds: [140, -48, 147, -41],
            origin: Some([2303, 185, -512]),
            rules: None,
            merge_faces: true,
            y_bounds: None,
            scene_preset: ScenePreset::Isometric,
            assets: Some(path("GX_ASSETS")),
            packs: vec![pack],
        };
        let options = Options {
            instances: true,
            dense: true,
            ..Default::default()
        };
        let interrupted = Progress::in_folder(Some(work.clone()), false).unwrap();
        std::thread::scope(|s| {
            let job =
                s.spawn(|| tools.export_compact(&request, 1, &[], options.clone(), &interrupted));
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(90);
            while interrupted.steps.load(Ordering::Relaxed) as u32 == 0
                && !job.is_finished()
                && std::time::Instant::now() < deadline
            {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            interrupted.cancel().unwrap();
            let notice = job.join().unwrap().unwrap_err();
            assert!(
                notice.contains("annulé") && notice.contains("même dossier"),
                "{notice}"
            );
        });
        let confirmed = interrupted.steps.load(Ordering::Relaxed) as u32;
        assert!(confirmed > 0 && !request.out.exists());
        let expect_cold = |name: &str, req: &ExportRequest, opts: Options| {
            let progress = Progress::in_folder(Some(work.clone()), false).unwrap();
            let result = tools.export_compact(req, 1, &[], opts, &progress).unwrap();
            assert_eq!(result.resumed, Some(0), "obsolete sectors after {name}");
            assert!(!result.checkpoint_retained);
            println!("{name}: 0 reused, {} quads", result.quads);
            result.quads
        };
        request.out = folder.join("changed-pack.blend");
        fs::write(&model, br#"{"parent":"block/grass"}"#).unwrap();
        let unchanged_geometry = expect_cold("pack edit", &request, options.clone());
        fs::write(&model, original).unwrap();

        request.out = folder.join("changed-source.blend");
        {
            use std::io::{Seek, SeekFrom, Write};
            let mut file = fs::OpenOptions::new().write(true).open(&region).unwrap();
            // Clear only the Anvil location of the first chunk (140, -48).
            file.seek(SeekFrom::Start(4 * (12 + 16 * 32))).unwrap();
            file.write_all(&[0; 4]).unwrap();
        }
        let changed_geometry = expect_cold("terrain edit", &request, options.clone());
        assert_ne!(unchanged_geometry, changed_geometry);
        fs::copy(&source, &region).unwrap();

        request.out = folder.join("changed-origin.blend");
        request.origin = Some([2304, 185, -512]);
        expect_cold("origin shift", &request, options.clone());
        request.origin = Some([2303, 185, -512]);
        request.out = folder.join("changed-options.blend");
        expect_cold(
            "fusion setting",
            &request,
            Options {
                disable_fusion: true,
                ..options.clone()
            },
        );
        request.out = folder.join("resumed.blend");
        let retry = Progress::in_folder(Some(work.clone()), false).unwrap();
        let restored = tools
            .export_compact(&request, 1, &[], options.clone(), &retry)
            .unwrap();
        assert!(
            restored
                .resumed
                .is_some_and(|n| n >= u64::from(confirmed) && n <= 64)
        );
        assert!(!restored.checkpoint_retained && fs::read_dir(work).unwrap().next().is_none());
        request.out = folder.join("fresh.blend");
        let fresh = tools
            .export_compact(&request, 1, &[], options, &Progress::new().unwrap())
            .unwrap();
        assert_eq!(restored.quads, fresh.quads);
        assert_eq!(restored.vertices, fresh.vertices);
        assert_eq!(restored.instances, fresh.instances);
        assert_eq!(unchanged_geometry, fresh.quads);
        fs::remove_file(region).unwrap();
        fs::remove_dir(&request.world).unwrap();
        println!(
            "{} confirmed, {} reused, {} quads",
            confirmed,
            restored.resumed.unwrap(),
            fresh.quads
        );
    }

    #[test]
    #[ignore = "requires a local 26.3 fixture, packaged engine and Blender"]
    fn real_compact() {
        let path = |k: &str| PathBuf::from(env::var_os(k).unwrap());
        let tools = Tools::discover(
            Some(path("GEONEXIS_BIN")),
            Some(path("BLENDER_BIN")),
            None,
            Some(path("GX_PIPELINE")),
        )
        .unwrap();
        let request = ExportRequest {
            world: path("GX_WORLD"),
            out: path("GX_DEST"),
            bounds: [145, -42, 147, -40],
            origin: Some([2344, 64, -648]),
            rules: Some("split:chest,skeleton_skull".to_owned()),
            merge_faces: true,
            y_bounds: None,
            scene_preset: ScenePreset::Isometric,
            assets: Some(path("GX_ASSETS")),
            packs: Vec::new(),
        };
        let progress = Progress::new().unwrap();
        let options = Options {
            instances: true,
            dense: true,
            focus: true,
            ..Default::default()
        };
        let result = tools
            .export_compact(&request, 2, &[(0, 0)], options.clone(), &progress)
            .unwrap();
        assert!(progress.label().starts_with("4 secteurs"));
        assert_eq!(result.origin_xz, [2344, -648]);
        assert_eq!(result.missing_faces, Some(0));
        assert!(
            result.merged.unwrap() > 0
                && result.instances.unwrap() > 0
                && result.stored.unwrap() < result.quads
        );
        assert!(
            tools
                .export_compact(&request, 2, &[], Options::default(), &progress)
                .is_err()
        );
        let mut direct = request;
        direct.out = direct.out.with_extension("direct.blend");
        let merged = tools
            .export_compact(&direct, 2, &[(0, 0)], Options::default(), &progress)
            .unwrap();
        assert_eq!(merged.instances, Some(0));
        assert_eq!(merged.stored, Some(merged.quads));
        assert_eq!(merged.quads, result.quads);
        assert_eq!(merged.merged, result.merged);
        direct.out = direct.out.with_extension("cancel.blend");
        direct.bounds = [140, -48, 155, -33];
        let probe = Progress::new().unwrap();
        std::thread::scope(|s| {
            let job = s.spawn(|| tools.export_compact(&direct, 2, &[(0, 0)], options, &probe));
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(90);
            while std::time::Instant::now() < deadline {
                if probe.steps.load(Ordering::Relaxed) > 0 || job.is_finished() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            probe.cancel().unwrap();
            assert!(probe.steps.load(Ordering::Relaxed) > 0);
            assert!(job.join().unwrap().err().unwrap().contains("annulé"));
        });
        assert!(!direct.out.exists());
    }
}
