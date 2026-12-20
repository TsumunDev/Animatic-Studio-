//! One private journal per request and resolved grid. Old visibility-only
//! journals use a different namespace and are never opened or deleted.
use super::{Grid, Result};
use std::{
    collections::hash_map::DefaultHasher,
    ffi::OsString,
    fs::{self, File, OpenOptions},
    hash::{Hash, Hasher},
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub(super) struct Journal {
    pub(super) root: PathBuf,
    key: String,
    pub(super) reused: usize,
    _lock: File,
}

impl Journal {
    pub fn open(
        root: &Path,
        args: &[OsString],
        grid: &Grid,
        palette: u64,
        context: &str,
    ) -> Result<Self> {
        if context.len() != 64 || !context.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("Identité de reprise incorrecte".into());
        }
        let root = root.canonicalize()?;
        let source = Path::new(&args[1]).canonicalize()?;
        if root.starts_with(source)
            || root.ancestors().any(|d| {
                d.join("level.dat").exists()
                    || d.file_name().and_then(|n| n.to_str()).is_some_and(|s| {
                        ["region", "poi", "entities"]
                            .iter()
                            .any(|v| s.eq_ignore_ascii_case(v))
                    })
            })
        {
            return Err("Dossier de reprise dans une sauvegarde".into());
        }
        let mut h = DefaultHasher::new();
        args.hash(&mut h);
        grid.climate.hash(&mut h);
        grid.states.hash(&mut h);
        grid.data.hash(&mut h);
        palette.hash(&mut h);
        let key = format!("gx2-{context}-{:016x}", h.finish());
        let root = root.join(&key);
        match fs::create_dir(&root) {
            Ok(()) => (),
            Err(e)
                if e.kind() == std::io::ErrorKind::AlreadyExists
                    && root.canonicalize()? == root
                    && root.is_dir() => {}
            Err(e) => return Err(e.into()),
        }
        let path = root.join("owner");
        let lock = match OpenOptions::new().create_new(true).write(true).open(&path) {
            Ok(mut file) => {
                file.write_all(key.as_bytes())?;
                file
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::AlreadyExists
                    && path.canonicalize()? == path
                    && path.is_file() =>
            {
                let mut file = File::open(&path)?;
                let mut buf = Vec::new();
                (&mut file).take(100).read_to_end(&mut buf)?;
                if buf != key.as_bytes() {
                    return Err("Reprise inconnue".into());
                }
                file
            }
            Err(e) => return Err(e.into()),
        };
        lock.try_lock()
            .map_err(|_| "Un autre export utilise cette reprise.")?;
        Ok(Self {
            root,
            key,
            reused: 0,
            _lock: lock,
        })
    }
    pub(super) fn checksum(&self, x: i32, z: i32) -> u32 {
        crc32fast::hash(format!("{}-{x}-{z}", self.key).as_bytes())
    }
    pub fn report(&self) {
        eprintln!("GX_RESUME {} {}", self.key, self.reused);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::compact::section::Section;
    #[test]
    fn replay_depends_on_grid_palette_and_request() {
        let temp = std::env::temp_dir().join(format!(
            "gx-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&temp).unwrap();
        let args = [
            OsString::from("compact"),
            std::env::current_dir().unwrap().into_os_string(),
        ];
        let ctx = "a".repeat(64);
        let mut g = Grid::default();
        let p = [0; 3];
        g.data.insert(p, Section::Single(1));
        let open = |grid: &Grid, stamp, ctx: &str| Journal::open(&temp, &args, grid, stamp, ctx);
        let journal = open(&g, 1, &ctx).unwrap();
        assert!(open(&g, 1, &ctx).is_err());
        let mut bytes = Vec::new();
        let mut capture =
            super::super::replay::Capture::new(&mut bytes, Some(&journal), 1, 1).unwrap();
        capture.write_all(b"P 0 0 0 1\n").unwrap();
        capture.write_all(&[0; 16]).unwrap();
        let mut stats = super::super::Stats {
            instances: 1,
            ..Default::default()
        };
        capture.finish(&stats).unwrap();
        drop(journal);
        let mut again = open(&g, 1, &ctx).unwrap();
        let mut replayed = Vec::new();
        assert!(
            super::super::replay::restore(&mut again, 1, 1, &mut stats, &mut replayed).unwrap()
        );
        assert_eq!(bytes, replayed);
        assert_ne!(again.key, open(&g, 2, &ctx).unwrap().key);
        assert_ne!(again.key, open(&g, 1, &"b".repeat(64)).unwrap().key);
        fs::write(again.root.join("1_1.mesh"), b"corrupt journal").unwrap();
        assert!(
            super::super::replay::restore(&mut again, 1, 1, &mut stats, &mut replayed).is_err()
        );
        g.data.insert([1, 0, 0], Section::Single(2));
        assert_ne!(again.key, open(&g, 1, &ctx).unwrap().key);
        drop(again);
        fs::remove_dir_all(&temp).unwrap();
    }
}
