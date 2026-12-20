//! Read-only Java Anvil terrain with one voxel per stored block.
mod inspect;
mod material;
mod panels;
mod picker;
pub(super) mod slabs;
mod steps;
#[cfg(test)]
mod tests;
mod volume;
use super::{
    Project,
    textures::{Atlas, Rect},
};
use std::sync::Arc;
pub const BLOCKS: [&str; 9] = [
    "air",
    "grass_block",
    "dirt",
    "stone",
    "sand",
    "oak_planks",
    "oak_log",
    "cobblestone",
    "moss_block",
];
pub type Change = ([i32; 3], u8);
pub struct Source {
    volume: Volume,
    palette: Palette,
    crop: Crop,
    origin: [i32; 3],
    brush: [u16; 9],
    pub atlas: Arc<Atlas>,
}

use crate::map::MaterialColors;
use geonexis::{
    inventory::real_dir,
    mesh::{Mode, Quad, mesh_section},
    world,
};
use material::{Material, Palette, Shape};
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
use volume::Volume;

const MAX_SIDE_CHUNKS: i32 = 20;
const MAX_SECTIONS: usize = 12_288;
const MAX_QUADS: usize = 900_000;
const MIN_CHUNK: i32 = -1_875_000;
const MAX_CHUNK: i32 = 1_874_999;
const MIN_Y: i32 = -2_048;
const MAX_Y: i32 = 2_047;
const MAX_LOCAL: i64 = 1_048_576;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Vertex {
    pub position: [f32; 3],
    pub color: [u8; 4],
    pub uv: [f32; 2],
    pub rect: Rect,
}

pub(crate) struct Mesh {
    pub atlas: Arc<Atlas>,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub missing: usize,
}

#[derive(Debug)]
struct Crop {
    chunks: [i32; 4],
    min: [i32; 3],
    max: [i32; 3],
}

impl Crop {
    fn new(
        chunks: [i32; 4],
        blocks: Option<[i32; 4]>,
        y: Option<[i32; 2]>,
        origin: [i32; 3],
    ) -> Result<Self, String> {
        let [cx, cz, east, south] = chunks;
        if chunks.iter().any(|v| !(MIN_CHUNK..=MAX_CHUNK).contains(v))
            || [east - cx, south - cz]
                .into_iter()
                .any(|n| !(0..MAX_SIDE_CHUNKS).contains(&n))
        {
            return Err("La scène 3D accepte une sélection de 20 × 20 chunks au maximum.".into());
        }
        let [x, z, end_x, end_z] =
            blocks.unwrap_or([cx * 16, cz * 16, east * 16 + 15, south * 16 + 15]);
        if x > end_x || z > end_z || [x, z, end_x, end_z].map(|v| v.div_euclid(16)) != chunks {
            return Err("La coupe en blocs ne correspond plus aux chunks sélectionnés.".into());
        }
        let [lo, hi] = y.unwrap_or([MIN_Y, MAX_Y]);
        if lo > hi || lo < MIN_Y || hi > MAX_Y {
            return Err("Les bornes Y de la scène 3D sont invalides.".into());
        }
        let crop = Self {
            chunks,
            min: [x, lo, z],
            max: [end_x, hi, end_z],
        };
        if (0..3).any(|axis| {
            [crop.min[axis], crop.max[axis] + 1]
                .into_iter()
                .any(|v| (i64::from(v) - i64::from(origin[axis])).abs() > MAX_LOCAL)
        }) {
            return Err(
                "Rapproche l’origine du cadre pour préserver la précision de la vue 3D.".into(),
            );
        }
        Ok(crop)
    }
    fn contains(&self, p: [i32; 3]) -> bool {
        (0..3).all(|a| (self.min[a]..=self.max[a]).contains(&p[a]))
    }
}

fn active(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("Chargement 3D annulé.".into());
    }
    Ok(())
}

#[cfg(test)]
fn build(
    region: &Path,
    bounds: [i32; 4],
    block_bounds: Option<[i32; 4]>,
    y_bounds: Option<[i32; 2]>,
    origin: [i32; 3],
    colors: &MaterialColors,
    cancel: &AtomicBool,
) -> Result<Mesh, String> {
    read(
        region,
        bounds,
        block_bounds,
        y_bounds,
        origin,
        colors,
        cancel,
    )?
    .mesh(&[], cancel)
}
pub fn read(
    region: &Path,
    bounds: [i32; 4],
    block_bounds: Option<[i32; 4]>,
    y_bounds: Option<[i32; 2]>,
    origin: [i32; 3],
    colors: &MaterialColors,
    cancel: &AtomicBool,
) -> Result<Source, String> {
    active(cancel)?;
    let crop = Crop::new(bounds, block_bounds, y_bounds, origin)?;
    let region = world::region_dir(region).map_err(|_| "Dossier de régions Java inaccessible.")?;
    if !real_dir(&region) {
        return Err("La scène 3D requiert un dossier de régions Java ordinaire.".into());
    }
    let mut palette = Palette::new(colors);
    let volume = Volume::read(&region, &crop, &mut palette, cancel)?;
    let mut brush = [0; 9];
    for (i, name) in BLOCKS.iter().enumerate() {
        brush[i] = palette.index(&format!("minecraft:{name}"), None)?;
    }
    Ok(Source {
        volume,
        palette,
        crop,
        origin,
        brush,
        atlas: Default::default(),
    })
}
impl Source {
    pub fn load(&mut self, p: &Project) {
        let mut atlas = Atlas::with_models(p, &self.palette.names, &self.palette.model_keys)
            .unwrap_or_default();
        atlas.fallback = self
            .palette
            .names
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(i, _)| slabs::lookup(&atlas, &self.palette, *i as u16).is_none())
            .map(|(i, name)| tile_name(name, 1, true, self.palette.axes[i]))
            .filter(|tile| atlas.rect(tile)[2] == 0)
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        self.atlas = Arc::new(atlas);
    }
    pub fn contains(&self, p: [i32; 3]) -> bool {
        self.crop.contains(p)
    }
    pub fn mesh(&self, changes: &[Change], cancel: &AtomicBool) -> Result<Mesh, String> {
        let mut volume = self.volume.clone();
        for &(p, i) in changes {
            if self.contains(p) {
                volume.put(
                    p,
                    *self
                        .brush
                        .get(i as usize)
                        .ok_or("Bloc de retouche invalide.")?,
                );
            }
        }
        let palette = &self.palette;
        let origin = self.origin;
        let models = (0..palette.names.len())
            .map(|i| slabs::lookup(&self.atlas, palette, i as u16))
            .collect::<Vec<_>>();
        let mut mesh = Mesh {
            atlas: self.atlas.clone(),
            vertices: Vec::new(),
            indices: Vec::new(),
            min: [f32::INFINITY; 3],
            max: [f32::NEG_INFINITY; 3],
            missing: volume.missing,
        };
        for (base, section) in volume.sections() {
            active(cancel)?;
            mesh_section(
                Mode::Greedy,
                |x, y, z| {
                    let id = volume.get([base[0] + x, base[1] + y, base[2] + z]);
                    if models[id as usize].is_some() {
                        geonexis::mesh::Block::Air
                    } else {
                        palette.block(id)
                    }
                },
                |quad| mesh.emit(quad, base, origin, palette),
            );
            for (i, &id) in section.iter().enumerate() {
                let cell = [i as i32 & 15, i as i32 / 256, (i as i32 / 16) & 15];
                if let Some(model) = models[id as usize] {
                    if model.panel {
                        mesh.panel(add(cell, base), origin, model, &volume, palette);
                    } else if model.mask == 0 {
                        mesh.slab(add(cell, base), origin, model, &volume, palette);
                    } else {
                        mesh.steps(add(cell, base), origin, model, &volume, palette);
                    }
                } else if let Some(material) = palette.plant(id) {
                    mesh.plant(
                        add(cell, base),
                        origin,
                        material,
                        &palette.names[id as usize],
                    );
                }
            }
            if mesh.vertices.len() >= MAX_QUADS * 4 {
                return Err(
                "La scène 3D dépasse le budget de 900 000 faces. Réduis le cadre ou la hauteur Y."
                    .into(),
            );
            }
        }
        active(cancel)?;
        if mesh.vertices.is_empty() {
            return Err(if mesh.missing > 0 {
                "Aucune géométrie disponible dans cette coupe. Des chunks sont absents."
            } else {
                "Aucune géométrie disponible dans cette coupe."
            }
            .into());
        }
        Ok(mesh)
    }
}
fn tile_name(id: &str, axis: usize, front: bool, log_axis: usize) -> String {
    let Some(n) = id.strip_prefix("minecraft:") else {
        return String::new();
    };
    let tile = match n {
        "grass_block" if axis != 1 => "grass_block_side",
        "grass_block" if front => "grass_block_top",
        "grass_block" => "dirt",
        "flowing_water" | "water" | "bubble_column" => "water_still",
        "lava" | "flowing_lava" => "lava_still",
        "grass" => "short_grass",
        "tall_grass" => "tall_grass_bottom",
        "large_fern" => "large_fern_bottom",
        n if axis == log_axis && n.ends_with("_log") => return format!("block/{n}_top"),
        _ => n,
    };
    format!("block/{tile}")
}

fn add(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    std::array::from_fn(|i| a[i] + b[i])
}

impl Mesh {
    fn fill(
        &mut self,
        positions: [[f32; 3]; 4],
        color: [u8; 3],
        surface: u8,
        rect: Rect,
        uv: [[f32; 2]; 4],
    ) {
        if self.vertices.len() >= MAX_QUADS * 4 {
            return;
        }
        let start = self.vertices.len() as u32;
        self.indices
            .extend([start, start + 1, start + 2, start, start + 2, start + 3]);
        let [r, g, b] = color;
        for (position, uv) in positions.into_iter().zip(uv) {
            for (axis, &coord) in position.iter().enumerate() {
                self.min[axis] = self.min[axis].min(coord);
                self.max[axis] = self.max[axis].max(coord);
            }
            self.vertices.push(Vertex {
                position,
                color: [r, g, b, surface],
                uv,
                rect,
            });
        }
    }

    fn emit(&mut self, quad: Quad, base: [i32; 3], origin: [i32; 3], palette: &Palette) {
        let [a, b, c, _] = quad.vertices;
        let axis = (0..3)
            .find(|&i| a[i] == c[i])
            .expect("axis-aligned voxel face");
        let u = (axis + 1) % 3;
        let front = b[u] != a[u];
        let mat = palette.get(quad.material as u16);
        let color = match (axis, front, mat.shape) {
            (1, true, _) => mat.top,
            (_, _, Shape::Grass) => mat.side,
            _ => mat.top,
        };
        let light = match (axis, front) {
            (1, true) => 1.,
            (1, false) => 0.53,
            (0, false) => 0.87,
            (0, true) => 0.68,
            (2, false) => 0.79,
            _ => 0.72,
        };
        let log_axis = palette.axes[quad.material as usize];
        let tile = tile_name(
            &palette.names[quad.material as usize],
            axis,
            front,
            log_axis,
        );
        let rect = self.atlas.rect(&tile);
        let color = if rect[2] == 0 {
            color
        } else if tile == "block/grass_block_top"
            || mat.shape == Shape::Leaves && tile != "block/cherry_leaves"
        {
            color.map(|c| (c as f32 * 1.35).min(255.) as u8)
        } else if tile == "block/water_still" {
            color
        } else {
            [255; 3]
        };
        let uv = quad.vertices.map(|[x, y, z]| match axis {
            1 if log_axis == 0 => [z as f32, x as f32],
            0 if log_axis == 2 => [y as f32, z as f32],
            2 if log_axis == 0 => [y as f32, x as f32],
            1 => [x as f32, z as f32],
            0 => [(if front { -z } else { z }) as f32, -(y as f32)],
            _ => [(if front { x } else { -x }) as f32, -(y as f32)],
        });
        self.fill(
            quad.vertices
                .map(|p| std::array::from_fn(|i| (p[i] + base[i] - origin[i]) as f32)),
            color.map(|v| (v as f32 * light).round() as u8),
            if mat.shape == Shape::Grass && axis != 1 {
                128
            } else {
                255
            },
            rect,
            uv,
        );
    }

    fn plant(&mut self, cell: [i32; 3], origin: [i32; 3], mat: &Material, name: &str) {
        let tile = tile_name(name, 1, true, 1);
        let rect = self.atlas.rect(&tile);
        let color = if rect[2] == 0 {
            mat.top
        } else if tile.contains("grass") || tile.contains("fern") || tile.ends_with("vine") {
            mat.top.map(|c| (c as f32 * 1.4).min(255.) as u8)
        } else {
            [255; 3]
        };
        let uv = [[0., 1.], [1., 1.], [1., 0.], [0., 0.]];
        let [x, y, z] = std::array::from_fn(|a| (cell[a] - origin[a]) as f32);
        let [west, east] = [x + 0.16, x + 0.84];
        let [north, south] = [z + 0.16, z + 0.84];
        let top = y + 1.;
        self.fill(
            [
                [west, y, north],
                [east, y, south],
                [east, top, south],
                [west, top, north],
            ],
            color,
            0,
            rect,
            uv,
        );
        self.fill(
            [
                [west, y, south],
                [east, y, north],
                [east, top, north],
                [west, top, south],
            ],
            color,
            0,
            rect,
            uv,
        );
    }
}
