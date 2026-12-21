//! Project-owned relief overlays. The registered Java save remains read-only.
use super::{Bounds, Project, R, atomic, canonical, read};
use crate::connector::presence;
use animatic_studio_engine::world::{Chunk, read_chunk};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, io, path::Path};

const LIMIT: usize = 4096;
const MAX_BYTES: u64 = 512 * 1024;
const AIR: u8 = 0;
const GRASS: u8 = 1;
const DIRT: u8 = 2;
const STONE: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Cell {
    pub position: [i32; 3],
    pub before: u8,
    pub after: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Revision {
    pub id: u64,
    pub cells: Vec<Cell>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Terrain {
    world: String,
    dimension: String,
    pub accepted: Revision,
    pub previous: Option<Revision>,
}

pub(crate) fn material(block: &str) -> Option<u8> {
    match block {
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air" => Some(AIR),
        "minecraft:grass_block" => Some(GRASS),
        "minecraft:dirt" => Some(DIRT),
        "minecraft:stone" => Some(STONE),
        _ => None,
    }
}

fn file(dimension: &str) -> String {
    format!(
        "terrain-relief-{:x}.json",
        Sha256::digest(dimension.as_bytes())
    )
}

pub(crate) fn inside(bounds: Bounds, [x, _, z]: [i32; 3]) -> bool {
    (bounds[0]..=bounds[2]).contains(&x) && (bounds[1]..=bounds[3]).contains(&z)
}

pub(crate) fn valid(cells: &[Cell]) -> bool {
    cells.len() <= LIMIT
        && cells
            .windows(2)
            .all(|pair| pair[0].position < pair[1].position)
        && cells.iter().all(|c| {
            let [x, y, z] = c.position;
            (-30_000_000..30_000_000).contains(&x)
                && (-2048..=2047).contains(&y)
                && (-30_000_000..30_000_000).contains(&z)
                && c.before <= STONE
                && c.after <= STONE
                && c.before != c.after
        })
}

impl Terrain {
    pub(crate) fn read(project: &Project, dimension: &str) -> R<Self> {
        if !project.dimensions.iter().any(|d| d.id == dimension) {
            return Err("Dimension de relief indisponible.".into());
        }
        let path = project.root.join(file(dimension));
        let current: Self = match path.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Self {
                world: project.binding.world_id.clone(),
                dimension: dimension.into(),
                accepted: Revision::default(),
                previous: None,
            },
            Ok(m)
                if m.is_file()
                    && m.len() <= MAX_BYTES
                    && canonical(&path).as_ref() == Ok(&path) =>
            {
                read(&path)?
            }
            _ => return Err("Registre du relief inaccessible.".into()),
        };
        if current.world != project.binding.world_id
            || current.dimension != dimension
            || !valid(&current.accepted.cells)
            || current
                .previous
                .as_ref()
                .is_some_and(|p| p.id >= current.accepted.id || !valid(&p.cells))
        {
            return Err("Registre du relief invalide.".into());
        }
        Ok(current)
    }

    pub(crate) fn publish(mut self, project: &Project, cells: Vec<Cell>) -> R<Self> {
        if !valid(&cells) || cells == self.accepted.cells {
            return Err("Relief identique ou hors limites.".into());
        }
        let lock = presence::file(&project.root.join("terrain-relief.lock"), true)
            .map_err(|_| "Verrou du relief indisponible.")?;
        lock.try_lock()
            .map_err(|_| "Une révision du relief est en cours.")?;
        if Self::read(project, &self.dimension)? != self {
            return Err("Relief modifié ailleurs. Actualise avant d’appliquer.".into());
        }
        check_source(project.region(&self.dimension)?, &cells)?;
        let id = self
            .accepted
            .id
            .checked_add(1)
            .ok_or("Trop de révisions du relief.")?;
        self.previous = Some(std::mem::replace(
            &mut self.accepted,
            Revision { id, cells },
        ));
        let bytes = serde_json::to_vec(&self).map_err(|_| "Relief non sérialisable.")?;
        atomic(&project.root, &file(&self.dimension), &bytes)?;
        Ok(self)
    }
}

fn block(chunk: &Chunk, [x, y, z]: [i32; 3]) -> Option<u8> {
    material(chunk.block_name(x.rem_euclid(16) as u8, y, z.rem_euclid(16) as u8))
}
type Chunks = BTreeMap<[i32; 2], Chunk>;
fn chunk(chunks: &mut Chunks, region: &Path, x: i32, z: i32) -> R<()> {
    let cx = x.div_euclid(16);
    let cz = z.div_euclid(16);
    if let std::collections::btree_map::Entry::Vacant(slot) = chunks.entry([cx, cz]) {
        let v = read_chunk(region, cx, cz)
            .map_err(|_| format!("Chunk Java {cx} / {cz} illisible."))?
            .ok_or_else(|| format!("Chunk Java {cx} / {cz} absent."))?;
        slot.insert(v);
    }
    Ok(())
}
fn check_source(region: &Path, cells: &[Cell]) -> R<()> {
    let mut groups = BTreeMap::<[i32; 2], Vec<&Cell>>::new();
    for cell in cells {
        let [x, _, z] = cell.position;
        groups
            .entry([x.div_euclid(16), z.div_euclid(16)])
            .or_default()
            .push(cell);
    }
    for ([cx, cz], group) in groups {
        let chunk = read_chunk(region, cx, cz)
            .map_err(|_| format!("Chunk Java {cx} / {cz} illisible."))?
            .ok_or_else(|| format!("Chunk Java {cx} / {cz} absent."))?;
        for cell in group {
            let [x, _, z] = cell.position;
            if block(&chunk, cell.position) != Some(cell.before) {
                return Err(format!(
                    "Source Java modifiée en X {x}, Z {z}. Recharge avant l’application."
                ));
            }
        }
    }
    Ok(())
}

/// One hard circular stroke at a time. Stop over water, structures and decorations.
pub(crate) fn stroke(
    region: &Path,
    bounds: Bounds,
    previous: &[Cell],
    center: [i32; 2],
    radius: i32,
    raise: bool,
) -> R<Vec<Cell>> {
    if !valid(previous) || !(0..=4).contains(&radius) || !inside(bounds, [center[0], 0, center[1]])
    {
        return Err("Place le pinceau dans le cadre sélectionné.".into());
    }
    let mut cells: BTreeMap<[i32; 3], Cell> = previous.iter().map(|c| (c.position, *c)).collect();
    let mut chunks = Chunks::new();
    let [x0, z0] = center;
    let mut changed = false;
    for z in z0 - radius..=z0 + radius {
        for x in x0 - radius..=x0 + radius {
            if (x - x0).pow(2) + (z - z0).pow(2) > radius.pow(2) || !inside(bounds, [x, 0, z]) {
                continue;
            }
            chunk(&mut chunks, region, x, z)?;
            let chunk = &chunks[&[x.div_euclid(16), z.div_euclid(16)]];
            let top = chunk
                .section_ys()
                .map(|v| v * 16 + 15)
                .chain(
                    cells
                        .keys()
                        .filter(|p| p[0] == x && p[2] == z)
                        .map(|p| p[1]),
                )
                .max()
                .unwrap_or(-2048);
            let low = chunk.section_ys().map(|v| v * 16).min().unwrap_or(-2048);
            let effective = |y| {
                cells
                    .get(&[x, y, z])
                    .map_or_else(|| block(chunk, [x, y, z]), |c| Some(c.after))
            };
            let Some(y) = (low..=top).rev().find(|&y| effective(y) != Some(AIR)) else {
                continue;
            };
            let Some(surface @ (GRASS | DIRT | STONE)) = effective(y) else {
                continue;
            };
            // Use one integer stage block and respect the modern surface height bounds.
            let new_y = if raise { y + 1 } else { y - 1 };
            if !(-63..=319).contains(&new_y)
                || (raise && effective(new_y) != Some(AIR))
                || (!raise && !matches!(effective(new_y), Some(GRASS | DIRT | STONE)))
            {
                continue;
            }
            for (p, value) in [
                (
                    [x, y, z],
                    if raise {
                        if surface == GRASS { DIRT } else { surface }
                    } else {
                        AIR
                    },
                ),
                ([x, new_y, z], surface),
            ] {
                let before = block(chunk, p).ok_or("Bloc de relief non pris en charge.")?;
                if before == value {
                    cells.remove(&p);
                } else {
                    cells.insert(
                        p,
                        Cell {
                            position: p,
                            before,
                            after: value,
                        },
                    );
                }
            }
            changed = true;
        }
    }
    let next: Vec<_> = cells.into_values().collect();
    if !changed || next == previous {
        return Err("Aucun sol naturel compatible sous le pinceau.".into());
    }
    if !valid(&next) {
        return Err("Limite de 4 096 blocs de relief atteinte.".into());
    }
    Ok(next)
}
