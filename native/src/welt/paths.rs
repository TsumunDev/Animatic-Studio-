use serde::{Deserialize, Serialize};
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn association_name(location: &str) -> String {
    use sha2::{Digest, Sha256};
    format!(
        "geonexis-welt-{:x}.json",
        Sha256::digest(location.as_bytes())
    )
}
const ASSOCIATION_LIMIT: u64 = 32 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Association {
    schema: u32,
    world: PathBuf,
}

pub(super) fn plain_file(path: &Path) -> io::Result<Metadata> {
    let metadata = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    use std::os::windows::fs::MetadataExt;
    #[cfg(windows)]
    let redirected = metadata.file_attributes() & 0x400 != 0;
    #[cfg(not(windows))]
    let redirected = false;
    if metadata.is_file() && !redirected {
        return Ok(metadata);
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidInput,
        "fichier ordinaire requis",
    ))
}

pub(super) fn project_root(path: &Path) -> Result<PathBuf, String> {
    use animatic_studio_engine::inventory::real_dir;
    if !real_dir(path) {
        return Err("Choisis un dossier de projet ordinaire.".into());
    }
    let root = fs::canonicalize(path).map_err(|e| e.to_string())?;
    for ancestor in root.ancestors() {
        if ancestor
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("region"))
        {
            return Err("Choisis un dossier de projet hors sauvegarde Minecraft.".into());
        }
        for marker in ["level.dat", "region"] {
            match fs::symlink_metadata(ancestor.join(marker)) {
                Ok(_) => {
                    return Err("Choisis un dossier de projet hors sauvegarde Minecraft.".into());
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.to_string()),
            }
        }
    }
    Ok(root)
}

fn world_file(path: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute()
        || !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("world"))
    {
        return Err("Un fichier .world est requis.".into());
    }
    plain_file(path).map_err(|e| format!("Fichier Welt inaccessible ({e})."))?;
    fs::canonicalize(path).map_err(|e| e.to_string())
}

pub(super) fn association(project: &Path, location: &str) -> Result<Option<PathBuf>, String> {
    let path = project.join(association_name(location));
    match plain_file(&path) {
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Association Welt inaccessible ({e}).")),
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|f| f.take(ASSOCIATION_LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > ASSOCIATION_LIMIT {
        return Err("Association Welt trop volumineuse.".into());
    }
    let entry: Association =
        serde_json::from_slice(&bytes).map_err(|e| format!("Association Welt illisible ({e})."))?;
    if entry.schema != 1 || !entry.world.is_absolute() {
        return Err("Format d’association Welt incompatible.".into());
    }
    Ok(Some(entry.world))
}

fn unique_suffix() -> Result<u128, String> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|t| t.as_nanos())
        .map_err(|e| e.to_string())
}

pub(super) fn associate(project: &Path, location: &str, path: &Path) -> Result<PathBuf, String> {
    let project = project_root(project)?;
    let world = world_file(path)?;
    association(&project, location)?;
    let entry = Association { schema: 1, world };
    let bytes = serde_json::to_vec_pretty(&entry).map_err(|e| e.to_string())?;
    let temp = project.join(format!(".engine-welt-{}.tmp", unique_suffix()?));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|e| e.to_string())?;
    let result = file.write_all(&bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(e) =
        result.and_then(|()| fs::rename(&temp, project.join(association_name(location))))
    {
        let _ = fs::remove_file(temp);
        return Err(format!("Association Welt non enregistrée ({e})."));
    }
    Ok(entry.world)
}

pub(super) fn prepare(project: &Path, world: &Path) -> Result<PathBuf, String> {
    let project = project_root(project)?;
    world_file(world)?;
    let path = project.join(format!("welt-stage-{}", unique_suffix()?));
    fs::create_dir(&path).map_err(|e| format!("Création du dossier neuf impossible ({e})."))?;
    Ok(path)
}

pub(super) fn launch(executable: &Path, world: &Path) -> Result<(), String> {
    let world = world_file(world)?;
    if !executable.is_absolute()
        || (cfg!(windows)
            && !executable
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("exe")))
    {
        return Err("Choisis le programme exécutable de Welt.".into());
    }
    plain_file(executable).map_err(|e| format!("Exécutable Welt inaccessible ({e})."))?;
    let executable = fs::canonicalize(executable).map_err(|e| e.to_string())?;
    let mut child = Command::new(executable)
        .arg(external_path(&world))
        .spawn()
        .map_err(|e| format!("Impossible de lancer Welt ({e})."))?;
    // Reap the independently owned editor on platforms that require wait().
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub(super) fn external_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    if let Some(text) = path.to_str() {
        // The Java launcher's file picker expects the usual printable path.
        if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{unc}"));
        }
        if let Some(local) = text.strip_prefix(r"\\?\")
            && local.as_bytes().get(1) == Some(&b':')
        {
            return PathBuf::from(local);
        }
    }
    path.to_owned()
}
