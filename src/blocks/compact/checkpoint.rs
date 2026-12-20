//! Optional visibility journal. Never restore Blender objects, executable code,
//! model indices or arbitrary geometry. Resolve every cell in the live grid.
use super::{section::Section, Grid, Pos, Result};
use std::{
    collections::hash_map::DefaultHasher,
    ffi::OsString,
    fs::{self, File, OpenOptions},
    hash::{Hash, Hasher},
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub(super) const LIMIT: usize = 4_000_000;
pub(super) struct Journal {
    root: PathBuf,
    key: String,
    reused: usize,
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
        grid.states.hash(&mut h);
        grid.data.hash(&mut h);
        palette.hash(&mut h);
        let key = format!("gx1-{context}-{:016x}", h.finish());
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
    fn path(&self, x: i32, z: i32) -> PathBuf {
        self.root.join(format!("{x}_{z}.cells"))
    }
    pub fn read(&mut self, x: i32, z: i32, parts: &[(Pos, &Section)]) -> Result<Option<Vec<u32>>> {
        let path = self.path(x, z);
        match fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Ok(m)
                if m.is_file()
                    && m.len() <= (LIMIT * 4 + 4) as u64
                    && path.canonicalize()? == path => {}
            _ => return Err("Point de reprise invalide. Choisis un dossier neuf.".into()),
        }
        let mut data = Vec::new();
        File::open(&path)?
            .take((LIMIT * 4 + 5) as u64)
            .read_to_end(&mut data)?;
        let entries = decode(&data, parts, self.checksum(x, z))?;
        self.reused += 1;
        Ok(Some(entries))
    }
    fn checksum(&self, x: i32, z: i32) -> u32 {
        crc32fast::hash(format!("{}-{x}-{z}", self.key).as_bytes())
    }
    pub fn save(&self, x: i32, z: i32, cells: &[u32]) -> Result<()> {
        if cells.len() > LIMIT {
            return Ok(());
        }
        let path = self.path(x, z);
        let part = path.with_extension(format!("{}.part", std::process::id()));
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&part)?;
        let mut buf = Vec::with_capacity(cells.len() * 4 + 4);
        for id in cells {
            buf.extend_from_slice(&id.to_le_bytes());
        }
        buf.extend_from_slice(&(crc32fast::hash(&buf) ^ self.checksum(x, z)).to_le_bytes());
        f.write_all(&buf)?;
        f.sync_data()?;
        drop(f);
        // Same directory, exclusive writer lock. Do not replace an existing file.
        fs::hard_link(&part, &path)?;
        fs::remove_file(part)?;
        Ok(())
    }
    pub fn report(&self) {
        eprintln!("GX_RESUME {} {}", self.key, self.reused);
    }
}

fn decode(data: &[u8], parts: &[(Pos, &Section)], salt: u32) -> Result<Vec<u32>> {
    let bad = "Reprise endommagée. Choisis un dossier de travail neuf.";
    let (body, check) = data
        .split_at_checked(data.len().checked_sub(4).ok_or(bad)?)
        .ok_or(bad)?;
    if body.len() > 4 * LIMIT
        || !body.len().is_multiple_of(4)
        || (crc32fast::hash(body) ^ salt).to_le_bytes() != check
    {
        return Err(bad.into());
    }
    let mut list = Vec::with_capacity(body.len() / 4);
    for chunk in body.as_chunks::<4>().0 {
        let value = u32::from_le_bytes(*chunk);
        let (_, part) = parts.get((value >> 18) as usize).ok_or(bad)?;
        let id = part[((value >> 6) & 4095) as usize];
        if id == 0
            || id >= super::SEALED
            || list
                .last()
                .is_some_and(|prev: &u32| *prev >> 6 >= value >> 6)
        {
            return Err(bad.into());
        }
        list.push(value);
    }
    Ok(list)
}

pub(super) fn encode(section: usize, cell: usize, mask: u8) -> u32 {
    // At most 8*8 chunks, each spanning at most 256 sections.
    ((section as u32) << 18) | ((cell as u32) << 6) | u32::from(mask)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visibility_depends_on_grid_palette_and_request() {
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
        let cell = encode(0, 14, 0);
        journal.save(1, 1, &[cell]).unwrap();
        drop(journal);
        let parts = [(p, &g.data[&p])];
        let mut again = open(&g, 1, &ctx).unwrap();
        assert_eq!(again.read(1, 1, &parts).unwrap(), Some(vec![cell]));
        assert!(open(&g, 2, &ctx)
            .unwrap()
            .read(1, 1, &parts)
            .unwrap()
            .is_none());
        assert!(open(&g, 1, &"b".repeat(64))
            .unwrap()
            .read(1, 1, &parts)
            .unwrap()
            .is_none());
        g.data.insert([1, 0, 0], Section::Single(2));
        assert_ne!(again.key, open(&g, 1, &ctx).unwrap().key);
        drop(again);
        fs::remove_dir_all(&temp).unwrap();
    }
    #[test]
    fn bounded_visibility_records() {
        assert_eq!(encode(16383, 4095, 63), u32::MAX);
        let parts = [([0; 3], &Section::Single(1))];
        let mut bytes = encode(0, 42, 63).to_le_bytes().to_vec();
        bytes.extend_from_slice(&crc32fast::hash(&bytes).to_le_bytes());
        assert_eq!(decode(&bytes, &parts, 0).unwrap(), [encode(0, 42, 63)]);
        assert!(decode(&bytes, &[], 0).is_err());
        assert!(decode(&bytes, &[([0; 3], &Section::Single(0))], 0).is_err());
        assert!(decode(&bytes, &parts, 1).is_err());
        bytes[0] ^= 1;
        assert!(decode(&bytes, &parts, 0).is_err());
        assert!(decode(&[], &parts, 0).is_err());
    }
}
