use super::Input;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::{
    fs::{self, File, Metadata},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_MANIFEST: u64 = 32 * 1024;

pub(super) fn hex_id(id: &str) -> bool {
    id.len() == 64
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub(super) fn root(output: &Path, plan_id: &str) -> Result<PathBuf, String> {
    if !hex_id(plan_id) {
        return Err("Identifiant de plan invalide.".into());
    }
    let output = output.canonicalize().map_err(|e| e.to_string())?;
    if !output.is_dir() {
        return Err("La sortie du projet doit être un dossier existant.".into());
    }
    Ok(output.join("takes").join(plan_id))
}

fn under(path: &Path, parent: &Path) -> bool {
    if cfg!(windows) {
        let parent = parent.to_string_lossy().to_lowercase();
        return path
            .ancestors()
            .any(|p| p.to_string_lossy().to_lowercase() == parent);
    }
    path.starts_with(parent)
}

fn name_eq(path: &Path, name: &str) -> bool {
    path.file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case(name))
}

pub(super) fn check_sources(root: &Path, input: &Input) -> Result<(), String> {
    let world = input.world.canonicalize().map_err(|e| e.to_string())?;
    if !world.is_dir() {
        return Err("Source Minecraft invalide.".into());
    }
    let mut save = world.as_path();
    if name_eq(save, "region") {
        save = save.parent().unwrap_or(save);
    }
    if name_eq(save, "DIM1") || name_eq(save, "DIM-1") {
        save = save.parent().unwrap_or(save);
    }
    if let Some(dimensions) = save.ancestors().skip(1).find(|p| name_eq(p, "dimensions")) {
        save = dimensions.parent().unwrap_or(save);
    }
    if under(root, save)
        || root.ancestors().any(|p| {
            ["region", "poi", "entities"]
                .iter()
                .any(|name| name_eq(p, name))
                || p.join("level.dat").exists()
        })
    {
        return Err("Choisis un dossier de projet hors de la sauvegarde Minecraft.".into());
    }
    for source in std::iter::once(&input.assets).chain(&input.packs) {
        let path = source.canonicalize().map_err(|e| e.to_string())?;
        if under(root, &path) {
            return Err("Choisis un dossier de projet hors des ressources Minecraft.".into());
        }
    }
    Ok(())
}

fn is_link(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE_POINT: u32 = 0x400;
        if meta.file_attributes() & REPARSE_POINT != 0 {
            return true;
        }
    }
    meta.file_type().is_symlink()
}

pub(super) fn directory(path: &Path) -> Result<(), String> {
    match fs::create_dir(path) {
        Ok(()) => (),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
        Err(e) => return Err(e.to_string()),
    }
    let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_dir() || is_link(&meta) || path.canonicalize().map_err(|e| e.to_string())? != path {
        return Err("Dossier de prise redirigé ou invalide.".into());
    }
    Ok(())
}

pub(super) fn regular_file(path: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() && !is_link(&meta) => Ok(true),
        Ok(_) => Err("Lien ou fichier spécial dans le dossier de prise.".into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

pub(super) fn lock(root: &Path) -> Result<File, String> {
    directory(root.parent().ok_or("Racine de prise invalide.")?)?;
    directory(root)?;
    let path = root.join(".lock");
    let file = match File::create_new(&path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists && regular_file(&path)? => {
            File::open(&path).map_err(|e| e.to_string())?
        }
        Err(e) => return Err(e.to_string()),
    };
    file.try_lock()
        .map_err(|_| "Un autre export utilise ce plan de prise.")?;
    Ok(file)
}

pub(super) fn read_manifest<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, String> {
    if !regular_file(path)? {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_MANIFEST + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_MANIFEST {
        return Err("Manifeste de prise hors limite.".into());
    }
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|_| "Manifeste de prise illisible.".into())
}

pub(super) struct StagedManifest(PathBuf);

impl Drop for StagedManifest {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

impl StagedManifest {
    pub(super) fn publish(self, target: &Path) -> Result<(), String> {
        link(&self.0, target)
    }
}

pub(super) fn stage_manifest(path: &Path, manifest: &Value) -> Result<StagedManifest, String> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let tick = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?;
    let temp = path.with_extension(format!(
        "{}-{}-{}.tmp",
        std::process::id(),
        tick.as_nanos(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut bytes = serde_json::to_vec_pretty(manifest).map_err(|e| e.to_string())?;
    bytes.push(b'\n');
    if bytes.len() as u64 > MAX_MANIFEST {
        return Err("Manifeste de prise hors limite.".into());
    }
    let mut file = File::create_new(&temp).map_err(|e| e.to_string())?;
    let staged = StagedManifest(temp);
    let result = file.write_all(&bytes).and_then(|()| file.sync_all());
    drop(file);
    result.map_err(|e| e.to_string())?;
    Ok(staged)
}

pub(super) fn link(source: &Path, target: &Path) -> Result<(), String> {
    fs::hard_link(source, target).map_err(|e| format!("Publication de prise impossible : {e}"))
}
