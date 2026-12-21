use super::{BLOCKS, preview_dimensions};
use crate::{backend::Preview, map::valid_block_name};
use animatic_studio_engine::{inventory::real_dir, terrain::Atlas};
use serde::Serialize;
use std::{
    collections::{BTreeMap, btree_map::Entry},
    fs::{self, File},
    io::{ErrorKind, Read},
    path::Path,
};

const LOCATION_BYTES: usize = 4096;
type Header = [u8; LOCATION_BYTES];

pub(super) struct Source<'a> {
    region: &'a Path,
    pub atlas: Atlas,
    headers: BTreeMap<[i32; 2], Option<Header>>,
}

impl<'a> Source<'a> {
    pub(super) fn new(region: &'a Path) -> Result<Self, String> {
        if !real_dir(region) {
            return Err("The selected dimension has no accessible region directory".into());
        }
        Ok(Self {
            region,
            atlas: Atlas::new(region.to_owned()),
            headers: BTreeMap::new(),
        })
    }

    pub(super) fn missing(&mut self, bounds: [i32; 4]) -> Result<Vec<[i32; 2]>, String> {
        let [x, z, end_x, end_z] = bounds;
        let mut missing = Vec::new();
        for cz in z..=end_z {
            for cx in x..=end_x {
                let [rx, rz] = [cx.div_euclid(32), cz.div_euclid(32)];
                let header = match self.headers.entry([rx, rz]) {
                    Entry::Occupied(entry) => entry.into_mut(),
                    Entry::Vacant(entry) => {
                        let filename = format!("r.{rx}.{rz}.mca");
                        entry.insert(read_header(&self.region.join(filename))?)
                    }
                };
                let offset = 4 * (cz.rem_euclid(32) * 32 + cx.rem_euclid(32)) as usize;
                let present = header
                    .as_ref()
                    .is_some_and(|bytes| bytes[offset..offset + 4] != [0; 4]);
                if present {
                    // Atlas may follow an external payload named by the chunk slot.
                    regular_file(&self.region.join(format!("c.{cx}.{cz}.mcc")))?;
                } else {
                    missing.push([cx, cz]);
                }
            }
        }
        Ok(missing)
    }

    pub(super) fn read(&mut self, bounds: [i32; 4]) -> Result<(Preview, Vec<[i32; 2]>), String> {
        let missing = self.missing(bounds)?;
        let preview = Preview::read(&self.atlas, bounds, 1).map_err(|_| read_error(bounds))?;
        Ok((preview, missing))
    }
}

fn regular_file(path: &Path) -> Result<bool, String> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(_) => return Err("A scouting terrain file is inaccessible".into()),
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return Err("Scouting requires regular region and external chunk files".into());
        }
    }
    if !metadata.is_file() {
        return Err("Scouting requires regular region and external chunk files".into());
    }
    Ok(true)
}

fn read_header(path: &Path) -> Result<Option<Header>, String> {
    if !regular_file(path)? {
        return Ok(None);
    }
    let mut file = File::open(path).map_err(|_| "A scouting region file is inaccessible")?;
    let bytes = file
        .metadata()
        .map_err(|_| "Cannot check scouting region size")?
        .len();
    if bytes < (2 * LOCATION_BYTES) as u64 {
        return Err("A scouting region has an incomplete Anvil header".into());
    }
    let mut header = [0; LOCATION_BYTES];
    file.read_exact(&mut header)
        .map_err(|_| "Cannot read scouting region locations")?;
    Ok(Some(header))
}

pub(super) fn read_error(bounds: [i32; 4]) -> String {
    format!("Cannot read terrain in chunk bounds {bounds:?}")
}

#[derive(Serialize)]
pub(super) struct Summary<'a> {
    total_chunks: usize,
    missing_chunks: Vec<[i32; 2]>,
    pub sampled_columns: usize,
    pub coverage_fraction: f64,
    pub water_fraction: Option<f64>,
    pub min_altitude: Option<i32>,
    pub max_altitude: Option<i32>,
    pub terrain: BTreeMap<&'a str, usize>,
    pub biomes: BTreeMap<&'a str, usize>,
    #[serde(skip)]
    pub altitude_hits: usize,
}

pub(super) fn summarize(
    preview: &Preview,
    bounds: [i32; 4],
    missing_chunks: Vec<[i32; 2]>,
    altitude: [Option<i32>; 2],
) -> Result<Summary<'_>, String> {
    let [width, height] = preview_dimensions(bounds)?;
    let mut summary = Summary {
        total_chunks: width * height,
        missing_chunks,
        sampled_columns: 0,
        coverage_fraction: 0.,
        water_fraction: None,
        min_altitude: None,
        max_altitude: None,
        terrain: BTreeMap::new(),
        biomes: BTreeMap::new(),
        altitude_hits: 0,
    };
    let min = altitude[0].unwrap_or(i32::MIN);
    let max = altitude[1].unwrap_or(i32::MAX);
    for (z, row) in preview.cells.iter().enumerate() {
        for (x, cell) in row.iter().enumerate() {
            let Some((y, kind)) = cell else { continue };
            summary.sampled_columns += 1;
            summary.altitude_hits += usize::from((min..=max).contains(y));
            summary.min_altitude = Some(summary.min_altitude.map_or(*y, |v| v.min(*y)));
            summary.max_altitude = Some(summary.max_altitude.map_or(*y, |v| v.max(*y)));
            *summary.terrain.entry(kind).or_default() += 1;
            let biome = preview
                .biome_cells
                .get(z)
                .and_then(|row| row.get(x))
                .and_then(|id| *id)
                .and_then(|id| preview.biome_palette.get(usize::from(id)));
            if let Some(name) = biome.filter(|name| valid_block_name(name)) {
                *summary.biomes.entry(name).or_default() += 1;
            }
        }
    }
    let samples = summary.sampled_columns as f64;
    summary.coverage_fraction = samples / (summary.total_chunks * BLOCKS * BLOCKS) as f64;
    summary.water_fraction =
        (samples > 0.).then(|| *summary.terrain.get("water").unwrap_or(&0) as f64 / samples);
    Ok(summary)
}
