//! A production ID is a local reference, never a credential or a world fingerprint.
use super::{Binding, R, atomic, canonical, encode, io, outside, read, revision};
use serde::{Deserialize, Serialize};
use std::{fs::File, io::ErrorKind, path::Path, time::SystemTime};

const NAME: &str = "identity-v1.json";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Identity {
    version: u8,
    id: String,
}

pub(crate) fn load(root: &Path) -> R<Option<String>> {
    let path = root.join(NAME);
    match path.symlink_metadata() {
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_file() && m.len() <= 512 && canonical(&path)? == path => (),
        _ => return Err("Identité de projet inaccessible.".into()),
    }
    let identity: Identity = read(&path)?;
    if identity.version != 1
        || identity.id.len() != 64
        || !identity
            .id
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    {
        return Err("Identité de projet invalide.".into());
    }
    Ok(Some(identity.id))
}

// Only for a newly-created project or an explicit desktop decision. Compare again
// under the project lock, including the old ID when splitting a folder copy.
pub(crate) fn assign(root: &Path, world: &str, expected: Option<&str>) -> R<String> {
    let path = root.join("studio.lock");
    if canonical(root)? != root
        || canonical(&path)? != path
        || !path.symlink_metadata().map_err(io)?.is_file()
    {
        return Err("Verrou de projet inaccessible.".into());
    }
    let lock = File::options()
        .read(true)
        .write(true)
        .open(path)
        .map_err(io)?;
    lock.try_lock().map_err(|_| "Projet occupé. Réessaie.")?;
    let binding: Binding = read(&root.join("geonexis.json"))?;
    outside(root, &binding)?;
    if binding.world_id != world || load(root)?.as_deref() != expected {
        return Err("Identité modifiée. Rouvre le dossier.".into());
    }
    let id = revision::hash(&encode(&(
        root,
        SystemTime::now(),
        std::process::id(),
        expected,
    ))?);
    atomic(
        root,
        NAME,
        &encode(&Identity {
            version: 1,
            id: id.clone(),
        })?,
    )?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn legacy_move_copy_split_and_stale_assignment() {
        let temp = canonical(&std::env::temp_dir()).unwrap().join(format!(
            "gx-id-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let world = temp.join("world");
        let project = temp.join("Vallée");
        let moved = temp.join("renamed");
        let copy = temp.join("copy");
        for dir in [&world, &project, &copy] {
            fs::create_dir_all(dir).unwrap();
        }
        let world_id = revision::hash(&encode(&world).unwrap());
        let binding = Binding {
            version: super::super::VERSION,
            world,
            world_id: world_id.clone(),
            assets: None,
            packs: vec![],
        };
        for dir in [&project, &copy] {
            File::create_new(dir.join("studio.lock")).unwrap();
            atomic(dir, "geonexis.json", &encode(&binding).unwrap()).unwrap();
        }
        assert_eq!(load(&project).unwrap(), None);
        let id = assign(&project, &world_id, None).unwrap();
        assert!(assign(&project, &world_id, None).is_err());
        fs::rename(project, &moved).unwrap();
        assert_eq!(load(&moved).unwrap().as_ref(), Some(&id));
        fs::copy(moved.join(NAME), copy.join(NAME)).unwrap();
        assert_eq!(load(&copy).unwrap(), load(&moved).unwrap());
        assert_ne!(id, assign(&copy, &world_id, Some(&id)).unwrap());
        assert!(assign(&copy, &world_id, Some(&id)).is_err());
        assert_eq!(load(&moved).unwrap().as_ref(), Some(&id));
        fs::write(copy.join(NAME), b"{}").unwrap();
        assert!(load(&copy).is_err());
        assert!(assign(&copy, &world_id, None).is_err());
        fs::remove_dir_all(temp).unwrap();
    }
}
