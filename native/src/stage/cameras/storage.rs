use super::{Scope, Stored};
use crate::project::{Binding, Project, R, canonical};
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const LIMIT: u64 = 256 * 1024;
static TEMP_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Clone)]
pub(super) struct Storage {
    pub(super) root: PathBuf,
    pub(super) record: PathBuf,
    binding: Binding,
}

fn io(_: std::io::Error) -> String {
    "Fichier de caméras indisponible.".into()
}

// Inspect the entry itself so a dangling link cannot look like an absent registry.
fn ordinary(path: &Path) -> R<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() && canonical(path)? == path => Ok(true),
        Ok(_) => Err("Lien ou fichier spécial dans le registre des caméras.".into()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(io(e)),
    }
}

fn read<T: DeserializeOwned>(path: &Path, limit: u64) -> R<Option<T>> {
    if !ordinary(path)? {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(io)?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(io)?;
    if bytes.len() as u64 > limit {
        return Err("Registre de caméras trop volumineux.".into());
    }
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|_| "Registre de caméras illisible.".into())
}

impl Storage {
    pub(super) fn new(project: &Project, scope: &Scope) -> R<Self> {
        Self::for_scope(project.root.clone(), project.binding.clone(), scope)
    }

    pub(super) fn for_scope(root: PathBuf, binding: Binding, scope: &Scope) -> R<Self> {
        let scope = serde_json::to_vec(scope).map_err(|_| "Lieu de caméra invalide.")?;
        let record = root.join(format!("cameras-{:x}.json", Sha256::digest(scope)));
        Ok(Self {
            root,
            record,
            binding,
        })
    }

    pub(super) fn read(&self) -> R<Option<Stored>> {
        if canonical(&self.root)? != self.root {
            return Err("Le dossier du projet a été redirigé.".into());
        }
        read(&self.record, LIMIT)
    }

    pub(super) fn save(&self, previous: &Stored, mut next: Stored) -> R<Stored> {
        let path = self.root.join("studio.lock");
        if !ordinary(&path)? {
            return Err("Verrou de projet absent.".into());
        }
        let lock = File::options()
            .read(true)
            .write(true)
            .open(&path)
            .map_err(io)?;
        lock.try_lock().map_err(|_| "Projet occupé. Réessaie.")?;
        if read::<Binding>(&self.root.join("geonexis.json"), LIMIT)?.as_ref() != Some(&self.binding)
        {
            return Err("Inscription modifiée. Rouvre le projet.".into());
        }
        // Compare the revision independently of floating-point parsing.
        if let Some(current) = self.read()? {
            current.validate(&previous.scope)?;
            if current.revision != previous.revision {
                return Err("Caméras modifiées ailleurs. Recharge la scène.".into());
            }
        } else if previous.revision != 0 {
            return Err("Caméras modifiées ailleurs. Recharge la scène.".into());
        }
        next.revision = previous
            .revision
            .checked_add(1)
            .ok_or("Trop de révisions du registre.")?;
        let bytes = serde_json::to_vec_pretty(&next).map_err(|_| "Caméras non sérialisables.")?;
        if bytes.len() as u64 > LIMIT {
            return Err("Registre de caméras trop volumineux.".into());
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| "Horloge invalide.")?
            .as_nanos();
        let temp = self.root.join(format!(
            ".gx-cameras-{}-{now}-{}.tmp",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let mut file = File::create_new(&temp).map_err(io)?;
        let result = file.write_all(&bytes).and_then(|_| file.sync_all());
        drop(file);
        if let Err(e) = result.and_then(|_| fs::rename(&temp, &self.record)) {
            let _ = fs::remove_file(temp);
            return Err(io(e));
        }
        Ok(next)
    }
}
