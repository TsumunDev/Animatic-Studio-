//! Small, local catalogue records. Listing them does not open a world.
use crate::{
    display_name,
    project::{Binding, State, canonical},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    env, fs,
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_ENTRIES: usize = 96;
const MAX_RECORD: u64 = 512 * 1024;
const NAME: &str = "projects-v2.json";

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Entry {
    pub root: PathBuf,
    pub world_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    pub title: String,
    pub subtitle: String,
    pub image: Option<String>,
    pub opened: u64,
    pub pinned: bool,
    #[serde(default)]
    pub archived: bool,
}

impl Entry {
    pub fn matches_move(&self, other: &Entry) -> bool {
        self.world_id == other.world_id
            && self.project_id.is_some()
            && self.project_id == other.project_id
    }
    pub fn from_state(root: PathBuf, world_id: String, state: &State, opened: u64) -> Self {
        let plan = state
            .locations
            .last()
            .or_else(|| state.history.last().map(|t| &t.plan));
        let slate = state
            .draft
            .as_ref()
            .map(|frame| &frame.slate)
            .or_else(|| plan.map(|p| &p.frame.slate));
        Self {
            project_id: crate::project::identity::load(&root).ok().flatten(),
            title: display_name(&root),
            subtitle: slate.map_or_else(String::new, |s| {
                format!("{} · {} · {}", s.series, s.episode, s.scene)
            }),
            image: plan
                .map(|p| p.thumbnail.clone())
                .filter(|name| thumbnail_name(name)),
            root,
            world_id,
            opened,
            pinned: false,
            archived: false,
        }
    }

    pub fn available(&self) -> bool {
        canonical(&self.root).ok().as_ref() == Some(&self.root)
            && binding(&self.root).is_ok_and(|b| b.world_id == self.world_id)
            && crate::project::identity::load(&self.root)
                .is_ok_and(|id| self.project_id.is_none() || self.project_id == id)
    }
}

pub(super) fn clock() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub(crate) fn profile_override() -> Option<PathBuf> {
    ["ANIMATIC_STUDIO_PROFILE", "GEONEXIS_PROFILE"]
        .into_iter()
        .filter_map(env::var_os)
        .map(PathBuf::from)
        .find(|path| path.is_absolute())
}

pub(crate) fn profile() -> Option<PathBuf> {
    profile_override().or_else(|| {
        for (key, current, legacy) in [
            ("LOCALAPPDATA", "Animatic Studio", "Geonexis"),
            ("XDG_STATE_HOME", "animatic-studio", "geonexis"),
            (
                "HOME",
                ".local/state/animatic-studio",
                ".local/state/geonexis",
            ),
        ] {
            let Some(parent) = env::var_os(key)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
            else {
                continue;
            };
            let current = parent.join(current);
            let legacy = parent.join(legacy);
            return Some(if !current.exists() && legacy.is_dir() {
                legacy
            } else {
                current
            });
        }
        None
    })
}

fn invalid() -> io::Error {
    io::Error::other("Fichier de bibliothèque non valide.")
}

fn digest(id: &str) -> bool {
    id.len() == 64
        && id
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

pub(super) fn thumbnail_name(name: &str) -> bool {
    name.strip_suffix(".png").is_some_and(digest)
}

pub(super) fn canonical_file(path: &Path) -> io::Result<()> {
    if path.symlink_metadata()?.is_file() && canonical(path).ok().as_deref() == Some(path) {
        Ok(())
    } else {
        Err(invalid())
    }
}

pub(super) fn read_bytes(path: &Path, max: u64) -> io::Result<Vec<u8>> {
    canonical_file(path)?;
    let mut data = Vec::new();
    File::open(path)?.take(max + 1).read_to_end(&mut data)?;
    if data.len() as u64 > max {
        return Err(invalid());
    }
    Ok(data)
}

pub(in crate::studio) fn read_json<T: DeserializeOwned>(path: &Path, max: u64) -> io::Result<T> {
    serde_json::from_slice(&read_bytes(path, max)?).map_err(|_| invalid())
}

pub(super) fn binding(root: &Path) -> io::Result<Binding> {
    read_json(&root.join("geonexis.json"), 64 * 1024)
}

#[derive(Default, Deserialize, Serialize)]
pub(super) struct Catalog {
    pub entries: Vec<Entry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_demos: Vec<PathBuf>,
}

impl Catalog {
    pub fn register(&mut self, fallback: Entry, relocated: Option<&Entry>, opened: bool) -> bool {
        let at_path = self.entries.iter().find(|e| e.root == fallback.root);
        if let Some(old) = relocated {
            if at_path.is_some()
                || !self.entries.contains(old)
                || !matches!(old.root.try_exists(), Ok(false))
                || !old.matches_move(&fallback)
            {
                return false;
            }
        } else if at_path.is_some_and(|e| {
            e.world_id != fallback.world_id
                || (e.project_id.is_some() && e.project_id != fallback.project_id)
        }) || self.entries.iter().any(|e| {
            e.root != fallback.root && e.project_id.is_some() && e.project_id == fallback.project_id
        }) {
            return false;
        }
        let previous = relocated.or(at_path);
        if !opened && previous.is_none() {
            return true;
        }
        let mut entry = fallback;
        if let Some(previous) = previous {
            entry.archived = previous.archived;
            entry.pinned = previous.pinned;
            entry.title.clone_from(&previous.title);
        }
        if let Some(old) = relocated {
            self.entries.retain(|e| e.root != old.root);
        }
        self.upsert(entry);
        true
    }
    pub fn read(profile: &Path) -> io::Result<Self> {
        let path = match profile.join(NAME).symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => profile.join("projects-v1.json"),
            _ => profile.join(NAME),
        };
        let catalogue: Self = match read_json(&path, MAX_RECORD) {
            Ok(book) => book,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error),
        };
        if catalogue.entries.len() > MAX_ENTRIES
            || catalogue.hidden_demos.len() > MAX_ENTRIES
            || catalogue.hidden_demos.iter().any(|p| !p.is_absolute())
            || catalogue.entries.iter().any(|e| {
                !e.root.is_absolute()
                    || e.title.len() > 1024
                    || e.subtitle.len() > 1024
                    || !digest(&e.world_id)
                    || e.project_id.as_deref().is_some_and(|id| !digest(id))
                    || e.image.as_deref().is_some_and(|s| !thumbnail_name(s))
            })
        {
            return Err(invalid());
        }
        Ok(catalogue)
    }

    pub fn edit(profile: &Path, update: impl FnOnce(&mut Self)) -> io::Result<Self> {
        edit_profile(profile, NAME, "projects-v1.lock", Self::read, |book| {
            update(book);
            Ok(())
        })
    }
}

pub(in crate::studio) fn edit_profile<T: Serialize>(
    profile: &Path,
    name: &str,
    lock_name: &str,
    read: impl FnOnce(&Path) -> io::Result<T>,
    update: impl FnOnce(&mut T) -> io::Result<()>,
) -> io::Result<T> {
    fs::create_dir_all(profile)?;
    let root = canonical(profile).map_err(|_| invalid())?;
    if root != profile || !root.is_dir() {
        return Err(invalid());
    }
    let lock_path = root.join(lock_name);
    let lock = match File::create_new(&lock_path) {
        Ok(f) => f,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            canonical_file(&lock_path)?;
            File::options().read(true).write(true).open(&lock_path)?
        }
        Err(error) => return Err(error),
    };
    lock.try_lock()
        .map_err(|_| io::Error::other("Bibliothèque utilisée par une autre fenêtre."))?;

    let mut book = read(&root)?;
    update(&mut book)?;
    let data = serde_json::to_vec(&book).map_err(|_| invalid())?;
    if data.len() as u64 > MAX_RECORD {
        return Err(invalid());
    }

    let tick = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temp = root.join(format!(".{name}-{}-{tick}.tmp", std::process::id()));
    let mut file = File::create_new(&temp)?;
    let result = file.write_all(&data).and_then(|_| file.sync_all());
    drop(file);
    if let Err(error) = result.and_then(|_| fs::rename(&temp, root.join(name))) {
        let _ = fs::remove_file(temp);
        return Err(error);
    }
    Ok(book)
}

impl Catalog {
    pub fn forget(&mut self, entry: &Entry, demo: bool) {
        self.entries.retain(|e| e.root != entry.root);
        if demo && !self.hidden_demos.contains(&entry.root) {
            self.hidden_demos.push(entry.root.clone());
            if self.hidden_demos.len() > MAX_ENTRIES {
                self.hidden_demos.remove(0);
            }
        }
    }

    pub fn upsert(&mut self, entry: Entry) {
        self.hidden_demos.retain(|p| p != &entry.root);
        if let Some(old) = self.entries.iter_mut().find(|e| e.root == entry.root) {
            *old = entry;
        } else {
            self.entries.push(entry);
        }
        if self.entries.len() > MAX_ENTRIES {
            let discard = self
                .entries
                .iter()
                .enumerate()
                .min_by_key(|(_, entry)| (entry.pinned, entry.opened))
                .map(|(index, _)| index)
                .expect("catalogue is nonempty");
            self.entries.remove(discard);
        }
    }
}

pub(super) fn demos() -> Vec<Entry> {
    let Some(exe) = env::current_exe().ok().and_then(|p| canonical(&p).ok()) else {
        return Vec::new();
    };
    let Some(repo) = exe.ancestors().skip(1).take(7).find(|path| {
        path.join("native/Cargo.toml").is_file() && path.join("build-windows.ps1").is_file()
    }) else {
        return Vec::new();
    };
    [
        ("Vallee", "Vallée"),
        ("Terrain", "Terrain"),
        ("Projet", "Raccord"),
    ]
    .into_iter()
    .filter_map(|(folder, title)| {
        let root = [
            "2.0.0-beta",
            "1.9.4",
            "1.9.3",
            "1.9.2",
            "1.9.1",
            "1.9.0",
            "1.8.5",
            "1.8.4",
            "1.8.3",
            "1.8.2",
            "1.8.1",
            "1.8.0",
            "1.7.0",
            "1.6.0",
            "1.5.3",
            "1.5.2",
            "1.5.1",
            "1.4.6",
            "1.4.5",
            "1.4.4",
            "1.4.3",
            "1.4.2",
            "1.4.1",
            "1.4",
            "1.3",
            "1.2",
            "1.1",
        ]
        .iter()
        .map(|v| repo.join(format!("examples/Studio-{v}")).join(folder))
        .find(|path| path.is_dir())?;
        let root = canonical(&root).ok().filter(|resolved| *resolved == root)?;
        let info = binding(&root).ok()?;
        if !digest(&info.world_id) {
            return None;
        }
        let state = read_json(&root.join("locations.json"), MAX_RECORD).ok()?;
        let mut entry = Entry::from_state(root, info.world_id, &state, 0);
        entry.title = title.into();
        Some(entry)
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_thumbnail_traversal_and_arbitrary_file_names() {
        let name = "a".repeat(64);
        assert!(thumbnail_name(&format!("{name}.png")));
        assert!(!thumbnail_name("../outside.png"));
        assert!(!thumbnail_name(&format!("{name}/cover.png")));
        assert!(!thumbnail_name(&format!("{name}.png:local")));
    }

    #[test]
    fn same_world_different_productions_and_relocation_conflicts() {
        let root =
            env::temp_dir().join(format!("gx-nonexistent-{}-{}", std::process::id(), clock()));
        let mut book = Catalog::default();
        let original = Entry {
            root: root.join("first"),
            title: "Plan A".into(),
            subtitle: String::new(),
            world_id: "a".repeat(64),
            project_id: Some("1".repeat(64)),
            image: None,
            opened: 3,
            pinned: true,
            archived: false,
        };
        let other = Entry {
            root: root.join("second"),
            project_id: Some("2".repeat(64)),
            ..original.clone()
        };
        let moved = Entry {
            root: root.join("moved"),
            title: "Folder".into(),
            pinned: false,
            archived: false,
            ..original.clone()
        };
        let legacy = Entry {
            project_id: None,
            ..moved.clone()
        };
        assert!(book.register(original.clone(), None, true));
        assert!(book.register(other.clone(), None, true));
        assert!(!book.register(moved.clone(), None, true));
        assert!(!book.register(legacy, Some(&original), true));
        assert!(!book.register(moved.clone(), Some(&other), true));
        let stale = Entry {
            title: "Obsolete".into(),
            ..original.clone()
        };
        assert!(!book.register(moved.clone(), Some(&stale), true));
        assert!(book.register(moved.clone(), Some(&original), true));
        assert_eq!(book.entries.len(), 2);
        let card = book.entries.iter().find(|e| e.root == moved.root).unwrap();
        assert_eq!(card.title, "Plan A");
        assert!(card.pinned);
        assert!(book.entries.contains(&other));
    }

    #[test]
    fn profile_merge_keeps_pins_and_recent_replacement() {
        let temp = env::temp_dir().join(format!("gx-home-{}-{}", std::process::id(), clock()));
        let parent = canonical(temp.parent().unwrap()).unwrap();
        let root = parent.join(temp.file_name().unwrap());
        let entry = |name, opened, pinned| Entry {
            root: root.join(name),
            title: "Test".into(),
            subtitle: String::new(),
            world_id: "a".repeat(64),
            project_id: None,
            image: None,
            opened,
            pinned,
            archived: false,
        };
        Catalog::edit(&root, |book| book.upsert(entry("base", 10, true))).unwrap();
        let legacy = root.join("projects-v1.json");
        fs::rename(root.join(NAME), &legacy).unwrap();
        let before = fs::read(&legacy).unwrap();
        Catalog::edit(&root, |book| book.upsert(entry("new", 20, false))).unwrap();
        Catalog::edit(&root, |book| book.upsert(entry("new", 30, true))).unwrap();
        let book = Catalog::read(&root).unwrap();
        assert_eq!(book.entries.len(), 2);
        assert!(book.entries.iter().all(|e| e.pinned));
        assert_eq!(book.entries[1].opened, 30);
        assert!(!book.entries[1].available());
        assert_eq!(fs::read(&legacy).unwrap(), before);
        fs::remove_file(legacy).unwrap();
        fs::remove_file(root.join(NAME)).unwrap();
        fs::remove_file(root.join("projects-v1.lock")).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
