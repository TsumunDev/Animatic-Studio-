use super::{Crop, MAX_SECTIONS, active, material::Palette};
use animatic_studio_engine::world::{self, Chunk};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::ErrorKind,
    path::Path,
    sync::atomic::AtomicBool,
};

use std::sync::Arc;
type Section = Arc<[u16; 4096]>;

#[derive(Clone)]
struct Column {
    first: i32,
    sections: Vec<Option<Section>>,
}

#[derive(Clone)]
pub(super) struct Volume {
    columns: Vec<Option<Column>>,
    x: i32,
    z: i32,
    width: usize,
    depth: usize,
    pub missing: usize,
    versions: std::collections::BTreeSet<Option<i32>>,
}

impl super::Source {
    pub(in crate::stage) fn data_versions(&self) -> String {
        self.volume
            .versions
            .iter()
            .map(|version| version.map_or_else(|| "inconnue".into(), |v| v.to_string()))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

impl Volume {
    pub fn read(
        region: &Path,
        crop: &Crop,
        palette: &mut Palette,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        let [x, z, end_x, end_z] = crop.chunks;
        let width = (end_x - x + 1) as usize;
        let depth = (end_z - z + 1) as usize;
        let mut volume = Self {
            columns: Vec::with_capacity(width * depth),
            x,
            z,
            width,
            depth,
            missing: 0,
            versions: Default::default(),
        };
        let mut checked_regions = HashSet::new();
        let mut remaining = MAX_SECTIONS;
        for cz in z..=end_z {
            for cx in x..=end_x {
                active(cancel)?;
                let [rx, rz] = [cx.div_euclid(32), cz.div_euclid(32)];
                if checked_regions.insert([rx, rz]) {
                    regular_or_missing(&region.join(format!("r.{rx}.{rz}.mca")))?;
                }
                regular_or_missing(&region.join(format!("c.{cx}.{cz}.mcc")))?;
                let source = world::read_chunk_with_biomes(region, cx, cz)
                    .map_err(|e| format!("Chunk Java {cx} / {cz} illisible. {e}"))?;
                if let Some(chunk) = &source {
                    volume.versions.insert(chunk.data_version);
                }
                let column = match source {
                    Some(chunk) => Some(Column::read(
                        &chunk,
                        [cx, cz],
                        crop,
                        palette,
                        cancel,
                        &mut remaining,
                    )?),
                    None => {
                        volume.missing += 1;
                        None
                    }
                };
                volume.columns.push(column);
            }
        }
        Ok(volume)
    }

    pub(super) fn missing_at(&self, [x, _, z]: [i32; 3]) -> bool {
        let cx = (x.div_euclid(16) - self.x) as usize;
        let cz = (z.div_euclid(16) - self.z) as usize;
        cx >= self.width || cz >= self.depth || self.columns[cz * self.width + cx].is_none()
    }
    pub fn put(&mut self, [x, y, z]: [i32; 3], id: u16) {
        let cx = (x.div_euclid(16) - self.x) as usize;
        let cz = (z.div_euclid(16) - self.z) as usize;
        if cx >= self.width || cz >= self.depth {
            return;
        }
        let Some(col) = &mut self.columns[cz * self.width + cx] else {
            return;
        };
        let sy = y.div_euclid(16);
        if sy < col.first {
            let mut list = vec![None; (col.first - sy) as usize];
            list.append(&mut col.sections);
            col.sections = list;
            col.first = sy;
        }
        let si = (sy - col.first) as usize;
        if si >= col.sections.len() {
            col.sections.resize(si + 1, None)
        }
        let cells = col.sections[si].get_or_insert_with(|| Arc::new([0; 4096]));
        let [a, b, c] = [x, y, z].map(|v| v.rem_euclid(16) as usize);
        Arc::make_mut(cells)[(b * 16 + c) * 16 + a] = id;
    }
    pub fn get(&self, [x, y, z]: [i32; 3]) -> u16 {
        let cx = (x.div_euclid(16) - self.x) as usize;
        let cz = (z.div_euclid(16) - self.z) as usize;
        if cx >= self.width || cz >= self.depth {
            return 0;
        }
        let Some(col) = &self.columns[cz * self.width + cx] else {
            return 0;
        };
        let si = (y.div_euclid(16) - col.first) as usize;
        col.sections
            .get(si)
            .and_then(Option::as_ref)
            .map_or(0, |section| {
                let [lx, ly, lz] = [x, y, z].map(|v| v.rem_euclid(16) as usize);
                section[(ly * 16 + lz) * 16 + lx]
            })
    }

    pub fn sections(&self) -> impl Iterator<Item = ([i32; 3], &[u16; 4096])> {
        self.columns.iter().enumerate().flat_map(|(i, column)| {
            let cx = self.x + (i % self.width) as i32;
            let cz = self.z + (i / self.width) as i32;
            column.iter().flat_map(move |col| {
                col.sections
                    .iter()
                    .enumerate()
                    .filter_map(move |(j, section)| {
                        section
                            .as_deref()
                            .map(|data| ([cx * 16, (col.first + j as i32) * 16, cz * 16], data))
                    })
            })
        })
    }
}

impl Column {
    fn read(
        chunk: &Chunk,
        [cx, cz]: [i32; 2],
        crop: &Crop,
        palette: &mut Palette,
        cancel: &AtomicBool,
        remaining: &mut usize,
    ) -> Result<Self, String> {
        let sections = chunk
            .section_ys()
            .filter(|&y| (crop.min[1].div_euclid(16)..=crop.max[1].div_euclid(16)).contains(&y))
            .collect::<Vec<_>>();
        let first = sections.first().copied().unwrap_or(0);
        let count = sections
            .last()
            .map_or(0, |&last| (last - first + 1) as usize);
        let mut result = Self {
            first,
            sections: (0..count).map(|_| None).collect(),
        };
        // Pointer identities are local to this decoded chunk. They are never persisted,
        // compared across chunks or dereferenced.
        let mut resolved = HashMap::new();
        let mut previous = None;
        for sy in sections {
            active(cancel)?;
            *remaining = remaining.checked_sub(1).ok_or(
                "La scène 3D dépasse le budget de 12 288 sections. Réduis le cadre ou la hauteur Y.",
            )?;
            let mut cells = Box::new([0; 4096]);
            let base = [cx * 16, sy * 16, cz * 16];
            let mut present = false;
            for dy in 0..16 {
                for dz in 0..16u8 {
                    let wy = base[1] + dy;
                    let wz = base[2] + i32::from(dz);
                    let mut biome = None;
                    for dx in 0..16u8 {
                        if dx % 4 == 0 {
                            biome = chunk.biome_at(dx, wy, dz);
                        }
                        if !crop.contains([base[0] + i32::from(dx), wy, wz]) {
                            continue;
                        }
                        let Some(state) = chunk.block_state(dx, wy, dz) else {
                            continue;
                        };
                        let key = (std::ptr::from_ref(state), biome.map(str::as_ptr));
                        let id = match previous {
                            Some((last, id)) if last == key => id,
                            _ => match resolved.get(&key) {
                                Some(&id) => id,
                                None => {
                                    let id = palette.state(&state.id, biome, &state.properties)?;
                                    resolved.insert(key, id);
                                    id
                                }
                            },
                        };
                        previous = Some((key, id));
                        cells[(dy as usize * 16 + usize::from(dz)) * 16 + usize::from(dx)] = id;
                        present |= id != 0;
                    }
                }
            }
            if present {
                result.sections[(sy - first) as usize] = Some(cells.into());
            }
        }
        Ok(result)
    }
}

fn regular_or_missing(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => {
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if meta.file_attributes() & 0x400 != 0 {
                    return Err("La scène 3D refuse les fichiers de régions redirigés.".into());
                }
            }
            Ok(())
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        _ => Err("La scène 3D requiert des fichiers Anvil ordinaires et lisibles.".into()),
    }
}
