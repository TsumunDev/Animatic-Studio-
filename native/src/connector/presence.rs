//! Project-scoped MCP activity tracked by OS locks in the local profile.
use crate::{project::canonical, studio::home::profile};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

const SLOTS: usize = 8;

pub(crate) struct Session {
    _lock: File,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Client {
    Codex,
    Other,
}

impl Client {
    pub(super) fn from_name(name: &str) -> Self {
        let name = name.trim().to_ascii_lowercase();
        if matches!(
            name.as_str(),
            "codex" | "codex-cli" | "codex_exec" | "codex exec"
        ) || name.starts_with("codex-")
            || name.starts_with("codex ")
        {
            Self::Codex
        } else {
            Self::Other
        }
    }

    fn slot(self, root: &Path, slot: usize) -> PathBuf {
        let name = match self {
            Self::Codex => "codex",
            Self::Other => "mcp",
        };
        root.join(format!("{name}-{slot}.lock"))
    }
}

pub(crate) fn directory(profile: &Path, project: &Path) -> PathBuf {
    let identity = Sha256::digest(project.as_os_str().as_encoded_bytes());
    profile.join("mcp-v1").join(format!("{identity:x}"))
}

pub(crate) fn file(path: &Path, create: bool) -> io::Result<File> {
    if create {
        match File::options()
            .read(true)
            .write(true)
            .create_new(true)
            .open(path)
        {
            Ok(f) => return Ok(f),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => (),
            Err(err) => return Err(err),
        }
    }
    if !path.symlink_metadata()?.is_file() || canonical(path).ok().as_deref() != Some(path) {
        return Err(io::Error::other("Fichier de présence invalide."));
    }
    File::options().read(true).write(create).open(path)
}

impl Session {
    pub(super) fn start(project: &Path, client: Client) -> Option<Self> {
        Self::claim(&profile()?, project, client)
    }

    fn claim(profile: &Path, project: &Path, client: Client) -> Option<Self> {
        let root = directory(profile, project);
        fs::create_dir_all(&root).ok()?;
        if canonical(&root).ok()? != root {
            return None;
        }
        (0..SLOTS).find_map(|i| {
            let lock = file(&client.slot(&root, i), true).ok()?;
            lock.try_lock().ok()?;
            Some(Self { _lock: lock })
        })
    }
}

pub(crate) fn studio_key() -> Option<PathBuf> {
    Some(profile()?.join("shared-stage-v1.lock"))
}
pub(crate) fn active(project: &Path) -> Option<Client> {
    visible(&profile()?, project)
}

fn visible(profile: &Path, project: &Path) -> Option<Client> {
    let root = directory(profile, project);
    if canonical(&root).ok()? != root {
        return None;
    }
    [Client::Codex, Client::Other].into_iter().find(|client| {
        (0..SLOTS).any(|i| {
            let Ok(file) = file(&client.slot(&root, i), false) else {
                return false;
            };
            matches!(
                file.try_lock_shared(),
                Err(std::fs::TryLockError::WouldBlock)
            )
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_live_project_sessions_are_visible() {
        let temp = std::env::temp_dir().join(format!(
            "gx-mcp-presence-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&temp).unwrap();
        let root = canonical(&temp).unwrap();
        let project = root.join("first");
        assert!(visible(&root, &project).is_none());
        let other = Session::claim(&root, &project, Client::from_name("Another client")).unwrap();
        assert!(visible(&root, &project) == Some(Client::Other));
        let c1 = Session::claim(&root, &project, Client::from_name("codex-cli")).unwrap();
        let c2 = Session::claim(&root, &project, Client::from_name("Codex")).unwrap();
        assert!(visible(&root, &project) == Some(Client::Codex));
        assert!(visible(&root, &root.join("second")).is_none());
        drop(c1);
        assert!(visible(&root, &project) == Some(Client::Codex));
        drop(c2);
        assert!(visible(&root, &project) == Some(Client::Other));
        drop(other);
        assert!(visible(&root, &project).is_none());
        fs::remove_dir_all(&root).unwrap();
    }
}
