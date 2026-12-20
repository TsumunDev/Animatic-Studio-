//! Bounded six-neighbor cave analysis over real Anvil blocks.
//!
//! The flood tracks air, water and common permeable decorations from an extra
//! sky layer. Open lateral edges and adjacent unknown chunks are treated as
//! potential exits; do not mistake missing neighbors for a sealed cave. Caves
//! that connect to the sky are deliberately retained. This is not a visibility
//! test from any one camera, and certainly not a world-scale cave guarantee.

use crate::world;
use std::collections::VecDeque;
use std::error::Error;
use std::path::Path;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const CHUNK_MIN: i32 = -1_875_000;
const CHUNK_MAX: i32 = 1_874_999;
const MAX_CHUNKS_WITH_HALO: usize = 256;
pub const MAX_CELLS: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Cell {
    #[default]
    Unknown,
    Solid,
    ClosedAir,
    OutsideAir,
    ClosedWater,
    OutsideWater,
    ClosedDecor,
    OutsideDecor,
    HiddenAir,
}

impl Cell {
    pub fn is_closed_air(self) -> bool {
        self == Self::ClosedAir
    }

    pub fn is_closed_water(self) -> bool {
        self == Self::ClosedWater
    }

    /// Virtual opaque fill; no actual Minecraft blocks need to be written.
    pub fn fills_cave(self, include_water: bool) -> bool {
        self.is_closed_air() || (include_water && self.is_closed_water())
    }

    fn opened(self) -> Option<Self> {
        match self {
            Self::ClosedAir => Some(Self::OutsideAir),
            Self::ClosedWater => Some(Self::OutsideWater),
            Self::ClosedDecor => Some(Self::OutsideDecor),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub struct Mask {
    min: [i32; 3],
    size: [usize; 3],
    cells: Vec<Cell>,
}

impl Mask {
    /// Analyze one selection of chunks plus a one-chunk horizontal halo.
    /// The selected vertical crop is intentionally irrelevant here; an air gap
    /// above the crop is not automatically an outdoor connection. Call on a
    /// closed save or a frozen copy, as chunks are read in two passes.
    pub fn from_world(path: &Path, bounds: [i32; 4]) -> Result<Self> {
        Self::filtered(path, bounds, &crate::rules::Rules::default())
    }
    pub fn filtered(path: &Path, bounds: [i32; 4], rules: &crate::rules::Rules) -> Result<Self> {
        Self::configured(path, bounds, rules, &Default::default())
    }
    pub fn configured(
        path: &Path,
        [x0, z0, x1, z1]: [i32; 4],
        rules: &crate::rules::Rules,
        a: &crate::appearance::Appearance,
    ) -> Result<Self> {
        a.validate()?;
        if [x0, z0, x1, z1]
            .iter()
            .any(|c| !(CHUNK_MIN..=CHUNK_MAX).contains(c))
            || x1 < x0
            || z1 < z0
        {
            return Err("Selection invalide pour l’analyse des grottes.".into());
        }
        let [x0, z0] = [(x0 - 1).max(CHUNK_MIN), (z0 - 1).max(CHUNK_MIN)];
        let [x1, z1] = [(x1 + 1).min(CHUNK_MAX), (z1 + 1).min(CHUNK_MAX)];
        let chunks_x = (x1 - x0 + 1) as usize;
        let chunks_z = (z1 - z0 + 1) as usize;
        if chunks_x.saturating_mul(chunks_z) > MAX_CHUNKS_WITH_HALO {
            return Err("Analyse des grottes trop grande : réduis la sélection.".into());
        }

        let region = world::region_dir(path)?;
        let mut y0 = i32::MAX;
        let mut y1 = i32::MIN;
        // Discover the actual stored vertical range, including modded worlds.
        for cz in z0..=z1 {
            for cx in x0..=x1 {
                if let Some(chunk) = world::read_chunk(&region, cx, cz)? {
                    for sy in chunk.section_ys() {
                        y0 = y0.min(sy * 16);
                        y1 = y1.max(sy * 16 + 15);
                    }
                }
            }
        }
        if y0 > y1 {
            // No stored sections: return one unknown cell, never fake a cave.
            return Self::empty([0, 0, 0], [1, 1, 1]);
        }
        // Exactly one artificial exterior layer above all *observed* sections.
        let min = [x0 * 16, y0, z0 * 16];
        let size = [chunks_x * 16, (y1 - y0 + 2) as usize, chunks_z * 16];
        let mut mask = Self::empty(min, size)?;
        for cz in z0..=z1 {
            for cx in x0..=x1 {
                let Some(chunk) = world::read_chunk(&region, cx, cz)? else {
                    continue;
                };
                // Refuse to derive caves from partially unknown column data if
                // a live save grew vertically between the two passes.
                if chunk
                    .section_ys()
                    .any(|sy| sy * 16 < y0 || sy * 16 + 15 > y1)
                {
                    return Err("Le monde a changé pendant l’analyse des grottes. Ferme-le ou utilise une copie.".into());
                }
                let base_x = ((cx - x0) * 16) as usize;
                let base_z = ((cz - z0) * 16) as usize;
                for sy in 0..size[1] {
                    let wy = y0 + sy as i32;
                    for lz in 0..16usize {
                        let base = ((base_z + lz) * size[1] + sy) * size[0] + base_x;
                        for lx in 0..16usize {
                            let id = chunk.block_name(lx as u8, wy, lz as u8);
                            let point = [cx * 16 + lx as i32, wy, cz * 16 + lz as i32];
                            // Removed material is an opening, never an invitation to fill it back.
                            mask.cells[base + lx] = if (rules.air && rules.excluded(point))
                                || (!rules.keeps(id)
                                    && !matches!(
                                        id,
                                        "minecraft:air"
                                            | "minecraft:void_air"
                                            | "minecraft:cave_air"
                                    )) {
                                Cell::Unknown
                            } else {
                                material(id)
                            };
                        }
                    }
                }
            }
        }
        if a.cave_search {
            mask.classify_depth(a, rules.hide && rules.fill);
        } else {
            mask.flood();
        }
        Ok(mask)
    }

    pub fn at(&self, p: [i32; 3]) -> Cell {
        let local = |i: usize| {
            p[i].checked_sub(self.min[i])
                .and_then(|d| usize::try_from(d).ok())
                .filter(|&n| n < self.size[i])
        };
        if let (Some(x), Some(y), Some(z)) = (local(0), local(1), local(2)) {
            return self.cells[(z * self.size[1] + y) * self.size[0] + x];
        }
        Cell::Unknown
    }

    fn empty(min: [i32; 3], size: [usize; 3]) -> Result<Self> {
        let count = size
            .iter()
            .try_fold(1usize, |n, &w| n.checked_mul(w))
            .filter(|&n| n > 0 && n <= MAX_CELLS)
            .ok_or("Analyse des grottes hors budget : réduis la largeur de sélection.")?;
        let mut cells = Vec::new();
        cells.try_reserve_exact(count)?;
        cells.resize(count, Cell::Unknown);
        Ok(Self { min, size, cells })
    }

    fn classify_depth(&mut self, a: &crate::appearance::Appearance, combine: bool) {
        if !combine {
            self.energy(a);
            return;
        }
        // Never materialise a stone wall across a connected passage when
        // applying both filters. Only the depth test can hide that passage.
        let original = self.cells.clone();
        self.flood();
        let connected = std::mem::replace(&mut self.cells, original);
        self.energy(a);
        for (cell, topo) in self.cells.iter_mut().zip(connected) {
            if *cell == Cell::ClosedAir && topo == Cell::OutsideAir {
                *cell = Cell::HiddenAir;
            }
        }
    }

    // One-chunk halo covers both windows, including at a sector boundary.
    // Unknown columns and decorations break the vertical rock barrier.
    fn energy(&mut self, a: &crate::appearance::Appearance) {
        let [nx, ny, nz] = self.size;
        let mut height = vec![0usize; nx * nz];
        for z in 0..nz {
            for x in 0..nx {
                height[z * nx + x] = (0..ny)
                    .rev()
                    .find(|&y| {
                        matches!(
                            self.cells[(z * ny + y) * nx + x],
                            Cell::Solid | Cell::ClosedDecor
                        )
                    })
                    .unwrap_or(0);
            }
        }
        let mut surface = vec![0usize; nx * nz];
        let r = a.surface_radius as usize;
        for z in r..nz - r {
            for x in r..nx - r {
                surface[z * nx + x] = (z - r..=z + r)
                    .map(|k| {
                        *height[k * nx + x - r..=k * nx + x + r]
                            .iter()
                            .min()
                            .unwrap()
                    })
                    .min()
                    .unwrap();
            }
        }
        let mut cost = vec![0u16; nx * nz];
        let mut rows = cost.clone();
        let threshold = u16::from(a.energy) * 3;
        let s = a.search_radius as usize;
        for y in (0..ny).rev() {
            for z in 0..nz {
                for x in 0..nx {
                    let k = z * nx + x;
                    cost[k] = if y >= height[k]
                        || matches!(
                            self.cells[(z * ny + y) * nx + x],
                            Cell::Unknown | Cell::ClosedDecor
                        ) {
                        0
                    } else {
                        cost[k].saturating_add(match self.cells[(z * ny + y) * nx + x] {
                            Cell::ClosedAir => a.air_cost.into(),
                            Cell::ClosedWater => 0,
                            _ => a.block_cost.into(),
                        })
                    };
                }
            }
            for z in 0..nz {
                for x in s..nx - s {
                    let k = z * nx + x;
                    rows[k] = *cost[k - s..=k + s].iter().min().unwrap();
                }
            }
            for z in 0..nz {
                for x in 0..nx {
                    let cell = &mut self.cells[(z * ny + y) * nx + x];
                    let Some(open) = cell.opened() else { continue };
                    if x < s
                        || x + s >= nx
                        || z < s
                        || z + s >= nz
                        || surface[z * nx + x] < y + a.energy as usize
                        || (z - s..=z + s).any(|k| rows[k * nx + x] < threshold)
                    {
                        *cell = open;
                    }
                }
            }
        }
    }

    fn flood(&mut self) {
        let [nx, ny, nz] = self.size;
        let xy = nx * ny;
        let mut queue: VecDeque<u32> = VecDeque::new();
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    let i = (z * ny + y) * nx + x;
                    if self.cells[i].opened().is_none() {
                        continue;
                    }
                    // No bottom seed: void below stored world is not known air.
                    if y + 1 == ny
                        || x == 0
                        || x + 1 == nx
                        || z == 0
                        || z + 1 == nz
                        || self.cells[i - 1] == Cell::Unknown
                        || self.cells[i + 1] == Cell::Unknown
                        || self.cells[i - xy] == Cell::Unknown
                        || self.cells[i + xy] == Cell::Unknown
                        || (y > 0 && self.cells[i - nx] == Cell::Unknown)
                        || self.cells[i + nx] == Cell::Unknown
                    {
                        self.open(i, &mut queue);
                    }
                }
            }
        }
        while let Some(index) = queue.pop_front() {
            let i = index as usize;
            let x = i % nx;
            let y = i / nx % ny;
            let z = i / xy;
            if x > 0 {
                self.open(i - 1, &mut queue);
            }
            if x + 1 < nx {
                self.open(i + 1, &mut queue);
            }
            if y > 0 {
                self.open(i - nx, &mut queue);
            }
            if y + 1 < ny {
                self.open(i + nx, &mut queue);
            }
            if z > 0 {
                self.open(i - xy, &mut queue);
            }
            if z + 1 < nz {
                self.open(i + xy, &mut queue);
            }
        }
    }

    fn open(&mut self, i: usize, queue: &mut VecDeque<u32>) {
        if let Some(new_value) = self.cells[i].opened() {
            self.cells[i] = new_value;
            queue.push_back(i as u32);
        }
    }

    #[cfg(test)]
    fn sampled(min: [i32; 3], size: [usize; 3], mut f: impl FnMut([i32; 3]) -> Cell) -> Self {
        let mut mask = Self::empty(min, size).unwrap();
        let [nx, ny, nz] = size;
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    mask.cells[(z * ny + y) * nx + x] =
                        f([min[0] + x as i32, min[1] + y as i32, min[2] + z as i32]);
                }
            }
        }
        mask.flood();
        mask
    }
}

fn material(id: &str) -> Cell {
    let Some(name) = id.strip_prefix("minecraft:") else {
        // We cannot know modded collision/model shapes from NBT alone. Allow a
        // flood through unknown custom blocks; this may retain caves (safer),
        // but never fills a mod's actually-open passage on a guess.
        return Cell::ClosedDecor;
    };
    match name {
        "air" | "cave_air" | "void_air" => Cell::ClosedAir,
        "water" | "flowing_water" | "bubble_column" | "kelp" | "kelp_plant" | "seagrass"
        | "tall_seagrass" => Cell::ClosedWater,
        "glass" | "glass_pane" | "snow" | "lava" | "flowing_lava" | "grass" | "short_grass"
        | "tall_grass" | "fern" | "large_fern" | "vine" | "barrier" | "structure_void"
        | "light" | "ladder" | "rail" | "torch" | "wall_torch" => Cell::ClosedDecor,
        _ if [
            "_glass",
            "_glass_pane",
            "_leaves",
            "_stairs",
            "_slab",
            "_fence",
            "_fence_gate",
            "_door",
            "_trapdoor",
            "_torch",
            "_rail",
            "_pane",
            "_carpet",
            "_sapling",
            "_mushroom",
            "_sign",
            "_button",
        ]
        .iter()
        .any(|suffix| name.ends_with(suffix)) =>
        {
            Cell::ClosedDecor
        }
        _ => Cell::Solid,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Cell::*;

    #[test]
    fn energy_only_hides_a_passage_open_to_the_edge_when_combined() {
        let mut m = Mask::empty([0; 3], [9, 20, 9]).unwrap();
        m.cells.fill(Solid);
        for x in 0..5 {
            m.cells[(4 * 20 + 1) * 9 + x] = ClosedAir;
        }
        m.cells[(6 * 20 + 1) * 9 + 4] = ClosedAir;
        let mut a = crate::appearance::Appearance {
            search_radius: 1,
            surface_radius: 1,
            ..Default::default()
        };
        m.classify_depth(&a, true);
        assert_eq!(m.at([4, 1, 4]), HiddenAir);
        assert_eq!(m.at([4, 1, 6]), ClosedAir);
        a.energy = 32;
        m.classify_depth(&a, false);
        assert_eq!(m.at([4, 1, 6]), OutsideAir);
    }

    #[test]
    fn distinguishes_surface_shafts_sealed_voids_and_diagonal_contacts() {
        let m = Mask::sampled([-3, -3, -3], [7, 7, 7], |[x, y, z]| match (x, y, z) {
            (_, 3, _) | (0, 0..=2, 0) | (1, 0, 0) => ClosedAir,
            (0, 0, 1) => ClosedWater,
            (-1, -1, 0) | (1, -3, 1) => ClosedAir,
            (-2, -1, 1) => ClosedWater,
            _ => Solid,
        });
        assert_eq!(m.at([0, 0, 0]), OutsideAir);
        assert_eq!(m.at([0, 0, 1]), OutsideWater);
        assert_eq!(m.at([-1, -1, 0]), ClosedAir);
        assert_eq!(m.at([1, -3, 1]), ClosedAir); // no bottom seed
        assert!(m.at([-2, -1, 1]).is_closed_water());
        assert_eq!(m.at([i32::MIN, 0, 0]), Unknown);
    }

    #[test]
    fn retains_lateral_tunnels_and_preserves_possible_exits_at_holes() {
        let m = Mask::sampled([0, 0, 0], [7, 7, 7], |[x, y, z]| match (x, y, z) {
            (0..=2, 1, 1) => ClosedAir,
            (5, _, 5) => Unknown,
            (3 | 4, 2, 5) => ClosedAir,
            (3, 1, 3) => ClosedAir,
            _ => Solid,
        });
        assert_eq!(m.at([2, 1, 1]), OutsideAir);
        assert_eq!(m.at([3, 2, 5]), OutsideAir);
        assert_eq!(m.at([5, 2, 5]), Unknown);
        assert_eq!(m.at([3, 1, 3]), ClosedAir);
    }

    #[test]
    fn virtual_fill_does_not_mutate_or_assume_liquids() {
        assert!(ClosedAir.fills_cave(false));
        assert!(!ClosedWater.fills_cave(false));
        assert!(ClosedWater.fills_cave(true));
        for other in [
            Unknown,
            Solid,
            OutsideAir,
            OutsideWater,
            ClosedDecor,
            OutsideDecor,
            HiddenAir,
        ] {
            assert!(!other.fills_cave(true));
        }
    }

    #[test]
    fn rejects_excessive_or_overflowing_volumes() {
        assert!(Mask::empty([0; 3], [512, 512, 100]).is_err());
        assert!(Mask::empty([0; 3], [usize::MAX, 2, 1]).is_err());
        assert!(Mask::empty([0; 3], [0, 2, 1]).is_err());
    }

    #[test]
    fn material_heuristics_fail_toward_preserving_ambiguous_openings() {
        assert_eq!(material("minecraft:glass"), ClosedDecor);
        assert_eq!(material("minecraft:stone"), Solid);
        assert_eq!(material("minecraft:bubble_column"), ClosedWater);
        assert_eq!(material("coco:unknown"), ClosedDecor);
    }
}
