use super::{FileKey, MAX_TABS, relative};
use crate::studio::home::{catalog, profile};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::PathBuf;

const FILE: &str = "explorer-v1.json";
const MAX_PROJECTS: usize = 48;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Preferences {
    pub width: f32,
    pub visible: bool,
    pub projects: Vec<ProjectFiles>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ProjectFiles {
    pub project: PathBuf,
    pub root: PathBuf,
    pub expanded: Vec<PathBuf>,
    pub tabs: Vec<FileKey>,
}

fn read(root: &std::path::Path) -> io::Result<Preferences> {
    match catalog::read_json::<Preferences>(&root.join(FILE), 256 * 1024) {
        Ok(mut prefs) => {
            prefs.projects.retain(|p| {
                p.project.is_absolute()
                    && p.root.is_absolute()
                    && p.expanded.len() <= 48
                    && p.expanded.iter().all(|p| relative(p))
                    && p.tabs.len() <= MAX_TABS
                    && p.tabs
                        .iter()
                        .all(|k| k.root.is_absolute() && relative(&k.path))
            });
            prefs.projects.truncate(MAX_PROJECTS);
            Ok(prefs)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Preferences::default()),
        Err(e) => Err(e),
    }
}

impl Preferences {
    pub(super) fn load() -> Option<Self> {
        read(&profile()?).ok()
    }

    pub(super) fn save(&mut self, project: ProjectFiles) -> io::Result<()> {
        let Some(profile) = profile() else {
            return Ok(());
        };
        let updated = catalog::edit_profile(&profile, FILE, "explorer-v1.lock", read, |prefs| {
            prefs.width = self.width;
            prefs.visible = self.visible;
            prefs.projects.retain(|p| p.project != project.project);
            prefs.projects.insert(0, project.clone());
            prefs.projects.truncate(MAX_PROJECTS);
            Ok(())
        })?;
        *self = updated;
        Ok(())
    }
}
