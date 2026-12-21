//! Inventory the Java Anvil location tables without reading chunk payloads.
use std::collections::BTreeMap;
use std::error::Error;
use std::ffi::OsString;
use std::fs::{self, DirEntry, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const REGION_LIST_LIMIT: usize = 4096;
const MAX_DIMENSION_DEPTH: u8 = 64;
const HEADER: usize = 4096;
const REGION_PREFIX: &str = "minecraft:";
const LEGACY_DIMS: [(&str, &str); 2] = [
    ("DIM-1", "minecraft:the_nether"),
    ("DIM1", "minecraft:the_end"),
];

fn resource_part(s: &str) -> bool {
    !s.is_empty()
        && s.bytes().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'_' | b'.')
        })
}

/// Walk only actual directories below the selected input. A user can still
/// explicitly select an alternate drive, junction or linked world as input.
pub fn real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| {
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            m.is_dir() && m.file_attributes() & 0x400 == 0
        }
        #[cfg(not(windows))]
        {
            m.is_dir()
        }
    })
}
fn child_dir(entry: &DirEntry) -> io::Result<bool> {
    Ok(entry.file_type()?.is_dir() && real_dir(&entry.path()))
}
fn dimension_id(path: &Path) -> Option<String> {
    let parts: Vec<_> = path.iter().map(|s| s.to_str()).collect();
    if let Some(i) = parts
        .iter()
        .rposition(|s| *s == Some("dimensions"))
        .filter(|i| parts.len() >= i + 3)
    {
        let suite: Vec<_> = parts[i + 1..].iter().copied().collect::<Option<_>>()?;
        if suite.iter().all(|s| resource_part(s)) {
            return Some(format!("{}:{}", suite[0], suite[1..].join("/")));
        }
    }
    let leaf = path.file_name()?.to_str()?;
    LEGACY_DIMS
        .iter()
        .find(|(folder, _)| *folder == leaf)
        .map(|(_, id)| id.to_string())
}

fn modern_dimension_paths(
    directory: &Path,
    namespace: &str,
    name: &str,
    depth: u8,
    out: &mut BTreeMap<String, PathBuf>,
) -> io::Result<()> {
    if depth > MAX_DIMENSION_DEPTH {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "dimension path exceeds depth limit",
        ));
    }
    let region_dir = directory.join("region");
    let found = !name.is_empty() && real_dir(&region_dir);
    if found {
        out.insert(format!("{namespace}:{name}"), region_dir);
    }
    for item in fs::read_dir(directory)? {
        let item = item?;
        let filename = item.file_name();
        let Some(part) = filename.to_str().filter(|s| resource_part(s)) else {
            continue;
        };
        if found && matches!(part, "region" | "poi" | "entities" | "data") {
            continue;
        }
        if child_dir(&item)? {
            let nested = if name.is_empty() {
                part.to_owned()
            } else {
                format!("{name}/{part}")
            };
            modern_dimension_paths(&item.path(), namespace, &nested, depth + 1, out)?;
        }
    }
    Ok(())
}

pub(crate) fn region_coords(path: &Path) -> Option<(i32, i32)> {
    let path = path.file_name()?.to_str()?;
    let (a, b) = path
        .strip_prefix("r.")?
        .strip_suffix(".mca")?
        .split_once('.')?;
    let x = a.parse::<i32>().ok()?;
    let z = b.parse::<i32>().ok()?;
    if format!("r.{x}.{z}.mca") != path
        || x.checked_mul(32).is_none()
        || z.checked_mul(32).is_none()
    {
        return None;
    }
    Some((x, z))
}

fn source_paths(input: &Path) -> Result<BTreeMap<String, PathBuf>> {
    let path = std::path::absolute(input)?;
    if !path.is_dir() {
        return Err(format!(
            "{}: expected a Java world, dimension or region folder",
            path.display()
        )
        .into());
    }
    let mut out = BTreeMap::new();
    if path.file_name().and_then(|s| s.to_str()) == Some("region") {
        let id = path
            .parent()
            .and_then(|p| {
                dimension_id(p).or_else(|| {
                    p.join("level.dat")
                        .is_file()
                        .then(|| format!("{REGION_PREFIX}overworld"))
                })
            })
            .unwrap_or_else(|| "custom:region".to_string());
        out.insert(id, path);
        return Ok(out);
    }
    let dimensions = path.join("dimensions");
    if real_dir(&dimensions) {
        for entry in fs::read_dir(dimensions)? {
            let entry = entry?;
            let os_name = entry.file_name();
            if !child_dir(&entry)? {
                continue;
            }
            if let Some(ns) = os_name.to_str().filter(|s| resource_part(s)) {
                modern_dimension_paths(&entry.path(), ns, "", 0, &mut out)?;
            }
        }
    }
    let old = path.join("region");
    if real_dir(&old) {
        let id = dimension_id(&path).unwrap_or_else(|| format!("{REGION_PREFIX}overworld"));
        out.entry(id).or_insert(old);
    }
    for (folder, id) in LEGACY_DIMS {
        let legacy = path.join(folder);
        let region = legacy.join("region");
        if real_dir(&legacy) && real_dir(&region) {
            out.entry(id.to_owned()).or_insert(region);
        }
    }
    if out.is_empty() {
        for entry in fs::read_dir(&path)? {
            let entry = entry?;
            if region_coords(&entry.path()).is_some() && entry.file_type()?.is_file() {
                let id = dimension_id(&path).unwrap_or_else(|| "custom:region".to_string());
                out.insert(id, path);
                return Ok(out);
            }
        }
        if !path.join("level.dat").is_file() && !real_dir(&path.join("dimensions")) {
            return Err(format!("{}: no Java Anvil region directory found", path.display()).into());
        }
    }
    Ok(out)
}

struct Stats {
    bounds: Option<[i32; 4]>,
    region_count: u64,
    chunk_count: u64,
    invalid_region_count: u64,
    invalid_slot_count: u64,
    regions: Vec<(i32, i32)>,
    regions_complete: bool,
}
impl Default for Stats {
    fn default() -> Self {
        Self {
            bounds: None,
            region_count: 0,
            chunk_count: 0,
            invalid_region_count: 0,
            invalid_slot_count: 0,
            regions: Vec::new(),
            regions_complete: true,
        }
    }
}
impl Stats {
    fn add_chunk(&mut self, x: i32, z: i32) {
        self.chunk_count += 1;
        if let Some([xmin, zmin, xmax, zmax]) = &mut self.bounds {
            *xmin = (*xmin).min(x);
            *zmin = (*zmin).min(z);
            *xmax = (*xmax).max(x);
            *zmax = (*zmax).max(z);
        } else {
            self.bounds = Some([x, z, x, z]);
        }
    }

    fn add_region(&mut self, path: &Path, rx: i32, rz: i32) -> io::Result<()> {
        self.region_count += 1;
        let Some(locations) = read_locations(path)? else {
            self.invalid_region_count += 1;
            return Ok(());
        };
        self.invalid_slot_count += locations.invalid_slots;
        let before = self.chunk_count;
        for slot in locations.slots {
            self.add_chunk(rx * 32 + slot % 32, rz * 32 + slot / 32);
        }
        if self.chunk_count != before && self.regions_complete {
            if self.regions.len() < REGION_LIST_LIMIT {
                self.regions.push((rx, rz));
            } else {
                self.regions.clear();
                self.regions_complete = false;
            }
        }
        Ok(())
    }
}

pub(crate) struct LocationTable {
    pub(crate) slots: Vec<i32>,
    pub(crate) invalid_slots: u64,
}

/// Only reads the first MCA sector. Missing paths are I/O errors; None means
/// an existing malformed/truncated header and valid allocated slots exclude overlap.
pub(crate) fn read_locations(path: &Path) -> io::Result<Option<LocationTable>> {
    let mut file = File::open(path)?;
    let bytes = file.metadata()?.len();
    let mut header = [0u8; HEADER];
    if bytes < (2 * HEADER) as u64 {
        return Ok(None);
    }
    if let Err(e) = file.read_exact(&mut header) {
        return if e.kind() == io::ErrorKind::UnexpectedEof {
            Ok(None)
        } else {
            Err(e)
        };
    }
    let mut table = LocationTable {
        slots: Vec::new(),
        invalid_slots: 0,
    };
    let mut allocated = Vec::new();
    for (slot, &raw) in header.as_chunks::<4>().0.iter().enumerate() {
        let loc = u32::from_be_bytes(raw);
        if loc == 0 {
            continue;
        }
        let offset = loc >> 8;
        let count = u32::from(raw[3]);
        let end = offset + count;
        if count == 0 || offset < 2 || u64::from(end) * HEADER as u64 > bytes {
            table.invalid_slots += 1;
            continue;
        }
        allocated.push((offset, end, slot as i32));
    }
    allocated.sort_unstable();
    let mut i = 0;
    while i < allocated.len() {
        let (_, mut end, slot) = allocated[i];
        let mut j = i + 1;
        while j < allocated.len() && allocated[j].0 < end {
            end = end.max(allocated[j].1);
            j += 1;
        }
        if j == i + 1 {
            table.slots.push(slot);
        } else {
            table.invalid_slots += (j - i) as u64;
        }
        i = j;
    }
    Ok(Some(table))
}

fn scan_region_folder(path: &Path) -> Result<Stats> {
    let mut stats = Stats::default();
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let path = entry.path();
        if !entry.file_type()?.is_file() {
            continue;
        }
        if let Some((rx, rz)) = region_coords(&path) {
            stats
                .add_region(&path, rx, rz)
                .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))?;
        }
    }
    stats.regions.sort_unstable();
    Ok(stats)
}

fn json_string(mut out: impl Write, value: &str) -> io::Result<()> {
    out.write_all(b"\"")?;
    for c in value.chars() {
        match c {
            '"' => out.write_all(b"\\\"")?,
            '\\' => out.write_all(b"\\\\")?,
            control if control <= '\u{001f}' => write!(out, "\\u{:04x}", control as u32)?,
            _ => write!(out, "{c}")?,
        }
    }
    out.write_all(b"\"")?;
    Ok(())
}

fn inventory(input: &Path, mut out: impl Write) -> Result<()> {
    let scanned: Vec<_> = source_paths(input)?
        .into_iter()
        .map(|(id, path)| {
            let stats = scan_region_folder(&path)?;
            if path.to_str().is_none() {
                return Err(format!(
                    "{}: inventory path is not representable in JSON",
                    path.display()
                )
                .into());
            }
            Ok((id, path, stats))
        })
        .collect::<Result<_>>()?;

    if let Some(version) = crate::world::probe_level_version(input) {
        out.write_all(br#"{"version_name":"#)?;
        json_string(&mut out, &version)?;
        out.write_all(br#","dimensions":["#)?;
    } else {
        out.write_all(br#"{"dimensions":["#)?;
    }
    for (n, (id, path, stats)) in scanned.into_iter().enumerate() {
        if n != 0 {
            out.write_all(b",")?;
        }
        out.write_all(br#"{"id":"#)?;
        json_string(&mut out, &id)?;
        out.write_all(br#","region_dir":"#)?;
        json_string(&mut out, path.to_str().unwrap())?;
        out.write_all(br#","chunk_bounds":"#)?;
        if let Some([x0, z0, x1, z1]) = stats.bounds {
            write!(out, "[{x0},{z0},{x1},{z1}]")?;
        } else {
            out.write_all(b"null")?;
        }
        write!(
            out,
            r#","region_count":{},"chunk_count":{},"invalid_region_count":{},"invalid_slot_count":{},"regions_complete":{},"regions":["#,
            stats.region_count,
            stats.chunk_count,
            stats.invalid_region_count,
            stats.invalid_slot_count,
            stats.regions_complete
        )?;
        for (i, (x, z)) in stats.regions.into_iter().enumerate() {
            if i != 0 {
                out.write_all(b",")?;
            }
            write!(out, "[{x},{z}]")?;
        }
        out.write_all(b"]}")?;
    }
    out.write_all(b"]}\n")?;
    out.flush()?;
    Ok(())
}

pub fn run(args: &[OsString]) -> Result<()> {
    if args.len() != 2 || args[0] != "world-info" {
        return Err(
            "Usage: animatic-studio-engine world-info <world-or-dimension-or-region-dir>".into(),
        );
    }
    inventory(Path::new(&args[1]), BufWriter::new(io::stdout().lock()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "geonexis-inventory-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn header(path: &Path, slots: &[(usize, u32)]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut bytes = vec![0; HEADER * 3];
        for &(i, location) in slots {
            bytes[i * 4..i * 4 + 4].copy_from_slice(&location.to_be_bytes());
        }
        fs::write(path, bytes).unwrap();
    }

    #[test]
    fn dimension_precedence_and_exact_bounds_use_locations_not_payloads() {
        let tmp = Temp::new();
        let world = &tmp.0;
        header(&world.join("region/r.42.42.mca"), &[(0, 0x201)]);
        let nether = world.join("DIM-1/region");
        fs::create_dir_all(&nether).unwrap();
        let overworld = world.join("dimensions/minecraft/overworld/region");
        header(&overworld.join("r.-2.-1.mca"), &[(1023, 0x201)]);
        header(&overworld.join("r.10.5.mca"), &[(4, 0x201)]);
        header(&overworld.join("r.100.100.mca"), &[(0, 0x201), (8, 0x201)]);
        fs::write(overworld.join("r.200.200.mca"), b"truncated").unwrap();
        let custom = world.join("dimensions/atelier/ancien/monde/region");
        fs::create_dir_all(&custom).unwrap();
        let mut paths = source_paths(world).unwrap();
        assert_eq!(paths.remove("minecraft:overworld"), Some(overworld.clone()));
        assert_eq!(paths.remove("minecraft:the_nether"), Some(nether));
        assert_eq!(paths.remove("atelier:ancien/monde"), Some(custom.clone()));
        assert!(paths.is_empty());
        assert_eq!(
            source_paths(&custom).unwrap().get("atelier:ancien/monde"),
            Some(&custom)
        );
        let s = scan_region_folder(&overworld).unwrap();
        assert_eq!(s.bounds, Some([-33, -1, 324, 160]));
        assert_eq!(
            (
                s.region_count,
                s.chunk_count,
                s.invalid_region_count,
                s.invalid_slot_count
            ),
            (4, 2, 1, 2)
        );
        assert_eq!(s.regions, vec![(-2, -1), (10, 5)]);
    }

    #[test]
    fn region_list_cap_does_not_change_exact_bounds_or_counts() {
        let tmp = Temp::new();
        let path = tmp.0.join("r.-1.0.mca");
        header(&path, &[(0, 0x201)]);
        let mut s = Stats {
            regions: vec![(0, 0); REGION_LIST_LIMIT],
            ..Stats::default()
        };
        s.add_region(&path, -1, 0).unwrap();
        assert!(!s.regions_complete);
        assert!(s.regions.is_empty());
        assert_eq!(s.chunk_count, 1);
        assert_eq!(s.bounds, Some([-32, 0, -32, 0]));
    }
}
