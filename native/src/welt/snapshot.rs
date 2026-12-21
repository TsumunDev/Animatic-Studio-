use super::paths::plain_file;
use crate::backend::{CHUNK_MAX, CHUNK_MIN};
use animatic_studio_engine::inventory::real_dir;
use animatic_studio_engine::world::{probe_level_map, probe_level_worldpainter, read_chunk};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

const TILE_EDGE: i32 = 8;
const MAX_TILES: i32 = 16;
const DATA_VERSIONS: [i32; 4] = [4671, 4786, 5023, 5136];

#[derive(Clone, Copy)]
pub(super) struct Selection {
    pub crop: [i32; 4],
    pub tiles: [i32; 4],
    chunks: [i32; 4],
}

impl Selection {
    pub(super) fn new(crop: [i32; 4], margin: bool) -> Result<Self, String> {
        let [x0, z0, x1, z1] = crop;
        if x0 > x1 || z0 > z1 || crop.iter().any(|v| !(CHUNK_MIN..=CHUNK_MAX).contains(v)) {
            return Err("Sélection de chunks invalide.".into());
        }
        let pad = i32::from(margin);
        let [x0, z0, x1, z1] = crop.map(|v| v.div_euclid(TILE_EDGE));
        let tiles = [x0 - pad, z0 - pad, x1 + pad, z1 + pad];
        let [x0, z0, x1, z1] = tiles;
        if i64::from(x1 - x0 + 1) * i64::from(z1 - z0 + 1) > i64::from(MAX_TILES) {
            return Err(format!(
                "Sélection limitée à {MAX_TILES} tuiles Welt, marge comprise."
            ));
        }
        let chunks = [
            x0 * TILE_EDGE,
            z0 * TILE_EDGE,
            (x1 + 1) * TILE_EDGE - 1,
            (z1 + 1) * TILE_EDGE - 1,
        ];
        if chunks.iter().any(|v| !(CHUNK_MIN..=CHUNK_MAX).contains(v)) {
            return Err("Une tuile Welt franchit les limites Minecraft.".into());
        }
        Ok(Self {
            crop,
            tiles,
            chunks,
        })
    }
}

fn only_child(dir: &Path) -> Result<PathBuf, String> {
    if !real_dir(dir) {
        return Err("Dossier d’export absent ou redirigé.".into());
    }
    let mut entries = fs::read_dir(dir).map_err(|e| e.to_string())?;
    let child = entries.next().transpose().map_err(|e| e.to_string())?;
    match (child, entries.next()) {
        (Some(child), None) if real_dir(&child.path()) => Ok(child.path()),
        _ => Err("Le dossier doit contenir exactement un dossier de monde complet.".into()),
    }
}

fn present(p: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(p) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

fn overworld(root: &Path) -> Result<PathBuf, String> {
    let legacy = root.join("region");
    let dimensions = root.join("dimensions");
    if present(&root.join("DIM-1"))? || present(&root.join("DIM1"))? {
        return Err("Le snapshot doit contenir la surface (Overworld) seule.".into());
    }
    let region = if present(&dimensions)? {
        let minecraft = only_child(&dimensions)?;
        let overworld = only_child(&minecraft)?;
        if !minecraft.ends_with("minecraft")
            || !overworld.ends_with("overworld")
            || present(&legacy)?
        {
            return Err("Le snapshot doit contenir la surface (Overworld) seule.".into());
        }
        overworld.join("region")
    } else {
        legacy
    };
    if !real_dir(&region) {
        return Err("Dossier Anvil region absent ou redirigé.".into());
    }
    Ok(region)
}

fn fingerprint(path: &Path) -> io::Result<(u64, SystemTime)> {
    let metadata = plain_file(path)?;
    Ok((metadata.len(), metadata.modified()?))
}

fn check_region(path: &Path, rx: i32, rz: i32, [x0, z0, x1, z1]: [i32; 4]) -> Result<(), String> {
    let mut locations = [0; 4096];
    File::open(path)
        .and_then(|mut f| f.read_exact(&mut locations))
        .map_err(|e| format!("En-tête Anvil illisible ({e})."))?;
    for (slot, location) in locations.as_chunks::<4>().0.iter().enumerate() {
        if *location == [0; 4] {
            continue;
        }
        let x = rx * 32 + slot as i32 % 32;
        let z = rz * 32 + slot as i32 / 32;
        if !(x0..=x1).contains(&x) || !(z0..=z1).contains(&z) {
            return Err(format!("Chunk ({x}, {z}) hors tuiles prévues."));
        }
    }
    Ok(())
}

type Fingerprints = BTreeMap<PathBuf, (u64, SystemTime)>;

fn inspect_files(region: &Path, level: &Path, chunks: [i32; 4]) -> Result<Fingerprints, String> {
    let [x0, z0, x1, z1] = chunks;
    let mut regions = BTreeMap::new();
    let mut external = BTreeSet::new();
    for rz in z0.div_euclid(32)..=z1.div_euclid(32) {
        for rx in x0.div_euclid(32)..=x1.div_euclid(32) {
            regions.insert(format!("r.{rx}.{rz}.mca"), (rx, rz));
        }
    }
    for z in z0..=z1 {
        for x in x0..=x1 {
            external.insert(format!("c.{x}.{z}.mcc"));
        }
    }
    let mut stats = BTreeMap::from([(
        level.to_owned(),
        fingerprint(level).map_err(|e| format!("level.dat inaccessible ({e})."))?,
    )]);
    for (index, entry) in fs::read_dir(region).map_err(|e| e.to_string())?.enumerate() {
        if index >= regions.len() + external.len() {
            return Err("Trop de fichiers pour la surface attendue.".into());
        }
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        let name = name.to_str().ok_or("Nom de fichier Anvil invalide.")?;
        let path = entry.path();
        let stat = fingerprint(&path).map_err(|e| format!("{name} inaccessible ({e})."))?;
        if let Some(&(rx, rz)) = regions.get(name) {
            check_region(&path, rx, rz, chunks)?;
        } else if !external.contains(name) {
            return Err(format!("Fichier Anvil inattendu : {name}."));
        }
        stats.insert(path, stat);
    }
    Ok(stats)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Versions {
    pub level: i32,
    pub chunks: i32,
}

pub(super) fn validate(
    stage: &Path,
    selection: Selection,
    cancel: &AtomicBool,
) -> Result<(PathBuf, Versions), String> {
    if fs::canonicalize(stage).map_err(|e| e.to_string())? != stage {
        return Err("Le dossier d’export a été déplacé ou redirigé.".into());
    }
    let root = only_child(stage)?;
    let region = overworld(&root)?;
    let level = root.join("level.dat");
    let before = inspect_files(&region, &level, selection.chunks)?;
    let version = probe_level_map(&root)
        .and_then(|map| map.data_version)
        .ok_or("DataVersion absente ou level.dat illisible.")?;
    if !DATA_VERSIONS.contains(&version) {
        return Err(format!(
            "DataVersion Java {version} hors des versions du pont Welt."
        ));
    }
    // The pinned WorldPainter exporter labels level.dat with 26.1 but encodes its chunks as 1.18.
    let welt_26_1 = version == 4786 && probe_level_worldpainter(&root);
    let mut payload_version = None;
    let [x0, z0, x1, z1] = selection.chunks;
    for z in z0..=z1 {
        for x in x0..=x1 {
            if cancel.load(Ordering::Relaxed) {
                return Err("Vérification annulée.".into());
            }
            let chunk = read_chunk(&region, x, z)
                .map_err(|e| format!("Chunk ({x}, {z}) illisible ({e})."))?
                .ok_or_else(|| format!("Chunk ({x}, {z}) manquant."))?;
            let native = chunk
                .data_version
                .filter(|&v| v == version || welt_26_1 && v == 2860)
                .filter(|&v| payload_version.is_none_or(|prior| prior == v))
                .ok_or_else(|| format!("DataVersion incohérente au chunk ({x}, {z})."))?;
            payload_version = Some(native);
        }
    }
    if only_child(stage)? != root
        || overworld(&root)? != region
        || inspect_files(&region, &level, selection.chunks)? != before
    {
        return Err("Le snapshot a changé pendant la vérification.".into());
    }
    Ok((
        root,
        Versions {
            level: version,
            chunks: payload_version.ok_or("Snapshot vide.")?,
        },
    ))
}

#[cfg(test)]
mod tests;
