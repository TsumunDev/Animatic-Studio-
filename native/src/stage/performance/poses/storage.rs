//! Content-addressed, bounded pose files. The file name never contains the user's label.
use super::*;
use crate::project::{Project, canonical};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};

const LIMIT: usize = 128;
const MAX_BYTES: u64 = 8192;
const FAILED: &str = "Bibliothèque de poses inaccessible.";
const FULL: &str = "Bibliothèque limitée à 128 poses.";
const TAMPERED: &str = "Fichier de pose modifié, redirigé ou invalide.";

pub(super) struct Row {
    pub id: String,
    pub name: String,
    pub model: String,
    pub skeleton: [u8; 32],
}

fn valid_id(id: &str) -> bool {
    id.len() == 64
        && id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn ids(root: &Path) -> R<Vec<String>> {
    let mut ids = Vec::new();
    for (n, file) in fs::read_dir(root).map_err(|_| FAILED)?.enumerate() {
        if n >= 8192 {
            return Err(
                "Trop de fichiers à la racine du projet pour inventorier les poses.".into(),
            );
        }
        let file = file.map_err(|_| FAILED)?.file_name();
        if let Some(id) = file
            .to_str()
            .and_then(|s| s.strip_prefix("pose-"))
            .and_then(|s| s.strip_suffix(".json"))
            .filter(|id| valid_id(id))
        {
            if ids.len() >= LIMIT {
                return Err(FULL.into());
            }
            ids.push(id.into());
        }
    }
    ids.sort();
    Ok(ids)
}

pub(super) fn read(root: &Path, id: &str) -> R<Saved> {
    if !valid_id(id) {
        return Err(TAMPERED.into());
    }
    let path = root.join(format!("pose-{id}.json"));
    if !path
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= MAX_BYTES)
        || canonical(&path)? != path
    {
        return Err(TAMPERED.into());
    }
    let mut bytes = Vec::new();
    let mut options = fs::File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(0x0020_0000);
    }
    options
        .open(path)
        .map_err(|_| FAILED)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| FAILED)?;
    if bytes.len() as u64 > MAX_BYTES || format!("{:x}", Sha256::digest(&bytes)) != id {
        return Err(TAMPERED.into());
    }
    let pose: Saved = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
    pose.validate()?;
    Ok(pose)
}

pub(super) fn list(root: &Path) -> R<(Vec<Row>, usize)> {
    let mut rows = Vec::new();
    let mut rejected = 0;
    for id in ids(root)? {
        match read(root, &id) {
            Ok(pose) => rows.push(Row {
                id,
                name: pose.name,
                model: pose.source,
                skeleton: pose.skeleton,
            }),
            Err(_) => rejected += 1,
        }
    }
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    Ok((rows, rejected))
}

fn write_new(root: &Path, pose: &Saved) -> R<String> {
    pose.validate()?;
    let bytes = serde_json::to_vec(pose).map_err(|_| INVALID)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(INVALID.into());
    }
    let id = format!("{:x}", Sha256::digest(&bytes));
    let path = root.join(format!("pose-{id}.json"));
    if path.try_exists().map_err(|_| FAILED)? {
        read(root, &id)?;
        return Ok(id);
    }
    if ids(root)?.len() >= LIMIT {
        return Err(FULL.into());
    }
    let mut file = fs::File::create_new(path).map_err(|_| FAILED)?;
    file.write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(|_| FAILED)?;
    Ok(id)
}

pub(super) fn save(project: &Project, pose: &Saved) -> R<String> {
    let _guard = project.lock_for_edit()?;
    project.state()?;
    write_new(&project.root, pose)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn immutable_pose_roundtrip_rejects_tampering_and_path_injection() {
        let root = canonical(&std::env::temp_dir()).unwrap().join(format!(
            "gx-bones-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::create_dir(&root).unwrap();
        let pose = Saved {
            version: 1,
            name: "../unique".into(),
            source: "Acteur".into(),
            skeleton: [2; 32],
            rotations: vec![[1., 2., 3.]],
        };
        let id = write_new(&root, &pose).unwrap();
        assert_eq!(write_new(&root, &pose).unwrap(), id);
        assert_eq!(read(&root, &id).unwrap(), pose);
        assert!(read(&root, "../unique").is_err());
        assert_eq!(list(&root).unwrap().0.len(), 1);
        let path = root.join(format!("pose-{id}.json"));
        fs::write(&path, b"altered").unwrap();
        assert!(write_new(&root, &pose).is_err());
        assert_eq!(list(&root).unwrap().1, 1);
        assert_eq!(fs::read(&path).unwrap(), b"altered");
        fs::remove_file(path).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
