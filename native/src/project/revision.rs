//! Content-based source and resource revisions. No absolute paths in public IDs.
use super::{Bounds, Frame, Project, R, canonical, io};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

pub(super) fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn ordinary(path: &Path) -> R<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() && canonical(path)? == path => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        _ => Err("Entrée de monde redirigée ou inaccessible.".into()),
    }
}
fn files(region: &Path, b: [i32; 4]) -> R<Vec<PathBuf>> {
    let [x, z, r, s] = crate::scout::adjacent(b, "same", 0)?;
    if r - x >= 20 || s - z >= 20 {
        return Err("Le repérage est limité à 20 × 20 chunks.".into());
    }
    let mut list = Vec::new();
    for i in x.div_euclid(32)..=r.div_euclid(32) {
        for j in z.div_euclid(32)..=s.div_euclid(32) {
            let p = region.join(format!("r.{i}.{j}.mca"));
            if ordinary(&p)? {
                list.push(p)
            }
        }
    }
    for i in x..=r {
        for j in z..=s {
            let p = region.join(format!("c.{i}.{j}.mcc"));
            if ordinary(&p)? {
                list.push(p)
            }
        }
    }
    Ok(list)
}
pub(super) fn safe_chunks(region: &Path, b: Bounds) -> R<()> {
    files(region, b).map(drop)
}

struct Budget {
    left: u64,
    n: usize,
}
impl Budget {
    fn collect(&mut self, path: &Path, depth: u32, out: &mut Vec<PathBuf>) -> R<()> {
        if self.n == 0 || depth > 32 || canonical(path)? != path {
            return Err("Arborescence de pack hors limites ou redirigée.".into());
        }
        self.n -= 1;
        let m = fs::symlink_metadata(path).map_err(io)?;
        if m.is_file() {
            out.push(path.into())
        } else if m.is_dir() {
            for entry in fs::read_dir(path).map_err(io)? {
                self.collect(&entry.map_err(io)?.path(), depth + 1, out)?
            }
        } else {
            return Err("Fichier de pack non pris en charge.".into());
        }
        Ok(())
    }
    fn fingerprint(&mut self, root: &Path, mut files: Vec<PathBuf>) -> R<String> {
        let mut h = Sha256::new();
        let mut buf = vec![0u8; 128 * 1024];
        files.sort();
        for p in files {
            let rel = p
                .strip_prefix(root)
                .map_err(|_| "Fichier externe.")?
                .as_os_str()
                .as_encoded_bytes();
            h.update((rel.len() as u64).to_le_bytes());
            h.update(rel);
            let mut f = File::open(&p).map_err(io)?;
            let len = f.metadata().map_err(io)?.len();
            self.left = self
                .left
                .checked_sub(len)
                .ok_or("Sources au-delà de 4 Gio par plan.")?;
            h.update(len.to_le_bytes());
            let mut count = 0u64;
            loop {
                let n = f.read(&mut buf).map_err(io)?;
                if n == 0 {
                    break;
                }
                count += n as u64;
                if count > len {
                    return Err("Fichier modifié pendant la lecture.".into());
                }
                h.update(&buf[..n]);
            }
            if count != len {
                return Err("Fichier incomplet.".into());
            }
        }
        Ok(format!("{:x}", h.finalize()))
    }
    fn pack(&mut self, p: &Path) -> R<String> {
        let mut list = Vec::new();
        self.collect(p, 0, &mut list)?;
        self.fingerprint(p, list)
    }
}
pub(super) fn inputs(p: &Project, frame: &Frame) -> R<(String, Option<String>, Vec<String>)> {
    let region = p.region(&frame.dimension)?;
    let root = region.parent().ok_or("Dimension absente.")?;
    let mut list = files(region, frame.bounds())?;
    let entities = root.join("entities");
    if !frame.preset.entity_types.is_empty() && entities.try_exists().map_err(io)? {
        if canonical(&entities)? != entities {
            return Err("Dossier d’entités redirigé.".into());
        }
        list.extend(files(&entities, frame.bounds())?);
    }
    let mut budget = Budget {
        left: 4 << 30,
        n: 100000,
    };
    let source = budget.fingerprint(root, list)?;
    let client = p
        .binding
        .assets
        .as_deref()
        .map(|path| budget.pack(path))
        .transpose()?;
    let packs = p
        .binding
        .packs
        .iter()
        .map(|path| budget.pack(path))
        .collect::<R<_>>()?;
    Ok((source, client, packs))
}
