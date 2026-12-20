use crate::Format;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

#[derive(Default, Debug, Clone)]
pub struct Options {
    pub instances: bool,
    pub dense: bool,
    pub focus: bool,
    pub appearance: geonexis::appearance::Appearance,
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
        }))
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
    pub fn cancel(&self) -> Result<(), String> {
        if !self.cancelled() {
            fs::remove_dir(&self.path).map_err(|e| format!("Annulation impossible : {e}"))?;
            self.cancelled.store(true, Ordering::Release);
        }
        Ok(())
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
            && total <= geonexis::blocks::compact::MAX_CHUNKS
            && total > 0
        {
            self.steps.store((total << 32) | done, Ordering::Relaxed);
        }
    }
    pub fn label(&self) -> String {
        if self.cancelled() {
            return "Annulation en cours…".into();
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
    fn routing() {
        assert!(enabled(Format::Blend, true, true));
        assert!(!enabled(Format::Blend, false, true));
        assert!(!enabled(Format::Blend, true, false));
        assert!(!enabled(Format::Tiled, true, true));
        assert!(!enabled(Format::Obj, true, true));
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
