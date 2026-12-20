//! Scope and pin explicitly selected working copies before Blender reads them.
use super::{Path, PathBuf, R, Sha256, canonical, fs};
use serde::Deserialize;
use std::io::Read;

const CAMERA_BYTES: u64 = 256 * 1024;
const MAX_BLEND_BYTES: u64 = 8 * 1024 * 1024 * 1024;

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct Location {
    world: String,
    dimension: String,
    series: String,
    location: String,
}

#[derive(Deserialize)]
struct CameraRecord {
    version: u32,
    scope: Location,
}

pub(super) struct WorkingCopy {
    pub path: PathBuf,
    pub cameras: Vec<u8>,
    pub sha256: String,
    _read_guard: fs::File,
}

impl WorkingCopy {
    pub(super) fn open(root: &Path, path: &Path, current: &[u8]) -> R<Self> {
        let rejected = || {
            "Choisis une copie Cameras.blend de ce lieu dans un dossier plateau du projet."
                .to_owned()
        };
        let same_place = || "Cette copie Blender appartient à un autre lieu ou monde.".to_owned();
        let resolved = canonical(path)?;
        if path != resolved {
            return Err(rejected());
        }
        let path = resolved;
        if path.file_name().and_then(|name| name.to_str()) != Some("Cameras.blend") {
            return Err(rejected());
        }
        let folder = path.parent().ok_or_else(rejected)?;
        if folder.parent() != Some(root)
            || !folder
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_prefix("plateau-"))
                .is_some_and(|stamp| !stamp.is_empty() && stamp.bytes().all(|c| c.is_ascii_digit()))
        {
            return Err(rejected());
        }
        let registry = folder.join("cameras.json");
        if canonical(&registry)? != registry || !registry.is_file() {
            return Err(rejected());
        }
        let mut cameras = Vec::new();
        fs::File::open(&registry)
            .map_err(|_| rejected())?
            .take(CAMERA_BYTES + 1)
            .read_to_end(&mut cameras)
            .map_err(|_| rejected())?;
        if cameras.len() as u64 > CAMERA_BYTES {
            return Err(rejected());
        }
        let prior: CameraRecord = serde_json::from_slice(&cameras).map_err(|_| rejected())?;
        let current: CameraRecord = serde_json::from_slice(current).map_err(|_| same_place())?;
        if prior.version != 1 || current.version != 1 || prior.scope != current.scope {
            return Err(same_place());
        }
        let mut options = fs::OpenOptions::new();
        options.read(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // Keep the selected file readable by Blender while preventing concurrent writes.
            options.share_mode(1);
            options.custom_flags(0x0020_0000); // FILE_FLAG_OPEN_REPARSE_POINT
        }
        let file = options.open(&path).map_err(|_| rejected())?;
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if file.metadata().map_err(|_| rejected())?.file_attributes() & 0x400 != 0 {
                return Err(rejected());
            }
        }
        let meta = file.metadata().map_err(|_| rejected())?;
        if !meta.is_file() || !(1..=MAX_BLEND_BYTES).contains(&meta.len()) {
            return Err(rejected());
        }
        let mut hash = Sha256::new();
        let n = std::io::copy(&mut (&file).take(MAX_BLEND_BYTES + 1), &mut hash)
            .map_err(|_| "Lecture de la copie Blender impossible.")?;
        if n != meta.len() {
            return Err("Copie Blender modifiée pendant la lecture.".into());
        }
        use sha2::Digest;
        Ok(Self {
            path,
            cameras,
            sha256: format!("{:x}", hash.finalize()),
            _read_guard: file,
        })
    }
}
