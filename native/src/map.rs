//! Interactive top-down preview of real stored chunk samples.
//!
//! Camera coordinates are continuous chunks (X right, Z down). The selection
//! uses inclusive block or chunk bounds, and terrain requests use inclusive
//! chunk bounds. Projection uses one scale on both axes.

use crate::backend::{Preview, TerrainTile};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Key, PointerButton, Pos2, Rect, Sense, Stroke,
    StrokeKind, TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2,
};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) mod geography;
mod selection;
use selection::{SelectionEditor, paint_handles};

const MIN_CHUNK: i32 = -1_875_000;
const MAX_CHUNK: i32 = 1_874_999;
const MAX_REQUEST_AXIS: i32 = 20;
// A span of at most 19 means that even a view offset by a fractional chunk
// intersects at most 20 chunks on each axis.
const DETAIL_SPAN: f64 = 19.0;
const MAX_SPAN: f64 = 24_000_000.0;
const MIN_SPAN: f64 = 1.25;
const BLOCKS_PER_CHUNK: u32 = 16;
const MAX_DETAIL_SAMPLES: usize = 20 * 20 * 256;
const DETAIL_OVERLAY_MAX_SPAN: f64 = 30.0;
const DETAIL_FADE_SECONDS: f64 = 0.14;
const GRID_MIN_SPACING_PX: f64 = 10.0;
const GRID_MAX_LINES_PER_AXIS: i32 = 144;

#[derive(Clone, Copy, Debug)]
struct Camera {
    center: [f64; 2],
    span: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            center: [0.5, 0.5],
            span: 12.0,
        }
    }
}

impl Camera {
    fn scale(self, rect: Rect) -> f64 {
        f64::from(rect.width().max(rect.height()).max(1.0)) / self.span
    }

    fn screen_to_world(self, rect: Rect, point: Pos2) -> [f64; 2] {
        let scale = self.scale(rect);
        let d = point - rect.center();
        [
            self.center[0] + f64::from(d.x) / scale,
            self.center[1] + f64::from(d.y) / scale,
        ]
    }

    fn world_to_screen(self, rect: Rect, world: [f64; 2]) -> Pos2 {
        let center = rect.center();
        let scale = self.scale(rect);
        pos2(
            center.x + ((world[0] - self.center[0]) * scale) as f32,
            center.y + ((world[1] - self.center[1]) * scale) as f32,
        )
    }

    fn move_to(&mut self, world: [f64; 2]) {
        // Even the first and last legal block centers must be reachable.
        self.center = world.map(|p| {
            p.clamp(
                f64::from(MIN_CHUNK) + 0.5 / 16.,
                f64::from(MAX_CHUNK) + 15.5 / 16.,
            )
        });
    }

    fn dragged(self, rect: Rect, delta: Vec2) -> [f64; 2] {
        let scale = self.scale(rect);
        [
            self.center[0] - f64::from(delta.x) / scale,
            self.center[1] - f64::from(delta.y) / scale,
        ]
    }

    fn zoom(&mut self, steps: f32) {
        if steps.is_finite() {
            self.span = (self.span * 1.35_f64.powf(f64::from(-steps.clamp(-8.0, 8.0))))
                .clamp(MIN_SPAN, MAX_SPAN);
        }
    }

    fn visible(self, rect: Rect) -> [i32; 4] {
        let [left, top] = self.screen_to_world(rect, rect.min);
        let [right, bottom] = self.screen_to_world(rect, rect.max);
        [
            floor_chunk(left),
            floor_chunk(top),
            floor_chunk(right.ceil() - 1.0),
            floor_chunk(bottom.ceil() - 1.0),
        ]
    }

    fn world_rect(self, canvas: Rect, [x, z, end_x, end_z]: [i32; 4]) -> Rect {
        Rect::from_two_pos(
            self.world_to_screen(canvas, [f64::from(x), f64::from(z)]),
            self.world_to_screen(canvas, [f64::from(end_x) + 1.0, f64::from(end_z) + 1.0]),
        )
    }
}

fn floor_chunk(value: f64) -> i32 {
    (value.floor() as i32).clamp(MIN_CHUNK, MAX_CHUNK)
}

fn normalize(a: [i32; 2], b: [i32; 2]) -> [i32; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[0].max(b[0]),
        a[1].max(b[1]),
    ]
}

fn safe_size(size: Vec2) -> Vec2 {
    fn axis(v: f32) -> f32 {
        if v.is_finite() { v.max(1.0) } else { 420.0 }
    }
    vec2(axis(size.x), axis(size.y))
}

fn requested_axis(lo: i32, hi: i32) -> [i32; 2] {
    // At higher zoom levels include a small margin so nearby panning is smooth
    // while the new preview request runs. The backend limit remains strict.
    let available = MAX_REQUEST_AXIS - (hi - lo + 1);
    let margin = (available / 2).clamp(0, 2);
    [(lo - margin).max(MIN_CHUNK), (hi + margin).min(MAX_CHUNK)]
}

fn detail_sample_count([x, z, ex, ez]: [i32; 4], step: u32) -> usize {
    let n = (BLOCKS_PER_CHUNK / step) as usize;
    (ex - x + 1) as usize * (ez - z + 1) as usize * n * n
}

pub struct MapRaster {
    pub preview: Preview,
    rendered: Option<(u64, egui::ColorImage)>,
    bounds: [i32; 4],
    dimensions: [usize; 2],
}

impl MapRaster {
    pub(crate) fn rendered_image(&self) -> Option<&egui::ColorImage> {
        self.rendered.as_ref().map(|(_, image)| image)
    }

    pub fn read(
        atlas: &animatic_studio_engine::terrain::Atlas,
        bounds: [i32; 4],
        step: u32,
        (generation, colors): (u64, std::sync::Arc<MaterialColors>),
    ) -> Result<std::sync::Arc<Self>, String> {
        let mut raster = Self::new(Preview::read(atlas, bounds, step)?)
            .ok_or("Dimensions de carte invalides")?;
        raster.rendered = Some((generation, raster.color_image(&colors)));
        Ok(std::sync::Arc::new(raster))
    }

    fn new(preview: Preview) -> Option<Self> {
        let bounds = [
            preview.min_cx,
            preview.min_cz,
            preview.max_cx,
            preview.max_cz,
        ];
        let [x, z, ex, ez] = bounds;
        if bounds
            .iter()
            .any(|&v| !(MIN_CHUNK..=MAX_CHUNK).contains(&v))
            || !matches!(preview.step, 1 | 2 | 4)
        {
            return None;
        }
        let (w, h) = (ex - x + 1, ez - z + 1);
        if !(1..=MAX_REQUEST_AXIS).contains(&w)
            || !(1..=MAX_REQUEST_AXIS).contains(&h)
            || detail_sample_count(bounds, preview.step) > MAX_DETAIL_SAMPLES
        {
            return None;
        }
        let n = (BLOCKS_PER_CHUNK / preview.step) as usize;
        let dimensions = [w as usize * n, h as usize * n];
        if preview.cells.len() != dimensions[1]
            || preview.cells.iter().any(|row| row.len() != dimensions[0])
        {
            return None;
        }
        Some(Self {
            preview,
            rendered: None,
            bounds,
            dimensions,
        })
    }

    fn color_image(&self, colors: &MaterialColors) -> egui::ColorImage {
        let [w, h] = self.dimensions;
        let block_rows = (self.preview.block_cells.len() == h
            && self.preview.block_cells.iter().all(|row| row.len() == w))
        .then_some(&self.preview.block_cells);
        let prepared = prepare_block_swatches(&self.preview.block_palette, colors);
        let mut pixels = Vec::with_capacity(w * h * 3);
        for z in 0..h {
            for x in 0..w {
                let rgb = match &self.preview.cells[z][x] {
                    Some((height, kind)) => {
                        let biome = self
                            .preview
                            .biome_cells
                            .get(z)
                            .and_then(|row| row.get(x))
                            .copied()
                            .flatten()
                            .and_then(|id| self.preview.biome_palette.get(usize::from(id)));
                        let depth = self.preview.water.get(z * w + x).copied().unwrap_or(0);
                        let from_pack = block_rows
                            .and_then(|rows| rows[z][x])
                            .and_then(|id| prepared.get(usize::from(id)))
                            .copied()
                            .flatten();
                        let rgb = if let Some(rgb) = from_pack
                            && kind == "water"
                            && matches!(
                                self.block_id_at(x, z),
                                Some("minecraft:water" | "minecraft:bubble_column")
                            )
                            && let Some(tint) = biome.and_then(|id| colors.water.get(id))
                        {
                            relief::pack_water(rgb, *tint, depth)
                        } else {
                            match from_pack {
                                Some(rgb)
                                    if matches!(kind.as_ref(), "water" | "grass" | "leaves") =>
                                {
                                    relief::tint(
                                        rgb,
                                        terrain_color(
                                            kind,
                                            self.block_id_at(x, z),
                                            biome.map(String::as_str),
                                            depth,
                                        ),
                                        kind,
                                    )
                                }
                                Some(rgb) => rgb,
                                None => terrain_color(
                                    kind,
                                    self.block_id_at(x, z),
                                    biome.map(String::as_str),
                                    depth,
                                ),
                            }
                        };
                        shade_rgb(
                            rgb,
                            relief(&self.preview.cells, x, z, *height, self.preview.step),
                        )
                    }
                    // No invented relief for absent chunks or empty columns.
                    None => {
                        let n = (BLOCKS_PER_CHUNK / self.preview.step) as usize;
                        // World-aligned even when the preview shifts between requests.
                        if (self.bounds[0] + self.bounds[1] + (x / n) as i32 + (z / n) as i32)
                            .rem_euclid(2)
                            == 0
                        {
                            [27, 35, 38]
                        } else {
                            [30, 40, 42]
                        }
                    }
                };
                pixels.extend_from_slice(&rgb);
            }
        }
        egui::ColorImage::from_rgb(self.dimensions, &pixels)
    }

    fn sample_index(&self, world: [f64; 2]) -> Option<[usize; 2]> {
        position_sample(self.bounds, world, self.dimensions)
    }

    fn sample(&self, world: [f64; 2]) -> Option<(i32, &str)> {
        let [x, z] = self.sample_index(world)?;
        let (height, kind) = self.preview.cells[z][x].as_ref()?;
        Some((*height, kind.as_ref()))
    }

    fn block_id(&self, world: [f64; 2]) -> Option<&str> {
        let [x, z] = self.sample_index(world)?;
        self.preview.cells[z][x].as_ref()?;
        self.block_id_at(x, z)
    }
    fn block_id_at(&self, x: usize, z: usize) -> Option<&str> {
        let source = self.preview.block_cells.get(z)?.get(x)?.as_ref()?;
        self.preview
            .block_palette
            .get(usize::from(*source))
            .map(String::as_str)
            .filter(|s| valid_block_name(s))
    }
}

fn position_sample(bounds: [i32; 4], world: [f64; 2], size: [usize; 2]) -> Option<[usize; 2]> {
    let [x, z, ex, ez] = bounds;
    let [w, h] = size;
    let px = ((world[0] - f64::from(x)) * w as f64 / f64::from(ex - x + 1)).floor();
    let pz = ((world[1] - f64::from(z)) * h as f64 / f64::from(ez - z + 1)).floor();
    (px >= 0.0 && pz >= 0.0 && px < w as f64 && pz < h as f64).then_some([px as usize, pz as usize])
}

mod frames;
pub use frames::Frames;
mod relief;

pub(crate) fn stage_swatch(kind: &str, block: Option<&str>, biome: Option<&str>) -> [u8; 3] {
    relief::terrain_color(kind, block, biome, 0)
}
use relief::{relief, terrain_color};

fn shade_rgb(rgb: [u8; 3], light: f64) -> [u8; 3] {
    rgb.map(|p| (f64::from(p) * light).clamp(0.0, 255.0) as u8)
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialColors {
    pub blocks: BTreeMap<String, [u8; 3]>,
    pub water: BTreeMap<String, [u8; 3]>,
}

impl MaterialColors {
    pub fn len(&self) -> usize {
        self.blocks.len() + self.water.len()
    }

    #[cfg(test)]
    fn from<const N: usize>(blocks: [(String, [u8; 3]); N]) -> Self {
        Self {
            blocks: blocks.into(),
            ..Default::default()
        }
    }
}
const MAX_MATERIAL_COLORS: usize = 16_384;
const MAX_TILE_MATERIAL_NAMES_BYTES: usize = 8 * 1024;
const BLOCK_UNKNOWN: u16 = u16::MAX;

pub(crate) fn valid_block_name(id: &str) -> bool {
    id.len() <= 192
        && id.split_once(':').is_some_and(|(namespace, name)| {
            !namespace.is_empty()
                && !name.is_empty()
                && !matches!(namespace, "." | "..")
                && name.split('/').all(|part| !matches!(part, "" | "." | ".."))
                && namespace.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'.' | b'-')
                })
                && name.bytes().all(|b| {
                    b.is_ascii_lowercase()
                        || b.is_ascii_digit()
                        || matches!(b, b'_' | b'.' | b'-' | b'/')
                })
        })
}

fn prepare_block_swatches(palette: &[String], colors: &MaterialColors) -> Vec<Option<[u8; 3]>> {
    palette
        .iter()
        .map(|name| colors.blocks.get(name).copied())
        .collect()
}

struct DetailTexture {
    bounds: [i32; 4],
    step: u32,
    texture: TextureHandle,
}

struct DetailTransition {
    texture: Option<DetailTexture>,
    since: f64,
}

fn swatch(kind: &str) -> [u8; 3] {
    match kind {
        "grass" => [106, 157, 83],
        "leaves" => [53, 117, 71],
        "water" => [54, 112, 167],
        "sand" => [217, 198, 139],
        "dirt" => [146, 110, 75],
        "wood" => [157, 123, 81],
        "stone" => [149, 154, 155],
        "snow" => [219, 234, 237],
        "lava" => [231, 110, 53],
        "glass" => [163, 209, 211],
        _ => [116, 121, 112],
    }
}

const TILE_PIXELS: usize = 16;
const MAX_TERRAIN_LEVEL: u8 = 18;
const TILE_CACHE_CAPACITY: usize = 640;
// Shared by shaded pixels, the single active GPU variant, and the categorical index.
const TILE_CACHE_IMAGE_BUDGET: usize = 32 * 1024 * 1024;
const MAX_VISIBLE_FINE_TILES: usize = 441;
const MAX_TEXTURE_UPLOADS_PER_FRAME: usize = 12;
const BIOME_EMPTY: u16 = u16::MAX;
const BIOME_UNKNOWN: u16 = u16::MAX - 1;
const UNKNOWN_BIOME_RGB: [u8; 3] = [91, 94, 103];
const SEALED_BACKGROUND: [u8; 3] = [25, 33, 36];
/// Tile X and Z, level, and the block stride inside each chunk at level zero.
/// 16 means ordinary mip sampling; 4, 2 and 1 mean dense sampling at level zero.
pub type TerrainKey = (i32, i32, u8, u8);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MapQuality {
    Eco,
    #[default]
    Balanced,
    Detail,
}

impl MapQuality {
    fn cache_bounds(self) -> (usize, usize) {
        match self {
            Self::Eco => (320, 12 * 1024 * 1024),
            Self::Balanced => (TILE_CACHE_CAPACITY, TILE_CACHE_IMAGE_BUDGET),
            Self::Detail => (1024, 80 * 1024 * 1024),
        }
    }

    fn upload_limit(self) -> usize {
        match self {
            Self::Eco => 6,
            Self::Balanced => MAX_TEXTURE_UPLOADS_PER_FRAME,
            Self::Detail => 16,
        }
    }

    fn target_coarse_samples(self, window: f64) -> f64 {
        match self {
            Self::Eco => (window / 9.0).clamp(28.0, 80.0),
            Self::Balanced => (window / 6.0).clamp(40.0, 128.0),
            Self::Detail => (window / 4.0).clamp(60.0, 192.0),
        }
    }

    fn overview_stride(self, longest: i32) -> Option<u8> {
        match self {
            Self::Eco if longest <= 64 => Some(4),
            Self::Balanced if longest <= 48 => Some(1),
            Self::Balanced if longest <= 96 => Some(2),
            Self::Balanced if longest <= 320 => Some(4),
            Self::Detail if longest <= 80 => Some(1),
            Self::Detail if longest <= 256 => Some(2),
            Self::Detail if longest <= 384 => Some(4),
            _ => None,
        }
    }

    fn close_stride(self, span: f64) -> u32 {
        match self {
            Self::Eco if span <= 6.0 => 2,
            Self::Balanced | Self::Detail => 1,
            _ => 4,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct PlanKey {
    visible: [i32; 4],
    level: u8,
    detail: Option<u8>,
    quality: MapQuality,
}

struct TerrainPlan {
    key: PlanKey,
    targets: Vec<TerrainKey>,
}

/// A validated tile never keeps unbounded material strings: only packed pixels and counters.
pub struct Prepared {
    tile: SurfaceTile,
    pub block_palette: Vec<String>,
    pub biome_palette: Vec<String>,
    pub unreadable_chunks: u32,
    pub invalid_regions: u32,
    pub sampling_limited_cells: u32,
}
impl Prepared {
    pub fn read(
        atlas: &animatic_studio_engine::terrain::Atlas,
        key: TerrainKey,
    ) -> Result<Box<Self>, String> {
        let raw = TerrainTile::read(atlas, key)?;
        Ok(Box::new(Self {
            block_palette: raw.block_palette.clone(),
            biome_palette: raw.biome_palette.clone(),
            unreadable_chunks: raw.unreadable_chunks,
            invalid_regions: raw.invalid_regions,
            sampling_limited_cells: raw.sampling_limited_cells,
            tile: SurfaceTile::new(raw, 0).ok_or("Dimensions de tuile invalides")?,
        }))
    }
}

struct SurfaceTile {
    heights: Vec<i16>,
    step: u32,
    bounds: [i32; 4],
    image: Option<egui::ColorImage>,
    texture: Option<TextureHandle>,
    texture_is_biome: bool,
    texture_is_height: bool,
    texture_color_generation: u64,
    biomes: Option<BiomeLayer>,
    materials: Option<MaterialLayer>,
    water_depth: Vec<u8>,
    populated: usize,
    image_bytes: usize,
    last_used: u64,
    uploaded_at: Option<f64>,
}

struct MaterialLayer {
    side: usize,
    ids: Vec<u16>,
    shade: Vec<u8>,
    palette: Vec<String>,
}

impl MaterialLayer {
    fn recolor(&self, image: &mut egui::ColorImage, colors: &MaterialColors, tile: &SurfaceTile) {
        let swatches = prepare_block_swatches(&self.palette, colors);
        if swatches.iter().all(Option::is_none) {
            return;
        }
        for (i, pixel) in image.pixels_mut().iter_mut().enumerate() {
            if let Some(rgb) = swatches.get(usize::from(self.ids[i])).copied().flatten() {
                let light = f64::from(self.shade[i]) / 128.;
                let id = &self.palette[usize::from(self.ids[i])];
                if matches!(id.as_str(), "minecraft:water" | "minecraft:bubble_column")
                    && let Some(tint) = tile
                        .biomes
                        .as_ref()
                        .and_then(|b| b.name_at(i % self.side, i / self.side))
                        .and_then(|name| colors.water.get(name))
                {
                    let depth = tile.water_depth.get(i).copied().unwrap_or(0);
                    let [r, g, b] = shade_rgb(relief::pack_water(rgb, *tint, depth), light);
                    *pixel = Color32::from_rgb(r, g, b);
                    continue;
                }
                let kind = match id.as_str() {
                    "minecraft:water"
                    | "minecraft:seagrass"
                    | "minecraft:kelp"
                    | "minecraft:tall_seagrass"
                    | "minecraft:kelp_plant"
                    | "minecraft:bubble_column" => "water",
                    "minecraft:grass_block"
                    | "minecraft:short_grass"
                    | "minecraft:tall_grass"
                    | "minecraft:fern"
                    | "minecraft:large_fern" => "grass",
                    v if v.ends_with("_leaves") && v != "minecraft:cherry_leaves" => "leaves",
                    _ => "",
                };
                let rgb = if !kind.is_empty() {
                    let [r, g, b, _] = pixel.to_array();
                    relief::tint(
                        rgb,
                        [r, g, b].map(|c| (f64::from(c) / light.max(0.1)).round().min(255.) as u8),
                        kind,
                    )
                } else {
                    rgb
                };
                let [r, g, b] = shade_rgb(rgb, light);
                *pixel = Color32::from_rgb(r, g, b);
            }
        }
    }

    fn name_at(&self, x: usize, z: usize) -> Option<&str> {
        self.palette
            .get(usize::from(self.ids[z * self.side + x]))
            .map(String::as_str)
    }

    fn bytes(&self) -> usize {
        self.ids.capacity() * std::mem::size_of::<u16>()
            + self.shade.capacity()
            + self.palette.capacity() * std::mem::size_of::<String>()
            + self.palette.iter().map(String::capacity).sum::<usize>()
    }
}

struct MaterialBuilder<'a> {
    rows: &'a [Vec<Option<u16>>],
    source: &'a [String],
    layer: MaterialLayer,
    translated: BTreeMap<u16, u16>,
    name_bytes: usize,
}

impl<'a> MaterialBuilder<'a> {
    fn new(height: usize, rows: &'a [Vec<Option<u16>>], source: &'a [String]) -> Option<Self> {
        if source.is_empty() || rows.len() != height || rows.iter().any(|row| row.len() != height) {
            return None;
        }
        let count = height * height;
        Some(Self {
            rows,
            source,
            layer: MaterialLayer {
                side: height,
                ids: Vec::with_capacity(count),
                shade: Vec::with_capacity(count),
                palette: Vec::new(),
            },
            translated: BTreeMap::new(),
            name_bytes: 0,
        })
    }

    fn push(&mut self, x: usize, z: usize, light: Option<f64>) {
        let id = self.rows[z][x]
            .filter(|_| light.is_some())
            .map_or(BLOCK_UNKNOWN, |raw| {
                *self.translated.entry(raw).or_insert_with(|| {
                    let Some(name) = self
                        .source
                        .get(usize::from(raw))
                        .filter(|n| valid_block_name(n))
                    else {
                        return BLOCK_UNKNOWN;
                    };
                    let bytes = name.len() + std::mem::size_of::<String>();
                    if self.name_bytes + bytes > MAX_TILE_MATERIAL_NAMES_BYTES {
                        return BLOCK_UNKNOWN;
                    }
                    self.name_bytes += bytes;
                    let id = self.layer.palette.len() as u16;
                    self.layer.palette.push(name.clone());
                    id
                })
            });
        self.layer.ids.push(id);
        self.layer
            .shade
            .push((light.unwrap_or(0.0) * 128.0).round() as u8);
    }

    fn finish(mut self) -> Option<MaterialLayer> {
        if self.layer.palette.is_empty() {
            return None;
        }
        self.layer.palette.shrink_to_fit();
        Some(self.layer)
    }
}

struct BiomeSwatch {
    name: String,
    rgb: [u8; 3],
}

struct BiomeLayer {
    side: usize,
    ids: Vec<u16>,
    palette: Vec<BiomeSwatch>,
}

impl BiomeLayer {
    fn image(&self) -> egui::ColorImage {
        let mut pixels = Vec::with_capacity(self.ids.len() * 3);
        for id in &self.ids {
            let rgb = match *id {
                BIOME_EMPTY => SEALED_BACKGROUND,
                idx => self
                    .palette
                    .get(usize::from(idx))
                    .map_or(UNKNOWN_BIOME_RGB, |b| b.rgb),
            };
            pixels.extend_from_slice(&rgb);
        }
        egui::ColorImage::from_rgb([self.side; 2], &pixels)
    }

    fn name_at(&self, x: usize, z: usize) -> Option<&str> {
        if x >= self.side || z >= self.side {
            return None;
        }
        self.palette
            .get(usize::from(self.ids[z * self.side + x]))
            .map(|v| v.name.as_str())
    }

    fn bytes(&self) -> usize {
        self.ids.capacity() * std::mem::size_of::<u16>()
            + self.palette.capacity() * std::mem::size_of::<BiomeSwatch>()
            + self
                .palette
                .iter()
                .map(|b| b.name.capacity())
                .sum::<usize>()
    }
}

fn biome_rgb(id: &str) -> [u8; 3] {
    if let Some(biome) = id.strip_prefix("minecraft:") {
        let rgb = match biome {
            "ocean" | "deep_ocean" => [45, 80, 146],
            "cold_ocean" | "deep_cold_ocean" => [61, 93, 159],
            "frozen_ocean" | "deep_frozen_ocean" | "frozen_river" => [146, 196, 232],
            "lukewarm_ocean" | "deep_lukewarm_ocean" => [45, 137, 170],
            "warm_ocean" => [49, 172, 173],
            "river" => [69, 140, 212],
            "beach" => [220, 207, 142],
            "snowy_beach" => [210, 218, 198],
            "stony_shore" | "stony_peaks" => [149, 148, 143],
            "plains" | "sunflower_plains" => [139, 179, 84],
            "forest" | "flower_forest" => [71, 139, 73],
            "birch_forest" | "old_growth_birch_forest" => [99, 164, 112],
            "dark_forest" => [46, 99, 63],
            "pale_garden" => [136, 155, 141],
            "taiga" | "old_growth_pine_taiga" | "old_growth_spruce_taiga" => [72, 131, 127],
            "snowy_taiga" => [133, 186, 183],
            "jungle" | "sparse_jungle" | "bamboo_jungle" => [57, 162, 85],
            "swamp" => [93, 115, 77],
            "mangrove_swamp" => [73, 123, 95],
            "meadow" => [120, 194, 131],
            "cherry_grove" => [226, 151, 188],
            "snowy_plains" | "ice_spikes" | "snowy_slopes" | "grove" => [211, 227, 231],
            "frozen_peaks" | "jagged_peaks" => [184, 209, 229],
            "windswept_hills" | "windswept_forest" | "windswept_gravelly_hills" => [117, 145, 123],
            "desert" => [226, 191, 107],
            "savanna" | "savanna_plateau" | "windswept_savanna" => [178, 163, 79],
            "badlands" | "eroded_badlands" | "wooded_badlands" => [198, 129, 83],
            "mushroom_fields" => [165, 119, 181],
            "deep_dark" => [44, 80, 92],
            "lush_caves" => [101, 147, 84],
            "dripstone_caves" => [163, 124, 101],
            "nether_wastes" => [153, 71, 65],
            "basalt_deltas" => [109, 111, 121],
            "soul_sand_valley" => [150, 117, 99],
            "crimson_forest" => [191, 71, 81],
            "warped_forest" => [46, 156, 162],
            "the_end" | "end_highlands" | "end_midlands" | "end_barrens" | "small_end_islands" => {
                [184, 179, 140]
            }
            _ => [0; 3],
        };
        if rgb != [0; 3] {
            return rgb;
        }
    }
    // Categorical fallback for modded/new IDs. Stable across all tiles, zooms and runs.
    let stable = id.bytes().fold(2_166_136_261_u32, |acc, b| {
        (acc ^ u32::from(b)).wrapping_mul(16_777_619)
    });
    let lo = 67 + ((stable >> 9) % 46) as u8;
    let mid = 112 + ((stable >> 17) % 56) as u8;
    let hi = 172 + ((stable >> 24) % 46) as u8;
    match stable % 6 {
        0 => [hi, mid, lo],
        1 => [mid, hi, lo],
        2 => [lo, hi, mid],
        3 => [lo, mid, hi],
        4 => [mid, lo, hi],
        _ => [hi, lo, mid],
    }
}

fn tile_pixels((_, _, level, stride): TerrainKey) -> Option<usize> {
    match (level, stride) {
        (0, 1 | 2 | 4) => Some(TILE_PIXELS * BLOCKS_PER_CHUNK as usize / usize::from(stride)),
        (0..=MAX_TERRAIN_LEVEL, 16) => Some(TILE_PIXELS),
        _ => None,
    }
}

fn tile_bounds(key: TerrainKey) -> Option<[i32; 4]> {
    tile_pixels(key)?;
    let (x, z, level, _) = key;
    let side = (TILE_PIXELS as i32) << level;
    let x = x.checked_mul(side)?;
    let z = z.checked_mul(side)?;
    let last_x = x.checked_add(side - 1)?;
    let last_z = z.checked_add(side - 1)?;
    (x <= MAX_CHUNK && last_x >= MIN_CHUNK && z <= MAX_CHUNK && last_z >= MIN_CHUNK)
        .then_some([x, z, last_x, last_z])
}

fn intersection(a: [i32; 4], b: [i32; 4]) -> Option<[i32; 4]> {
    let c = [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ];
    (c[0] <= c[2] && c[1] <= c[3]).then_some(c)
}

impl SurfaceTile {
    fn surface_image(&self, colors: &MaterialColors) -> Option<egui::ColorImage> {
        let mut image = self.image.clone()?;
        if !colors.blocks.is_empty()
            && let Some(layer) = &self.materials
        {
            layer.recolor(&mut image, colors, self);
        }
        Some(image)
    }

    fn new(tile: TerrainTile, last_used: u64) -> Option<Self> {
        let key = (tile.tile_x, tile.tile_z, tile.level, tile.detail_blocks);
        let bounds = tile_bounds(key)?;
        let pixel_side = tile_pixels(key)?;
        if [tile.min_cx, tile.min_cz] != [bounds[0], bounds[1]]
            || tile.step_chunks != 1u32 << tile.level
            || tile.cells.len() != pixel_side
            || tile.cells.iter().any(|r| r.len() != pixel_side)
        {
            return None;
        }
        let mut pixels = Vec::with_capacity(pixel_side * pixel_side * 3);
        let mut heights = Vec::with_capacity(pixel_side * pixel_side);
        let mut biome_ids = Vec::with_capacity(pixel_side * pixel_side);
        let mut biome_palette = Vec::<BiomeSwatch>::new();
        let mut translated = BTreeMap::<u16, u16>::new();
        let biome_rows = (tile.biome_cells.len() == pixel_side
            && tile.biome_cells.iter().all(|r| r.len() == pixel_side))
        .then_some(&tile.biome_cells);
        let mut materials =
            MaterialBuilder::new(pixel_side, &tile.block_cells, &tile.block_palette);
        let mut populated = 0;
        for (z, row) in tile.cells.iter().enumerate() {
            for (x, cell) in row.iter().enumerate() {
                let rgb = match cell {
                    None => {
                        heights.push(i16::MIN);
                        biome_ids.push(BIOME_EMPTY);
                        if let Some(builder) = &mut materials {
                            builder.push(x, z, None);
                        }
                        SEALED_BACKGROUND
                    }
                    Some((y, kind)) => {
                        heights.push(i16::try_from(*y).unwrap_or(i16::MIN));
                        populated += 1;
                        let source_id = biome_rows.and_then(|rows| rows[z][x]);
                        let code = source_id.map_or(BIOME_UNKNOWN, |source| {
                            *translated.entry(source).or_insert_with(|| {
                                let Some(name) =
                                    tile.biome_palette.get(usize::from(source)).filter(|s| {
                                        !s.is_empty()
                                            && s.len() <= 192
                                            && !s.chars().any(char::is_control)
                                    })
                                else {
                                    return BIOME_UNKNOWN;
                                };
                                if biome_palette.len() >= 512 {
                                    return BIOME_UNKNOWN;
                                }
                                let next = biome_palette.len() as u16;
                                biome_palette.push(BiomeSwatch {
                                    name: name.clone(),
                                    rgb: biome_rgb(name),
                                });
                                next
                            })
                        });
                        biome_ids.push(code);
                        let light = relief(
                            &tile.cells,
                            x,
                            z,
                            *y,
                            tile.step_chunks * u32::from(tile.detail_blocks),
                        );
                        let biome =
                            source_id.and_then(|id| tile.biome_palette.get(usize::from(id)));
                        let block = tile
                            .block_cells
                            .get(z)
                            .and_then(|row| row.get(x))
                            .copied()
                            .flatten()
                            .and_then(|id| tile.block_palette.get(usize::from(id)));
                        let depth = tile.water.get(z * pixel_side + x).copied().unwrap_or(0);
                        if let Some(builder) = &mut materials {
                            builder.push(x, z, Some(light));
                        }
                        shade_rgb(
                            terrain_color(
                                kind,
                                block.map(String::as_str),
                                biome.map(String::as_str),
                                depth,
                            ),
                            light,
                        )
                    }
                };
                pixels.extend_from_slice(&rgb);
            }
        }
        let image = (populated > 0).then(|| egui::ColorImage::from_rgb([pixel_side; 2], &pixels));
        let biomes = (populated > 0).then_some(BiomeLayer {
            side: pixel_side,
            ids: biome_ids,
            palette: biome_palette,
        });
        let materials = materials.and_then(MaterialBuilder::finish);
        if populated == 0 {
            heights = Vec::new();
        }
        let image_bytes = heights.capacity() * 2
            + tile.water.capacity()
            + image.as_ref().map_or(0, |p| p.pixels().len() * 8)
            + biomes.as_ref().map_or(0, BiomeLayer::bytes)
            + materials.as_ref().map_or(0, MaterialLayer::bytes);
        Some(Self {
            bounds,
            heights,
            step: tile.step_chunks * u32::from(tile.detail_blocks),
            image,
            texture: None,
            texture_is_biome: false,
            texture_is_height: false,
            texture_color_generation: 0,
            biomes,
            materials,
            water_depth: tile.water,
            populated,
            image_bytes,
            last_used,
            uploaded_at: None,
        })
    }
}

struct PanDrag {
    origin: Pos2,
    camera: Camera,
}

pub struct MapViewport {
    camera: Camera,
    size: Vec2,
    extent: Option<[i32; 4]>,
    overview: Vec<[i32; 2]>,
    tiles: BTreeMap<TerrainKey, SurfaceTile>,
    tile_image_bytes: usize,
    terrain_plan: RefCell<Option<TerrainPlan>>,
    #[cfg(test)]
    planner_builds: std::cell::Cell<usize>,
    quality: MapQuality,
    world_detail: bool,
    biome_view: bool,
    elevation: bool,
    material_colors: std::sync::Arc<MaterialColors>,
    material_generation: u64,
    frame_id: u64,
    terrain_last_frame: (usize, usize),
    terrain_hd_last_frame: (usize, usize),
    show_grid: bool,
    fg_side: i32,
    fg_editing: bool,
    pub(crate) footprints: Vec<([i32; 4], bool)>,
    volumes: Vec<[i32; 6]>,
    keep_inside: bool,
    fg_tiles: BTreeSet<(i32, i32)>,
    raster: Option<std::sync::Arc<MapRaster>>,
    texture: Option<DetailTexture>,
    previous_texture: Option<DetailTransition>,
    texture_dirty: bool,
    selection_editor: SelectionEditor,
    geography: geography::Geography,
    pan: Option<PanDrag>,
    hover_world: Option<[f64; 2]>,
}

impl Default for MapViewport {
    fn default() -> Self {
        Self {
            camera: Camera::default(),
            size: vec2(720.0, 560.0),
            extent: None,
            overview: Vec::new(),
            tiles: BTreeMap::new(),
            tile_image_bytes: 0,
            terrain_plan: RefCell::new(None),
            #[cfg(test)]
            planner_builds: std::cell::Cell::new(0),
            quality: MapQuality::Balanced,
            world_detail: true,
            biome_view: false,
            elevation: false,
            material_colors: Default::default(),
            material_generation: 0,
            frame_id: 0,
            terrain_last_frame: (0, 0),
            terrain_hd_last_frame: (0, 0),
            show_grid: true,
            fg_side: 1,
            fg_editing: false,
            footprints: Vec::new(),
            volumes: Vec::new(),
            keep_inside: false,
            fg_tiles: BTreeSet::new(),
            raster: None,
            texture: None,
            previous_texture: None,
            texture_dirty: false,
            selection_editor: SelectionEditor::default(),
            geography: Default::default(),
            pan: None,
            hover_world: None,
        }
    }
}

impl MapViewport {
    /// Set explicit inclusive block bounds or switch back to chunk selection.
    /// Any in-progress selection gesture is cancelled.
    pub fn set_block_selection(&mut self, enabled: bool, bounds: Option<[i32; 4]>) {
        self.selection_editor.set_blocks(enabled, bounds);
    }

    pub(crate) fn set_geography(&mut self, overlay: geography::Overlay) {
        self.geography.set(overlay);
    }

    pub(crate) fn take_geography(&mut self) -> Option<geography::Action> {
        self.geography.take()
    }

    pub fn block_bounds(&self) -> Option<[i32; 4]> {
        self.selection_editor.block_bounds()
    }

    pub fn visible_bounds(&self) -> [i32; 4] {
        self.camera
            .visible(Rect::from_min_size(Pos2::ZERO, self.size))
    }

    pub fn detailed(&self) -> bool {
        self.camera.span <= DETAIL_SPAN
    }

    pub fn set_overview(&mut self, extent: Option<[i32; 4]>, regions: Vec<[i32; 2]>) {
        self.extent = extent;
        self.overview = regions;
        self.overview.sort_unstable();
        *self.terrain_plan.get_mut() = None;
    }

    pub fn terrain_stats(&self) -> (usize, usize) {
        self.terrain_last_frame
    }
    pub(crate) fn home_preview(&self) -> Option<&egui::ColorImage> {
        self.raster
            .as_ref()
            .and_then(|r| r.rendered_image())
            .or_else(|| {
                let bounds = self.visible_bounds();
                self.tiles
                    .values()
                    .filter(|t| t.populated > 0 && intersection(t.bounds, bounds).is_some())
                    .max_by_key(|t| (t.last_used, t.populated))
                    .and_then(|t| t.image.as_ref())
            })
    }

    pub fn terrain_tiles_loaded(&self) -> usize {
        self.tiles.len()
    }
    pub fn terrain_hd_stats(&self) -> (usize, usize) {
        self.terrain_hd_last_frame
    }
    pub fn set_map_quality(&mut self, quality: MapQuality) {
        if self.quality != quality {
            self.quality = quality;
            *self.terrain_plan.get_mut() = None;
            self.ensure_tile_budget(0, 0);
        }
    }

    pub fn set_world_detail(&mut self, enabled: bool) {
        self.world_detail = enabled;
    }

    pub fn elevation(&self) -> bool {
        self.elevation
    }
    pub fn set_elevation(&mut self, enabled: bool) {
        self.elevation = enabled;
        self.texture_dirty = self.raster.is_some();
        self.previous_texture = None;
    }
    pub fn set_biome_view(&mut self, enabled: bool) {
        if enabled && self.elevation {
            self.set_elevation(false);
        }
        self.biome_view = enabled;
    }

    /// Palette data comes from the user's selected assets, not from cached world pixels.
    /// A generation change recolors only visible textures and leaves the previous frame in place.
    pub fn set_material_colors(&mut self, colors: MaterialColors) {
        let accept = |input: BTreeMap<String, [u8; 3]>, limit| {
            input
                .into_iter()
                .filter(|(id, _)| valid_block_name(id))
                .take(limit)
                .collect()
        };
        let accepted = MaterialColors {
            blocks: accept(colors.blocks, MAX_MATERIAL_COLORS),
            water: accept(colors.water, 1024),
        };
        if *self.material_colors != accepted {
            self.material_colors = std::sync::Arc::new(accepted);
            self.material_generation = self.material_generation.wrapping_add(1);
            if self.raster.is_some() {
                self.texture_dirty = true;
            }
        }
    }

    fn hovered_tile(&self, world: [f64; 2]) -> Option<&SurfaceTile> {
        let want_fine = self
            .extent
            .and_then(|e| intersection(e, self.visible_bounds()))
            .and_then(|b| self.detail_stride(b))
            .is_some();
        let (_, chosen) = self
            .tiles
            .iter()
            .filter(|(k, t)| {
                (k.3 == 16 || want_fine)
                    && position_sample(t.bounds, world, [1, 1]).is_some()
                    && (t.populated == 0
                        || (t.texture.is_some()
                            && self.biome_view == t.texture_is_biome
                            && self.elevation == t.texture_is_height))
            })
            .min_by_key(|(k, _)| (k.2, k.3))?;
        Some(chosen)
    }

    pub fn hovered_biome(&self) -> Option<&str> {
        let world = self.hover_world?;
        if !self.biome_view
            && self.detailed()
            && let Some(local) = &self.raster
            && let Some([x, z]) = local.sample_index(world)
        {
            let id = local.preview.biome_cells.get(z)?.get(x)?.as_ref()?;
            return local
                .preview
                .biome_palette
                .get(usize::from(*id))
                .map(String::as_str);
        }
        let chosen = self.hovered_tile(world)?;
        let layer = chosen.biomes.as_ref()?;
        let [x, z] = position_sample(chosen.bounds, world, [layer.side; 2])?;
        layer.name_at(x, z)
    }

    pub fn hovered_block_id(&self) -> Option<&str> {
        if self.biome_view {
            return None;
        }
        let world = self.hover_world?;
        if self.detailed()
            && let Some(local) = &self.raster
            && local.sample_index(world).is_some()
            && self.texture.is_some()
        {
            return local.block_id(world);
        }
        let chosen = self.hovered_tile(world)?;
        let layer = chosen.materials.as_ref()?;
        let [x, z] = position_sample(chosen.bounds, world, [layer.side; 2])?;
        layer.name_at(x, z)
    }

    fn detail_stride(&self, painted_world: [i32; 4]) -> Option<u8> {
        if !self.world_detail {
            return None;
        }
        // Use the area that actually intersects the world's stored extent. The fit
        // camera's width includes letterboxing on a wide window and is often >320.
        let [x, z, ex, ez] = painted_world;
        let longest = (ex - x + 1).max(ez - z + 1);
        self.quality.overview_stride(longest)
    }

    fn tile_level(&self) -> u8 {
        let longest = f64::from(self.size.x.max(self.size.y));
        let target = self.quality.target_coarse_samples(longest);
        (self.camera.span / target)
            .max(1.)
            .log2()
            .ceil()
            .clamp(0., f64::from(MAX_TERRAIN_LEVEL)) as u8
    }

    fn known_region_intersects(&self, bounds: [i32; 4]) -> bool {
        // Empty inventory can mean the index exceeded its reporting limit.
        // Do not mistake omitted metadata for a world without terrain.
        if self.overview.is_empty() {
            return true;
        }
        let [x1, z1, x2, z2] = bounds.map(|v| v.div_euclid(32));
        let i = self.overview.partition_point(|r| r[0] < x1);
        self.overview[i..]
            .iter()
            .take_while(|r| r[0] <= x2)
            .any(|r| (z1..=z2).contains(&r[1]))
    }

    fn keys_at(&self, vis: [i32; 4], level: u8, detail_blocks: u8) -> Vec<TerrainKey> {
        let side = (TILE_PIXELS as i32) << level;
        let [x, z, ex, ez] = vis.map(|v| v.div_euclid(side));
        let mut out = Vec::new();
        for tz in z..=ez {
            for tx in x..=ex {
                let key = (tx, tz, level, detail_blocks);
                if tile_bounds(key)
                    .and_then(|b| intersection(b, vis))
                    .is_some_and(|b| self.known_region_intersects(b))
                {
                    out.push(key);
                }
            }
        }
        let center = self.camera.center;
        let dist = |key: TerrainKey| {
            let dx = (f64::from(key.0) + 0.5) * f64::from(side) - center[0];
            let dz = (f64::from(key.1) + 0.5) * f64::from(side) - center[1];
            dx * dx + dz * dz
        };
        out.sort_by(|a, b| dist(*a).total_cmp(&dist(*b)).then(a.cmp(b)));
        out
    }

    /// Recompute geometry only after movement/zoom changes the visible chunk bounds.
    /// On tile completion, simply filter the saved first-paint order against the cache.
    pub fn terrain_requests(&self) -> Vec<TerrainKey> {
        if self.detailed() && !self.biome_view {
            return Vec::new();
        }
        let Some(visible) = self
            .extent
            .and_then(|e| intersection(e, self.visible_bounds()))
        else {
            return Vec::new();
        };
        let level = self.tile_level();
        let detail = self.detail_stride(visible);
        let key = PlanKey {
            visible,
            level,
            detail,
            quality: self.quality,
        };
        let mut memo = self.terrain_plan.borrow_mut();
        if memo.as_ref().is_none_or(|p| p.key != key) {
            let normal = self.keys_at(visible, level, 16);
            let mut targets = if normal.len() > 5 && level < MAX_TERRAIN_LEVEL {
                self.keys_at(visible, (level + 2).min(MAX_TERRAIN_LEVEL), 16)
            } else {
                Vec::new()
            };
            // The coarse layer is complete, never cropped to an HD work budget.
            targets.extend(normal);
            if let Some(stride) = detail {
                let cap = if self.quality == MapQuality::Detail {
                    625
                } else {
                    MAX_VISIBLE_FINE_TILES
                };
                let mut fine = self.keys_at(visible, 0, stride);
                fine.truncate(cap);
                // Cover the full extent coarsely, then refine the focus while outer tiles load.
                if level == 0 && targets.len() > 5 && fine.len() > 2 {
                    let at = targets.len().saturating_sub(fine.len()) + 2;
                    if at <= targets.len() {
                        targets.splice(at..at, fine.drain(..2));
                    }
                }
                targets.extend(fine);
            }
            *memo = Some(TerrainPlan { key, targets });
            #[cfg(test)]
            self.planner_builds.set(self.planner_builds.get() + 1);
        }
        let plan = memo.as_ref().expect("visible plan exists");
        plan.targets
            .iter()
            .copied()
            .filter(|key| !self.tile_satisfies(*key))
            .collect()
    }

    fn tile_satisfies(&self, key: TerrainKey) -> bool {
        self.tiles.contains_key(&key)
            || (key.2 == 0
                && key.3 < 16
                && [1, 2]
                    .into_iter()
                    .any(|d| d < key.3 && self.tiles.contains_key(&(key.0, key.1, 0, d))))
    }

    fn ensure_tile_budget(&mut self, extra_count: usize, extra_bytes: usize) -> bool {
        let (max_count, max_bytes) = self.quality.cache_bounds();
        if self.terrain_tiles_loaded() + extra_count <= max_count
            && self.tile_image_bytes + extra_bytes <= max_bytes
        {
            return true;
        }
        let view = self.visible_bounds();
        let wanted_detail = self
            .extent
            .and_then(|e| intersection(e, view))
            .and_then(|b| self.detail_stride(b));
        let level = self.tile_level();
        while self.terrain_tiles_loaded() + extra_count > max_count
            || self.tile_image_bytes + extra_bytes > max_bytes
        {
            // Evict old out-of-view tiles first, then visible data not wanted at this LOD.
            let victim = self
                .tiles
                .iter()
                .min_by_key(|(k, t)| {
                    let desired_coarse =
                        k.3 == 16 && (k.2 == level || k.2 == (level + 2).min(MAX_TERRAIN_LEVEL));
                    let desired_fine = wanted_detail.is_some_and(|step| k.3 <= step);
                    let priority = if intersection(view, t.bounds).is_none() {
                        0
                    } else if desired_coarse {
                        4
                    } else if k.3 == 16 {
                        3
                    }
                    // Keep a useful previous coarse layer across profile changes.
                    else if desired_fine {
                        2
                    } else {
                        1
                    };
                    (priority, t.last_used)
                })
                .map(|(k, _)| *k);
            if let Some(old) = victim.and_then(|k| self.tiles.remove(&k)) {
                self.tile_image_bytes -= old.image_bytes;
            } else {
                return false;
            }
        }
        true
    }

    /// Call only after checking the job's world and dimension revision.
    #[cfg(test)]
    pub fn set_terrain_tile(&mut self, tile: TerrainTile) -> bool {
        let key = (tile.tile_x, tile.tile_z, tile.level, tile.detail_blocks);
        let Some(tile) = SurfaceTile::new(tile, self.frame_id) else {
            return false;
        };
        self.store_tile(key, tile)
    }
    pub fn insert_prepared(&mut self, key: TerrainKey, prepared: Prepared) {
        self.store_tile(key, prepared.tile);
    }
    fn store_tile(&mut self, key: TerrainKey, mut tile: SurfaceTile) -> bool {
        tile.last_used = self.frame_id;
        if let Some(old) = self.tiles.remove(&key) {
            self.tile_image_bytes -= old.image_bytes;
        }
        if !self.ensure_tile_budget(1, tile.image_bytes) {
            return false;
        }
        self.tile_image_bytes += tile.image_bytes;
        self.tiles.insert(key, tile);
        true
    }

    /// Paint coarsest first, so an arriving refinement replaces just its measured area.
    fn paint_tiles(&mut self, ui: &Ui, rect: Rect) {
        self.terrain_last_frame = (0, 0);
        self.terrain_hd_last_frame = (0, 0);
        let Some(extent) = self.extent else {
            return;
        };
        let Some(visible) = intersection(self.camera.visible(rect), extent) else {
            return;
        };
        let painter = ui
            .painter()
            .with_clip_rect(rect.intersect(self.camera.world_rect(rect, extent)));
        // A caller can disable expensive world refinements without discarding its cache.
        // On wide zoom keep only ordinary tiles; near a threshold let a cached fine
        // tile stand in for the pending finer one. Less detailed layers paint first.
        let want_detail = self.detail_stride(visible).is_some();
        let now = ui.input(|i| i.time);
        let mut visible_keys: Vec<_> = self
            .tiles
            .iter()
            .filter(|(k, t)| {
                (k.3 == 16 || want_detail) && intersection(t.bounds, visible).is_some()
            })
            .map(|(k, _)| *k)
            .collect();
        visible_keys.sort_by_key(|k| std::cmp::Reverse((k.2, k.3)));
        let mut uploads = 0;
        let upload_limit = self.quality.upload_limit();
        for key in visible_keys {
            let tile = self.tiles.get_mut(&key).expect("key in cache");
            tile.last_used = self.frame_id;
            let position = self.camera.world_rect(rect, tile.bounds);
            let wrong_layer = tile.texture.is_none()
                || tile.texture_is_biome != self.biome_view
                || tile.texture_is_height != self.elevation;
            let stale_colors = !self.biome_view
                && !self.elevation
                && tile.texture_color_generation != self.material_generation;
            if tile.image.is_some() && (wrong_layer || stale_colors) {
                if uploads >= upload_limit {
                    ui.ctx().request_repaint();
                    if wrong_layer {
                        // Never put a material texture over the categorical view, or vice versa.
                        continue;
                    }
                    // Old terrain can remain while the next repaint recolors it.
                } else {
                    let image = if self.biome_view {
                        tile.biomes.as_ref().map(BiomeLayer::image)
                    } else if self.elevation {
                        tile.biomes.as_ref().map(|b| {
                            relief::elevations([b.side; 2], |i| {
                                let y = tile.heights[i];
                                (y != i16::MIN).then_some(i32::from(y))
                            })
                        })
                    } else {
                        tile.surface_image(&self.material_colors)
                    };
                    if let Some(image) = image {
                        if let Some(texture) = &mut tile.texture {
                            texture.set(image, TextureOptions::NEAREST);
                        } else {
                            tile.texture = Some(ui.ctx().load_texture(
                                format!("surface-{}-{}/{}/{}", key.2, key.3, key.0, key.1),
                                image,
                                TextureOptions::NEAREST,
                            ));
                        }
                        tile.texture_is_biome = self.biome_view;
                        tile.texture_is_height = self.elevation;
                        tile.texture_color_generation = self.material_generation;
                        if wrong_layer {
                            tile.uploaded_at = Some(now);
                        }
                        uploads += 1;
                    }
                }
            }
            if let Some(tex) = &tile.texture {
                let alpha = if key.3 < 16 {
                    let progress = ((now - tile.uploaded_at.unwrap_or(now)) / 0.095).clamp(0., 1.);
                    if progress < 1.0 {
                        ui.ctx().request_repaint();
                    }
                    // Make every refinement immediately visible, then finish the blend.
                    (190.0 + 65.0 * progress).round() as u8
                } else {
                    255
                };
                painter.image(
                    tex.id(),
                    position,
                    Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                    Color32::from_white_alpha(alpha),
                );
                self.terrain_last_frame.0 += 1;
                self.terrain_last_frame.1 += tile.populated;
                if key.3 < 16 {
                    self.terrain_hd_last_frame.0 += 1;
                    self.terrain_hd_last_frame.1 += tile.populated;
                }
            } else {
                // A verified empty finer tile masks any coarser representative.
                painter.rect_filled(position, 0., Color32::from_rgb(25, 33, 36));
            }
        }
    }

    pub fn set_volumes(&mut self, boxes: &[[i32; 6]], inside: bool) {
        self.volumes.clear();
        self.volumes.extend_from_slice(boxes);
        self.keep_inside = inside;
    }
    fn draw_volumes(&self, ui: &Ui, rect: Rect, selected: Rect) {
        let draw = ui.painter().with_clip_rect(rect.intersect(selected));
        let color = if self.keep_inside {
            Color32::from_rgb(89, 209, 211)
        } else {
            Color32::from_rgb(249, 97, 65)
        };
        for &[x, _, z, u, _, v] in &self.volumes {
            let from = self
                .camera
                .world_to_screen(rect, [f64::from(x) / 16., f64::from(z) / 16.]);
            let to = self
                .camera
                .world_to_screen(rect, [f64::from(u + 1) / 16., f64::from(v + 1) / 16.]);
            let area = Rect::from_two_pos(from, to);
            draw.rect_filled(area, 0., color.gamma_multiply(0.25));
            draw.rect_stroke(area, 0., Stroke::new(1.8, color), StrokeKind::Inside);
        }
    }

    pub fn set_foreground_overlay(
        &mut self,
        side: u8,
        editing: bool,
        tiles: &BTreeSet<(i32, i32)>,
    ) {
        self.fg_side = i32::from(side.max(1));
        if editing != self.fg_editing {
            self.selection_editor.cancel();
        }
        self.fg_editing = editing;
        if &self.fg_tiles != tiles {
            self.fg_tiles.clone_from(tiles);
        }
    }

    fn foreground_clicked(&self, selection: Option<[i32; 4]>, world: [f64; 2]) -> Option<[i32; 2]> {
        let [x, z] = world.map(floor_chunk);
        let b = selection?;
        ((b[0]..=b[2]).contains(&x) && (b[1]..=b[3]).contains(&z)).then_some([x, z])
    }

    fn foreground_grid(&self, ui: &Ui, rect: Rect, bounds: [i32; 4], selected: Rect) {
        if self.fg_tiles.is_empty() && !self.fg_editing {
            return;
        }
        let Some(vis) = intersection(self.camera.visible(rect), bounds) else {
            return;
        };
        let frame = rect.intersect(selected);
        let draw = ui.painter().with_clip_rect(frame);
        let side = self.fg_side;
        let mini = [(vis[0] - bounds[0]) / side, (vis[1] - bounds[1]) / side];
        let maxi = [(vis[2] - bounds[0]) / side, (vis[3] - bounds[1]) / side];
        for &(tx, tz) in self
            .fg_tiles
            .range((mini[0], i32::MIN)..=(maxi[0], i32::MAX))
        {
            if !(mini[1]..=maxi[1]).contains(&tz) {
                continue;
            }
            let x = bounds[0] + tx * side;
            let z = bounds[1] + tz * side;
            let area = self.camera.world_rect(
                rect,
                [
                    x,
                    z,
                    (x + side - 1).min(bounds[2]),
                    (z + side - 1).min(bounds[3]),
                ],
            );
            draw.rect_filled(area, 0., Color32::from_rgba_unmultiplied(243, 105, 218, 49));
            if area.width() >= 3.0 && area.height() >= 3.0 {
                draw.rect_stroke(
                    area,
                    0.,
                    Stroke::new(1.5, Color32::from_rgb(83, 229, 106)),
                    StrokeKind::Inside,
                );
            }
        }
        let unit_px = self.camera.scale(rect) * f64::from(side);
        if self.fg_editing && unit_px >= 12. {
            let line = Stroke::new(1.0, Color32::from_rgba_unmultiplied(168, 208, 182, 74));
            for tx in mini[0]..=maxi[0] {
                let x = self
                    .camera
                    .world_to_screen(rect, [f64::from(bounds[0] + tx * side), 0.])
                    .x;
                draw.line_segment([pos2(x, frame.top()), pos2(x, frame.bottom())], line);
            }
            for tz in mini[1]..=maxi[1] {
                let z = self
                    .camera
                    .world_to_screen(rect, [0., f64::from(bounds[1] + tz * side)])
                    .y;
                draw.line_segment([pos2(frame.left(), z), pos2(frame.right(), z)], line);
            }
        }
    }

    pub fn set_grid(&mut self, visible: bool) {
        self.show_grid = visible;
    }

    pub fn grid_step(&self) -> u32 {
        // Keep the remaining lines on world-aligned chunk boundaries at every zoom.
        // On very large canvases also bound the number of segments, independent of DPI.
        let longest = f64::from(self.size.x.max(self.size.y).max(1.0));
        let min_stride = self.camera.span
            * (GRID_MIN_SPACING_PX / longest).max(1.0 / f64::from(GRID_MAX_LINES_PER_AXIS - 2));
        1 << (min_stride.max(1.0).log2().ceil().clamp(0.0, 25.0) as u32)
    }

    pub(crate) fn saved_view(&self) -> [f64; 3] {
        [
            self.camera.center[0],
            self.camera.center[1],
            self.camera.span,
        ]
    }
    pub(crate) fn recall_view(&mut self, [x, z, span]: [f64; 3]) -> bool {
        let Some([a, b, c, d]) = self.extent else {
            return false;
        };
        if !(f64::from(a)..=f64::from(c) + 1.).contains(&x)
            || !(f64::from(b)..=f64::from(d) + 1.).contains(&z)
            || !(MIN_SPAN..=MAX_SPAN).contains(&span)
        {
            return false;
        }
        self.camera.move_to([x, z]);
        self.camera.span = span;
        self.pan = None;
        self.selection_editor.cancel();
        true
    }

    pub fn fit_world(&mut self) -> bool {
        let Some([x, z, ex, ez]) = self.extent else {
            return false;
        };
        self.fit_bounds([x, z, ex, ez]);
        true
    }

    pub fn fit_bounds(&mut self, [x, z, ex, ez]: [i32; 4]) {
        self.fit_rect([x, z, ex, ez], 1.);
    }

    pub fn fit_selection(&mut self, bounds: [i32; 4]) {
        if let Some(blocks) = self.block_bounds() {
            self.fit_rect(blocks, 16.);
        } else {
            self.fit_bounds(bounds);
        }
    }

    fn fit_rect(&mut self, [x, z, ex, ez]: [i32; 4], units: f64) {
        let [w, h] = [f64::from(ex - x + 1) / units, f64::from(ez - z + 1) / units];
        let long = f64::from(self.size.x.max(self.size.y));
        self.camera.span = (1.12
            * (w * long / f64::from(self.size.x)).max(h * long / f64::from(self.size.y)))
        .clamp(MIN_SPAN, MAX_SPAN);
        self.camera.move_to([
            (f64::from(x) + f64::from(ex) + 1.0) / (2.0 * units),
            (f64::from(z) + f64::from(ez) + 1.0) / (2.0 * units),
        ]);
        self.pan = None;
        self.selection_editor.cancel();
    }

    pub fn motion_step(&mut self, n: usize) {
        let t = n as f64 / 180.;
        self.camera.move_to([
            160. + 8. * (t * std::f64::consts::TAU).sin(),
            -32. + 3. * (t * std::f64::consts::TAU).cos(),
        ]);
        self.camera.span = 10. + 6. * (t * std::f64::consts::TAU).cos();
    }

    pub fn pixel_zoom(&mut self, dpi: f32) {
        self.camera.span =
            (f64::from(self.size.x.max(self.size.y) * dpi) / 16.).clamp(MIN_SPAN, MAX_SPAN);
    }

    pub fn go_to_block(&mut self, xz: [i32; 2]) {
        self.go_to_chunk(xz[0].div_euclid(16), xz[1].div_euclid(16));
        self.camera.move_to(xz.map(|b| (f64::from(b) + 0.5) / 16.0));
    }

    pub fn go_to_chunk(&mut self, cx: i32, cz: i32) {
        self.center_on(cx, cz);
        self.camera.span = self.camera.span.min(DETAIL_SPAN);
    }

    /// The backend receives only a local detail window, never world bounds.
    pub fn detail_bounds(&self) -> Option<[i32; 4]> {
        self.detailed().then(|| self.bounds())
    }

    /// Refine without violating the reader's exact raster budget (margins included).
    pub fn detail_step(&self) -> u32 {
        let Some(bounds) = self.detail_bounds() else {
            return 4;
        };
        let finest = self.quality.close_stride(self.camera.span);
        [1, 2, 4]
            .into_iter()
            .find(|&step| step >= finest && detail_sample_count(bounds, step) <= MAX_DETAIL_SAMPLES)
            .unwrap_or(4)
    }

    fn detail_overlay_opacity(&self) -> f64 {
        // Preserve the last true local terrain a little beyond the close-view cutoff.
        // Fade to the large-world tiles instead of dropping the close raster at 19 chunks.
        ((DETAIL_OVERLAY_MAX_SPAN - self.camera.span) / (DETAIL_OVERLAY_MAX_SPAN - DETAIL_SPAN))
            .clamp(0.0, 1.0)
    }

    fn bounds(&self) -> [i32; 4] {
        let visible = self.visible_bounds();
        let [x, z, ex, ez] = visible;
        let [padded_min_x, padded_max_x] = requested_axis(x, ex);
        let [padded_min_z, padded_max_z] = requested_axis(z, ez);
        let padded = [padded_min_x, padded_min_z, padded_max_x, padded_max_z];
        match self.quality {
            MapQuality::Eco => [
                x.saturating_sub(1).max(padded_min_x),
                z.saturating_sub(1).max(padded_min_z),
                ex.saturating_add(1).min(padded_max_x),
                ez.saturating_add(1).min(padded_max_z),
            ],
            MapQuality::Detail => {
                let step = self.quality.close_stride(self.camera.span);
                if detail_sample_count(padded, step) > MAX_DETAIL_SAMPLES
                    && detail_sample_count(visible, step) <= MAX_DETAIL_SAMPLES
                {
                    visible
                } else {
                    padded
                }
            }
            MapQuality::Balanced => padded,
        }
    }

    pub fn center_on(&mut self, cx: i32, cz: i32) {
        self.camera
            .move_to([f64::from(cx) + 0.5, f64::from(cz) + 0.5]);
        self.pan = None;
        self.selection_editor.cancel();
    }

    /// Positive zoom steps zoom in around the map centre.
    pub fn zoom_by(&mut self, delta: f32) {
        self.camera.zoom(delta);
    }

    /// The caller validates that the response belongs to its latest world/request.
    pub fn palette_snapshot(&self) -> (u64, std::sync::Arc<MaterialColors>) {
        (self.material_generation, self.material_colors.clone())
    }
    pub fn display(&mut self, raster: std::sync::Arc<MapRaster>) {
        self.raster = Some(raster);
        self.texture_dirty = true;
    }
    pub fn overlaps(&self, bounds: [i32; 4]) -> bool {
        intersection(bounds, self.visible_bounds()).is_some()
    }
    pub fn covered(&self, bounds: [i32; 4]) -> bool {
        let visible = self.visible_bounds();
        intersection(bounds, visible) == Some(visible)
    }
    pub fn resolution_at_center(&self) -> Option<u32> {
        let local = self.raster.as_ref()?;
        local.sample(self.camera.center)?;
        Some(local.preview.step)
    }
    #[cfg(test)]
    pub fn set_preview(&mut self, preview: Preview) {
        if let Some(raster) = MapRaster::new(preview) {
            self.display(std::sync::Arc::new(raster));
        }
    }

    pub fn clear_preview(&mut self) {
        self.selection_editor.cancel();
        self.pan = None;
        self.tiles.clear();
        *self.terrain_plan.get_mut() = None;
        self.tile_image_bytes = 0;
        self.terrain_last_frame = (0, 0);
        self.terrain_hd_last_frame = (0, 0);
        self.raster = None;
        self.texture = None;
        self.previous_texture = None;
        self.texture_dirty = false;
        self.hover_world = None;
    }

    pub fn hovered_block(&self) -> Option<[i32; 2]> {
        self.hover_world
            .map(|p| p.map(|v| (v * 16.).floor() as i32))
    }
    pub fn hovered_height(&self) -> Option<(i32, u32)> {
        let world = self.hover_world?;
        if self.detailed()
            && !self.biome_view
            && self.texture.is_some()
            && let Some(local) = &self.raster
            && local.sample_index(world).is_some()
        {
            return local.sample(world).map(|(y, _)| (y, local.preview.step));
        }
        let tile = self.hovered_tile(world)?;
        let side = tile.biomes.as_ref()?.side;
        let [x, z] = position_sample(tile.bounds, world, [side; 2])?;
        let y = *tile.heights.get(z * side + x)?;
        (y != i16::MIN).then_some((i32::from(y), tile.step))
    }
    #[cfg(test)]
    pub fn hovered_sample(&self) -> Option<(i32, &str)> {
        if !self.detailed() || self.biome_view {
            return None;
        }
        self.raster.as_ref()?.sample(self.hover_world?)
    }

    /// In foreground-edit mode only, return the clicked chunk without changing the selection.
    pub fn show(&mut self, ui: &mut Ui, selection: &mut Option<[i32; 4]>) -> Option<[i32; 2]> {
        let mut clicked_fg = None;
        self.size = safe_size(ui.available_size());
        let (rect, response) = ui.allocate_exact_size(self.size, Sense::click_and_drag());
        let (pointer_pos, press, secondary_down) = ui.input(|input| {
            let ptr = &input.pointer;
            (
                ptr.interact_pos(),
                ptr.press_origin(),
                ptr.button_down(PointerButton::Secondary),
            )
        });

        if response.drag_started_by(PointerButton::Secondary)
            && !self.selection_editor.dragging()
            && let Some(origin) = press.or(pointer_pos)
        {
            self.selection_editor.cancel();
            self.pan = Some(PanDrag {
                origin,
                camera: self.camera,
            });
            response.request_focus();
        }
        let foreground = self.fg_editing || ui.input(|i| i.modifiers.ctrl);
        if let Some(pan) = &self.pan {
            if let Some(pos) = pointer_pos {
                self.camera
                    .move_to(pan.camera.dragged(rect, pos - pan.origin));
            }
            if !secondary_down {
                self.pan = None;
            }
        } else if self.geography.input(self.camera, rect, &response) {
            self.selection_editor.cancel();
        } else if let Some(world) =
            self.selection_editor
                .interact(self.camera, rect, &response, selection, foreground)
        {
            clicked_fg = self.foreground_clicked(*selection, world);
        }

        if self.pan.is_none() && !self.selection_editor.dragging() {
            if response.hovered() {
                let (scroll, scale) =
                    ui.input(|input| (input.smooth_scroll_delta().y, input.zoom_delta()));
                let steps = if (scale - 1.0).abs() > 0.0001 {
                    scale.max(0.01).ln() / 1.35_f32.ln()
                } else {
                    scroll / 90.0
                };
                if steps != 0.0
                    && let Some(p) = response.hover_pos()
                {
                    let before = self.camera.screen_to_world(rect, p);
                    self.zoom_by(steps);
                    let after = self.camera.screen_to_world(rect, p);
                    self.camera.move_to([
                        self.camera.center[0] + before[0] - after[0],
                        self.camera.center[1] + before[1] - after[1],
                    ]);
                }
            }
            if response.has_focus() {
                let (dx, dz) = ui.input(|input| {
                    (
                        i32::from(input.key_pressed(Key::ArrowRight))
                            - i32::from(input.key_pressed(Key::ArrowLeft)),
                        i32::from(input.key_pressed(Key::ArrowDown))
                            - i32::from(input.key_pressed(Key::ArrowUp)),
                    )
                });
                self.camera.move_to([
                    self.camera.center[0] + f64::from(dx),
                    self.camera.center[1] + f64::from(dz),
                ]);
            }
        }
        self.hover_world = response
            .hover_pos()
            .map(|pos| self.camera.screen_to_world(rect, pos));

        if self.texture_dirty {
            self.update_detail_texture(ui, rect);
        }
        self.paint(ui, rect, *selection);
        self.geography.paint(self.camera, rect, ui);
        if self.pan.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        } else if foreground {
            response.on_hover_cursor(CursorIcon::PointingHand);
        } else {
            self.selection_editor
                .cursor(self.camera, rect, &response, *selection);
        }
        clicked_fg
    }

    fn update_detail_texture(&mut self, ui: &Ui, rect: Rect) {
        self.texture_dirty = false;
        let Some(raster) = &self.raster else {
            return;
        };
        let image = if self.elevation {
            let w = raster.dimensions[0];
            relief::elevations(raster.dimensions, |i| {
                raster.preview.cells[i / w][i % w].as_ref().map(|v| v.0)
            })
        } else {
            match &raster.rendered {
                Some((generation, image)) if *generation == self.material_generation => {
                    image.clone()
                }
                _ => raster.color_image(&self.material_colors),
            }
        };
        let switching_lod = self.texture.as_ref().is_some_and(|tex| {
            tex.step != raster.preview.step
                && intersection(raster.bounds, tex.bounds).is_some()
                && rect.intersects(self.camera.world_rect(rect, tex.bounds))
        });
        let coming_from_tiles = self.texture.is_none()
            && self.tiles.values().any(|tile| {
                tile.populated > 0
                    && intersection(tile.bounds, raster.bounds).is_some()
                    && rect.intersects(self.camera.world_rect(rect, tile.bounds))
            });
        if switching_lod || coming_from_tiles {
            self.previous_texture = Some(DetailTransition {
                texture: self.texture.take(),
                since: ui.input(|i| i.time),
            });
        }
        let step = raster.preview.step;
        if let Some(tex) = &mut self.texture {
            tex.texture.set(image, TextureOptions::NEAREST);
            tex.bounds = raster.bounds;
            tex.step = step;
        } else {
            self.texture = Some(DetailTexture {
                bounds: raster.bounds,
                step,
                texture: ui.ctx().load_texture(
                    "geonexis-preview-raster",
                    image,
                    TextureOptions::NEAREST,
                ),
            });
        }
    }

    fn paint_detail(&mut self, ui: &Ui, rect: Rect, painter: &egui::Painter) {
        let now = ui.input(|i| i.time);
        if self
            .previous_texture
            .as_ref()
            .is_some_and(|p| now - p.since >= DETAIL_FADE_SECONDS)
        {
            self.previous_texture = None;
        }
        let opacity = self.detail_overlay_opacity();
        if opacity <= 0.0 {
            return;
        }
        let draw = |tex: &DetailTexture, alpha: f64| {
            let frame = self.camera.world_rect(rect, tex.bounds);
            if alpha > 0.0 && frame.intersects(rect) {
                painter.image(
                    tex.texture.id(),
                    frame,
                    Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                    Color32::from_white_alpha((alpha * 255.).round() as u8),
                );
            }
        };
        let alpha = if let Some(p) = &self.previous_texture {
            let t = ((now - p.since) / DETAIL_FADE_SECONDS).clamp(0.0, 1.0);
            let smooth = t * t * (3. - 2. * t);
            let front = opacity * smooth;
            // Keep aggregate opacity constant during the blend.
            if let Some(texture) = &p.texture {
                draw(texture, (opacity - front) / (1.0 - front).max(f64::EPSILON));
            }
            ui.ctx().request_repaint();
            front
        } else {
            opacity
        };
        if let Some(tex) = &self.texture {
            draw(tex, alpha);
        }
    }

    fn paint(&mut self, ui: &Ui, rect: Rect, selection: Option<[i32; 4]>) {
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, 0.0, Color32::from_rgb(25, 33, 36));
        self.frame_id = self.frame_id.saturating_add(1);
        self.paint_tiles(ui, rect);
        if !self.biome_view {
            self.paint_detail(ui, rect, &painter);
        }

        if self.show_grid {
            let [x, z, ex, ez] = self.camera.visible(rect);
            let spacing = self.grid_step() as i32;
            for i in grid_lines(x, ex + 1, spacing) {
                let at = self.camera.world_to_screen(rect, [f64::from(i), 0.0]).x;
                painter.line_segment(
                    [pos2(at, rect.top()), pos2(at, rect.bottom())],
                    grid_stroke(i, spacing),
                );
            }
            for i in grid_lines(z, ez + 1, spacing) {
                let at = self.camera.world_to_screen(rect, [0.0, f64::from(i)]).y;
                painter.line_segment(
                    [pos2(rect.left(), at), pos2(rect.right(), at)],
                    grid_stroke(i, spacing),
                );
            }
        }
        let chunks = selection.map(|[x1, z1, x2, z2]| normalize([x1, z1], [x2, z2]));
        for &(bounds, proposal) in &self.footprints {
            let footprint = self.camera.world_rect(rect, bounds);
            if !footprint.intersects(rect) {
                continue;
            }
            let ink = if proposal {
                Color32::from_rgb(255, 195, 77)
            } else {
                Color32::from_rgb(102, 228, 205)
            };
            painter.rect_stroke(footprint, 0., Stroke::new(2., ink), StrokeKind::Inside);
            let name = if proposal { "PROPOSITION" } else { "PRISE" };
            let pos = footprint.left_top().max(rect.left_top()) + vec2(5., 5.);
            let lab = Rect::from_min_size(pos, vec2(if proposal { 86. } else { 42. }, 17.));
            if footprint.contains(lab.right_bottom()) {
                painter.rect_filled(lab, 0., Color32::from_black_alpha(205));
                painter.text(
                    lab.center(),
                    Align2::CENTER_CENTER,
                    name,
                    FontId::monospace(11.),
                    ink,
                );
            }
        }
        if let Some(selected) = self.selection_editor.screen_rect(self.camera, rect, chunks)
            && selected.intersects(rect)
        {
            let color = crate::studio::theme::accent_over_image(ui);
            painter.rect_filled(
                selected,
                0.0,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 28),
            );
            painter.rect_stroke(
                selected,
                0.0,
                Stroke::new(3.2, Color32::from_black_alpha(212)),
                StrokeKind::Inside,
            );
            painter.rect_stroke(selected, 0.0, Stroke::new(1.7, color), StrokeKind::Inside);
            if let Some(bounds) = chunks {
                self.foreground_grid(ui, rect, bounds, selected);
            }
            self.draw_volumes(ui, rect, selected);
            if !self.fg_editing {
                paint_handles(&painter, selected);
            }
        }

        painter.rect_filled(
            Rect::from_min_size(rect.left_top() + vec2(8., 7.), vec2(79., 18.)),
            1.,
            Color32::from_black_alpha(155),
        );
        painter.text(
            rect.left_top() + vec2(12.0, 10.0),
            Align2::LEFT_TOP,
            "NORD   -Z",
            FontId::monospace(11.0),
            Color32::from_rgb(203, 222, 222),
        );
        if self.extent.is_some() && rect.width() > 300. {
            let px = self.camera.scale(rect) / 16.;
            let blocks = 2f64.powf((104. / px).log2().floor()).max(1.);
            let width = (blocks * px) as f32;
            let right = rect.right_bottom() - vec2(16., 13.);
            let left = right - vec2(width, 0.);
            let ink = Color32::from_rgb(230, 241, 235);
            painter.rect_filled(
                Rect::from_min_max(right - vec2(width.max(90.) + 9., 26.), right + vec2(8., 8.)),
                4.,
                Color32::from_black_alpha(155),
            );
            painter.text(
                right - vec2(0., 6.),
                Align2::RIGHT_BOTTOM,
                format!("{blocks:.0} blocs"),
                FontId::monospace(11.),
                ink,
            );
            for pair in [
                [left, right],
                [left, left - vec2(0., 4.)],
                [right, right - vec2(0., 4.)],
            ] {
                painter.line_segment(pair, Stroke::new(1.5, ink));
            }
        }
        if self.elevation && self.extent.is_some() {
            painter.text(
                rect.left_bottom() + vec2(12., -10.),
                Align2::LEFT_BOTTOM,
                "Altitude Y · courbes tous les 16 blocs",
                FontId::proportional(12.),
                Color32::from_rgb(225, 234, 232),
            );
        } else if self.extent.is_some() && (!self.detailed() || self.biome_view) {
            painter.text(
                rect.left_bottom() + vec2(12.0, -10.0),
                Align2::LEFT_BOTTOM,
                if self.biome_view && self.terrain_last_frame.0 > 0 {
                    "Biomes · lus dans la sauvegarde"
                } else if self.biome_view {
                    "Biomes · lecture des tuiles"
                } else if self.terrain_last_frame.0 > 0 {
                    "Vue d’ensemble · relief échantillonné dans la sauvegarde"
                } else {
                    "Vue d’ensemble · lecture des tuiles de terrain"
                },
                FontId::proportional(12.0),
                Color32::from_rgb(193, 212, 210),
            );
        } else if self.raster.is_none() {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Aucun aperçu de terrain chargé",
                FontId::proportional(14.0),
                Color32::from_rgb(193, 212, 210),
            );
        }
    }
}

fn grid_lines(lo: i32, hi: i32, step: i32) -> impl Iterator<Item = i32> {
    let aligned = (lo + (-lo).rem_euclid(step)).max(lo);
    (aligned..=hi).step_by(step as usize)
}

fn grid_stroke(chunk: i32, spacing: i32) -> Stroke {
    let (width, color) = if chunk == 0 {
        (1.3, Color32::from_rgba_unmultiplied(222, 241, 238, 95))
    } else if chunk.rem_euclid(32) == 0 {
        (1.0, Color32::from_rgba_unmultiplied(181, 217, 207, 63))
    } else if spacing <= 2 && chunk.rem_euclid(4) == 0 {
        (1.0, Color32::from_rgba_unmultiplied(175, 212, 208, 43))
    } else {
        (1.0, Color32::from_rgba_unmultiplied(170, 212, 210, 28))
    };
    Stroke::new(width, color)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_rect() -> Rect {
        Rect::from_min_size(pos2(10.0, 20.0), vec2(960.0, 480.0))
    }

    #[test]
    fn negative_mouse_coordinates_floor_and_positive_edges_do_not_shift() {
        let mut camera = Camera::default();
        camera.move_to([-0.5, -12.5]);
        let rect = test_rect();
        let world = [-0.125, -12.0625];
        let round_trip = camera.screen_to_world(rect, camera.world_to_screen(rect, world));
        assert_eq!(round_trip.map(floor_chunk), [-1, -13]);
        assert_eq!(camera.screen_to_world(rect, rect.center()), camera.center);
        assert_eq!(floor_chunk(-1.0), -1);
        assert_eq!(floor_chunk(-1.0001), -2);
    }

    #[test]
    fn drag_moves_contents_right_and_down_and_centered_zoom_stays_put() {
        let mut camera = Camera::default();
        let rect = test_rect();
        let scale = camera.scale(rect) as f32;
        let before = camera.world_to_screen(rect, [0.5, 0.5]);
        camera.move_to(camera.dragged(rect, vec2(scale * 2.0, scale)));
        let after = camera.world_to_screen(rect, [0.5, 0.5]);
        assert_eq!(after - before, vec2(scale * 2.0, scale));
        let center = camera.center;
        camera.zoom(1.0);
        assert!(camera.scale(rect) > f64::from(scale));
        assert_eq!(camera.center, center);
    }

    #[test]
    fn inclusive_selection_and_equal_world_scale_on_non_square_canvas() {
        let rect = test_rect();
        let bounds = normalize([1, 7], [-2, 6]);
        assert_eq!(bounds, [-2, 6, 1, 7]);
        let selected = Camera::default().world_rect(rect, bounds);
        assert_eq!(selected.width(), 320.0);
        assert_eq!(selected.height(), 160.0);
        let point = Camera::default().world_rect(rect, [-1, -1, -1, -1]);
        assert_eq!(point.width(), point.height());
        assert_eq!(point.width(), 80.0);
    }

    #[test]
    fn preview_windows_never_exceed_backend_bounds() {
        for size in [vec2(1800.0, 120.0), vec2(200.0, 1400.0), vec2(476.0, 321.0)] {
            let mut viewport = MapViewport {
                size,
                ..MapViewport::default()
            };
            for [x, z] in [[MIN_CHUNK, MAX_CHUNK], [0, -1], [1234, -7890]] {
                viewport.center_on(x, z);
                for zoom in [-8.0, -1.0, 8.0] {
                    viewport.zoom_by(zoom);
                    let Some([x1, z1, x2, z2]) = viewport.detail_bounds() else {
                        continue;
                    };
                    assert!(MIN_CHUNK <= x1 && x1 <= x && x <= x2 && x2 <= MAX_CHUNK);
                    assert!(MIN_CHUNK <= z1 && z1 <= z && z <= z2 && z2 <= MAX_CHUNK);
                    assert!((1..=MAX_REQUEST_AXIS).contains(&(x2 - x1 + 1)));
                    assert!((1..=MAX_REQUEST_AXIS).contains(&(z2 - z1 + 1)));
                }
            }
        }
    }

    #[test]
    fn adaptive_grid_keeps_world_alignment_and_limits_worst_case_lines() {
        let mut v = MapViewport {
            size: vec2(1280., 720.),
            ..Default::default()
        };
        v.camera.move_to([-123.5, -81.5]);
        for span in [2., 19., 500., 75_000., MAX_SPAN] {
            v.camera.span = span;
            let step = v.grid_step() as i32;
            assert_eq!(step.count_ones(), 1);
            let [x, z, ex, ez] = v.visible_bounds();
            for (lo, hi) in [(x, ex + 1), (z, ez + 1)] {
                let lines: Vec<_> = grid_lines(lo, hi, step).collect();
                assert!(lines.len() <= GRID_MAX_LINES_PER_AXIS as usize);
                assert!(
                    lines
                        .iter()
                        .all(|&l| l >= lo && l <= hi && l.rem_euclid(step) == 0)
                );
            }
        }
        v.camera.span = 19.;
        assert_eq!(v.grid_step(), 1);
        assert_eq!(
            grid_lines(-34, 3, 16).collect::<Vec<_>>(),
            vec![-32, -16, 0]
        );
        assert_ne!(grid_stroke(-32, 1).color, grid_stroke(-31, 1).color);
        assert_ne!(grid_stroke(0, 1).color, grid_stroke(-32, 1).color);
        v.camera.span = MAX_SPAN;
        v.size = vec2(70_000., 50_000.);
        let [x, z, ex, ez] = v.visible_bounds();
        assert!(
            grid_lines(x, ex + 1, v.grid_step() as i32).count() <= GRID_MAX_LINES_PER_AXIS as usize
        );
        assert!(
            grid_lines(z, ez + 1, v.grid_step() as i32).count() <= GRID_MAX_LINES_PER_AXIS as usize
        );
    }

    #[test]
    fn adaptive_detail_refines_realistic_views_without_exceeding_backend_budget() {
        for size in [
            vec2(820., 720.),
            vec2(1280., 400.),
            vec2(500., 1080.),
            vec2(4096., 4096.),
        ] {
            let mut viewport = MapViewport {
                size,
                ..Default::default()
            };
            for center in [
                [0.26, -0.5],
                [-42.86, 94.31],
                [f64::from(MIN_CHUNK) + 0.5, f64::from(MAX_CHUNK) + 0.5],
            ] {
                viewport.camera.move_to(center);
                for (span, expected) in [(19., 1), (10., 1), (4., 1)] {
                    viewport.camera.span = span;
                    let step = viewport.detail_step();
                    assert_eq!(step, expected);
                    assert!(
                        detail_sample_count(viewport.detail_bounds().unwrap(), step)
                            <= MAX_DETAIL_SAMPLES
                    );
                }
            }
        }
        let world = [-10, -10, 9, 9];
        assert!(detail_sample_count(world, 1) == MAX_DETAIL_SAMPLES);
        assert!(detail_sample_count(world, 2) <= MAX_DETAIL_SAMPLES);
    }

    pub(super) fn detail_test_raster(step: u32) -> Preview {
        let n = (BLOCKS_PER_CHUNK / step) as usize;
        Preview {
            min_cx: -1,
            min_cz: -1,
            max_cx: 0,
            max_cz: 0,
            step,
            cells: vec![vec![Some((83, "leaves".into())); 2 * n]; 2 * n],
            water: Vec::new(),
            biome_palette: Vec::new(),
            biome_cells: Vec::new(),
            block_palette: Vec::new(),
            block_cells: Vec::new(),
        }
    }

    #[test]
    fn close_preview_fades_in_without_discarding_visible_terrain_during_refinement() {
        let ctx = egui::Context::default();
        let mut viewport = MapViewport::default();
        viewport.set_overview(Some([-16, -16, 15, 15]), vec![[-1, -1], [0, 0]]);
        viewport.set_terrain_tile(sample_tile((-1, -1, 0, 16), false));
        fn frame(ctx: &egui::Context, viewport: &mut MapViewport, t: f64) {
            ctx.run_ui(
                egui::RawInput {
                    time: Some(t),
                    ..Default::default()
                },
                |ui| {
                    let _ = viewport.show(ui, &mut None);
                },
            )
            .drop_without_applying_deltas();
        }
        viewport.set_preview(detail_test_raster(4));
        frame(&ctx, &mut viewport, 1.0);
        assert!(
            viewport
                .previous_texture
                .as_ref()
                .is_some_and(|p| p.texture.is_none())
        );
        frame(&ctx, &mut viewport, 1.2);
        assert!(viewport.previous_texture.is_none());
        let old = viewport.texture.as_ref().unwrap().texture.id();
        viewport.set_preview(detail_test_raster(1));
        assert_eq!(viewport.texture.as_ref().unwrap().texture.id(), old);
        frame(&ctx, &mut viewport, 1.3);
        assert_ne!(viewport.texture.as_ref().unwrap().texture.id(), old);
        assert_eq!(
            viewport
                .previous_texture
                .as_ref()
                .unwrap()
                .texture
                .as_ref()
                .unwrap()
                .texture
                .id(),
            old
        );
        viewport.camera.span = 23.;
        assert!((0.1..0.9).contains(&viewport.detail_overlay_opacity()));
        frame(&ctx, &mut viewport, 1.5);
        assert!(viewport.previous_texture.is_none());
        viewport.camera.span = 31.;
        assert_eq!(viewport.detail_overlay_opacity(), 0.);
        viewport.clear_preview();
        assert!(viewport.texture.is_none() && viewport.previous_texture.is_none());
    }

    #[test]
    fn fit_covers_a_large_sparse_world_without_detailed_request() {
        let mut viewport = MapViewport {
            size: vec2(1200.0, 480.0),
            ..Default::default()
        };
        let extent = [-100, -600, 170, 920];
        viewport.set_overview(Some(extent), vec![[-4, -19], [5, 28]]);
        assert!(viewport.fit_world());
        let shown = viewport.visible_bounds();
        assert!(shown[0] <= extent[0] && shown[1] <= extent[1]);
        assert!(shown[2] >= extent[2] && shown[3] >= extent[3]);
        assert_eq!(viewport.detail_bounds(), None);
        viewport.go_to_chunk(-100, -600);
        assert!(viewport.detail_bounds().is_some());
    }

    #[test]
    fn missing_real_cells_are_not_interpolated() {
        let mut cells = vec![vec![None; 8]; 4];
        cells[0][0] = Some((64, "water".into()));
        cells[1][1] = Some((107, "grass".into()));
        let raster = MapRaster::new(Preview {
            min_cx: -1,
            min_cz: 0,
            max_cx: 0,
            max_cz: 0,
            step: 4,
            cells,
            water: Vec::new(),
            biome_palette: Vec::new(),
            biome_cells: Vec::new(),
            block_palette: Vec::new(),
            block_cells: Vec::new(),
        })
        .expect("valid preview");
        assert_eq!(raster.sample([-0.99, 0.02]), Some((64, "water")));
        assert_eq!(raster.sample([-0.62, 0.37]), Some((107, "grass")));
        assert_eq!(raster.sample([-1.01, 0.0]), None);
        assert_eq!(raster.sample([0.0, 0.0]), None);
        let image = raster.color_image(&MaterialColors::default());
        assert_eq!(image.resolution(), [8, 4]);
        assert_ne!(image.pixels()[0], image.pixels()[1]);
    }

    fn sample_tile(key: TerrainKey, empty: bool) -> TerrainTile {
        let (x, z, level, detail_blocks) = key;
        let step = 1u32 << level;
        let side = TILE_PIXELS as i32 * step as i32;
        let pixels = tile_pixels(key).expect("valid tile dimensions");
        let mut cells = vec![vec![None; pixels]; pixels];
        if !empty {
            cells[1][0] = Some((60_i32, "water"));
            cells[1][1] = Some((82_i32, "leaves"));
            cells[2][1] = Some((102_i32, "stone"));
        }
        serde_json::from_value(serde_json::json!({
            "tile_x":x,"tile_z":z,"level":level,"step_chunks":step,
            "min_cx":x*side,"min_cz":z*side,"cells":cells,"detail_blocks":detail_blocks,
        }))
        .expect("valid tile")
    }

    #[test]
    fn overview_only_requests_visible_stored_regions_and_euclidean_tiles() {
        let mut viewport = MapViewport {
            size: vec2(1280., 720.),
            ..Default::default()
        };
        viewport.set_overview(Some([-3168, -2, 305, 5]), vec![[-99, 0], [9, 0]]);
        viewport.fit_world();
        let wanted = viewport.terrain_requests();
        assert!(!wanted.is_empty());
        assert!(wanted.len() <= 100);
        assert!(wanted.iter().all(|key| {
            let b = tile_bounds(*key).unwrap();
            viewport.known_region_intersects(b)
                && intersection(b, viewport.visible_bounds()).is_some()
        }));
        assert!(wanted.iter().any(|k| k.0 < 0));
        let key = wanted[0];
        assert!(viewport.set_terrain_tile(sample_tile(key, false)));
        assert!(!viewport.terrain_requests().contains(&key));
        viewport.go_to_chunk(-3168, 0);
        assert!(viewport.terrain_requests().is_empty());
    }

    #[test]
    fn viewport_uploads_measured_materials_and_masks_null_cells() {
        let ctx = egui::Context::default();
        let mut viewport = MapViewport::default();
        viewport.set_overview(Some([-32, -16, 15, 15]), vec![[-1, 0]]);
        viewport.fit_world();
        let key = (-1, 0, 0, 16);
        let tile = sample_tile(key, false);
        let pixels = SurfaceTile::new(tile, 0).unwrap().image.unwrap();
        assert_eq!(pixels.resolution(), [16, 16]);
        assert_eq!(pixels.pixels()[0], Color32::from_rgb(25, 33, 36));
        let water = pixels.pixels()[16];
        let leaves = pixels.pixels()[17];
        assert!(water.b() > water.r() && leaves.g() > leaves.r());
        assert!(viewport.set_terrain_tile(sample_tile(key, false)));
        let mut selection = None;
        let frame = ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = viewport.show(ui, &mut selection);
        });
        let tex = viewport.tiles[&key].texture.as_ref().unwrap();
        assert!(
            frame
                .textures_delta
                .set
                .iter()
                .any(|(id, _)| *id == tex.id())
        );
        assert_eq!(viewport.terrain_stats(), (1, 3));
        frame.drop_without_applying_deltas();
        // Keep measured terrain on screen across the fine-data loading threshold.
        viewport.go_to_chunk(-4, 4);
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = viewport.show(ui, &mut selection);
        })
        .drop_without_applying_deltas();
        assert_eq!(viewport.terrain_stats(), (1, 3));
        viewport.clear_preview();
        assert_eq!(viewport.terrain_tiles_loaded(), 0);
        assert_eq!(viewport.terrain_stats(), (0, 0));
    }

    #[test]
    fn quality_profile_names_roundtrip_presets() {
        for (profile, name) in [
            (MapQuality::Eco, "eco"),
            (MapQuality::Balanced, "balanced"),
            (MapQuality::Detail, "detail"),
        ] {
            assert_eq!(
                serde_json::to_value(profile).unwrap(),
                serde_json::json!(name)
            );
            assert_eq!(
                serde_json::from_value::<MapQuality>(serde_json::json!(name)).unwrap(),
                profile
            );
        }
        assert_eq!(MapQuality::default(), MapQuality::Balanced);
    }

    #[test]
    fn quality_profiles_keep_full_coarse_coverage_and_change_4k_request_cost() {
        let mut v = MapViewport {
            size: vec2(1280.0, 720.0),
            ..Default::default()
        };
        let world = [-125, -125, 124, 124]; // 4000×4000 Minecraft blocks, dense fixture.
        v.set_overview(Some(world), Vec::new());
        v.fit_world();
        let mut metrics = Vec::new();
        for quality in [MapQuality::Eco, MapQuality::Balanced, MapQuality::Detail] {
            v.set_map_quality(quality);
            let plan = v.terrain_requests();
            let coarse: Vec<_> = plan
                .iter()
                .filter(|k| k.3 == 16)
                .filter_map(|k| tile_bounds(*k))
                .collect();
            for z in world[1]..=world[3] {
                for x in world[0]..=world[2] {
                    assert!(
                        coarse
                            .iter()
                            .any(|b| (b[0]..=b[2]).contains(&x) && (b[1]..=b[3]).contains(&z))
                    );
                }
            }
            metrics.push((
                quality,
                plan.len(),
                coarse.len(),
                plan.iter().filter(|k| k.3 == 4).count(),
                plan.iter().filter(|k| k.3 == 2).count(),
            ));
        }
        eprintln!("4k-fit (profile total coarse 4-block 2-block): {metrics:?}");
        assert_eq!(metrics[0].3 + metrics[0].4, 0);
        assert!(metrics[0].1 < metrics[1].1);
        assert_eq!(metrics[1].3, 256);
        assert_eq!(metrics[2].4, 256);
    }

    #[test]
    fn rendering_reuses_visible_plan_over_tile_arrivals_and_refreshes_when_panned() {
        let mut v = MapViewport {
            size: vec2(1280.0, 720.0),
            ..Default::default()
        };
        v.set_overview(Some([-500, -500, 499, 499]), Vec::new());
        v.camera.move_to([-15.0, 42.0]);
        v.camera.span = 250.0;
        let begin = v.terrain_requests();
        assert_eq!(v.planner_builds.get(), 1);
        for k in begin.iter().take(6) {
            assert!(v.set_terrain_tile(sample_tile(*k, false)));
            assert!(!v.terrain_requests().contains(k));
            assert_eq!(v.planner_builds.get(), 1);
        }
        for i in 1..=16 {
            v.camera.move_to([-15.0 + f64::from(i) * 8.0, 42.0]);
            let (new, stable) = (v.terrain_requests(), v.terrain_requests());
            assert_eq!(new, stable);
        }
        eprintln!(
            "panning 16 steps + 6 arrivals: 39 calls, {} geometric plans",
            v.planner_builds.get()
        );
        assert_eq!(v.planner_builds.get(), 17);
    }

    #[test]
    fn precise_tile_satisfies_balanced_request_and_eco_budget_keeps_fallback() {
        let mut v = MapViewport::default();
        v.set_overview(Some([-64, -64, 63, 63]), Vec::new());
        v.fit_world();
        v.set_map_quality(MapQuality::Detail);
        assert!(v.set_terrain_tile(sample_tile((0, 0, 0, 2), false)));
        v.set_map_quality(MapQuality::Balanced);
        let plan = v.terrain_requests();
        assert!(!plan.contains(&(0, 0, 0, 4)));
        assert!(plan.contains(&(-1, -1, 0, 4)));
        // A coarse tile survives lowering memory after a map has been viewed closely.
        let prior = (0, 0, 1, 16);
        assert!(v.set_terrain_tile(sample_tile(prior, false)));
        for i in 1..=200 {
            assert!(v.set_terrain_tile(sample_tile((i + 10, 100, 0, 2), false)));
        }
        v.set_map_quality(MapQuality::Eco);
        let (max_count, max_bytes) = MapQuality::Eco.cache_bounds();
        assert!(v.tile_image_bytes <= max_bytes && v.tiles.len() <= max_count);
        assert!(v.tiles.contains_key(&prior));
        v.camera.span = 10.0;
        v.set_map_quality(MapQuality::Detail);
        assert_eq!(v.detail_step(), 1);
        assert!(detail_sample_count(v.detail_bounds().unwrap(), 1) <= MAX_DETAIL_SAMPLES);
        v.set_map_quality(MapQuality::Eco);
        assert_eq!(v.detail_step(), 4);
    }

    #[test]
    fn four_thousand_block_overview_refines_all_visible_tiles_without_refills() {
        let mut v = MapViewport {
            size: vec2(1280.0, 640.0),
            ..Default::default()
        };
        v.set_overview(Some([-125, -125, 124, 124]), Vec::new());
        assert!(v.fit_world());
        assert!(v.camera.span > 320.0, "letterboxed fit not a small camera");
        let plan = v.terrain_requests();
        let fine = plan.iter().filter(|k| k.3 == 4).count();
        assert_eq!(fine, 16 * 16);
        assert!(plan[0].3 == 16 && plan.last().unwrap().3 == 4);
        for key in plan {
            assert!(v.set_terrain_tile(sample_tile(key, false)));
        }
        assert!(
            v.terrain_requests().is_empty(),
            "visible tiles must not churn"
        );
        assert!(v.tile_image_bytes < TILE_CACHE_IMAGE_BUDGET);
        v.clear_preview();
        assert_eq!(v.tile_image_bytes, 0);
    }

    #[test]
    fn high_detail_retains_world_extent_and_draws_measured_colors() {
        let k = (-1, -1, 0, 2);
        let sample = sample_tile(k, false);
        let fine = SurfaceTile::new(sample, 0).unwrap();
        let image = fine.image.as_ref().unwrap();
        assert_eq!(image.resolution(), [128, 128]);
        assert_eq!(fine.bounds, tile_bounds((-1, -1, 0, 16)).unwrap());
        assert_eq!(fine.image_bytes, 128 * 128 * 12);
        let blue = image.pixels()[128];
        assert!(blue.b() > blue.r());

        let ctx = egui::Context::default();
        let mut v = MapViewport::default();
        v.set_overview(Some([-21, -21, 20, 20]), Vec::new());
        v.fit_world();
        assert!(v.terrain_requests().iter().any(|key| key.3 == 1));
        assert!(v.set_terrain_tile(sample_tile(k, false)));
        let mut selection = None;
        let frame = ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = v.show(ui, &mut selection);
        });
        let tex = v.tiles[&k].texture.as_ref().unwrap();
        assert!(
            frame
                .textures_delta
                .set
                .iter()
                .any(|(id, _)| *id == tex.id())
        );
        assert_eq!(v.terrain_hd_stats(), (1, 3));
        frame.drop_without_applying_deltas();
        v.set_world_detail(false);
        assert!(v.terrain_requests().iter().all(|key| key.3 == 16));
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = v.show(ui, &mut selection);
        })
        .drop_without_applying_deltas();
        assert_eq!(v.terrain_hd_stats(), (0, 0));
    }

    #[test]
    fn biome_layer_colors_known_and_modded_ids_and_leaves_missing_terrain_blank() {
        let mut tile = sample_tile((-1, -1, 0, 16), false);
        tile.biome_palette = vec![
            "minecraft:ocean".to_owned(),
            "cocoworld:mountains/oaken".to_owned(),
        ];
        tile.biome_cells = vec![vec![None; 16]; 16];
        tile.biome_cells[0][0] = Some(0); // No measured terrain: it must stay background.
        tile.biome_cells[1][0] = Some(0);
        tile.biome_cells[1][1] = Some(1);
        tile.biome_cells[2][1] = Some(9); // Malformed categorical index is visibly unknown, not guessed.
        let row = SurfaceTile::new(tile, 0).unwrap();
        let b = row.biomes.unwrap();
        assert_eq!(b.name_at(0, 0), None);
        assert_eq!(b.name_at(0, 1), Some("minecraft:ocean"));
        assert_eq!(b.name_at(1, 1), Some("cocoworld:mountains/oaken"));
        assert_eq!(b.name_at(1, 2), None);
        let img = b.image();
        let color = |[r, g, b]: [u8; 3]| Color32::from_rgb(r, g, b);
        assert_eq!(img.pixels()[0], color(SEALED_BACKGROUND));
        assert_eq!(img.pixels()[16], color(biome_rgb("minecraft:ocean")));
        assert_eq!(
            img.pixels()[17],
            color(biome_rgb("cocoworld:mountains/oaken"))
        );
        assert_eq!(img.pixels()[33], color(UNKNOWN_BIOME_RGB));
        assert_ne!(biome_rgb("minecraft:taiga"), biome_rgb("minecraft:ocean"));
        assert_ne!(biome_rgb("my_mod:oak"), biome_rgb("my_mod:spruce"));
    }

    #[test]
    fn biome_toggle_keeps_single_texture_and_allows_tiles_in_close_view() {
        let ctx = egui::Context::default();
        let mut v = MapViewport::default();
        v.set_overview(Some([-16, -16, 15, 15]), vec![[-1, -1], [0, 0]]);
        v.go_to_chunk(-14, -14);
        assert!(v.detailed());
        assert!(v.terrain_requests().is_empty());
        v.set_biome_view(true);
        assert!(!v.terrain_requests().is_empty());

        let key = (-1, -1, 0, 16);
        let mut tile = sample_tile(key, false);
        tile.biome_palette = vec!["minecraft:river".to_owned()];
        tile.biome_cells = vec![vec![None; 16]; 16];
        tile.biome_cells[1][0] = Some(0);
        assert!(v.set_terrain_tile(tile));
        let frame = ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = v.show(ui, &mut None);
        });
        let tex = v.tiles[&key].texture.as_ref().unwrap().id();
        assert!(frame.textures_delta.set.iter().any(|(id, _)| *id == tex));
        assert!(v.tiles[&key].texture_is_biome);
        v.hover_world = Some([-15.5, -14.5]);
        assert_eq!(v.hovered_biome(), Some("minecraft:river"));
        assert_eq!(v.hovered_sample(), None);
        frame.drop_without_applying_deltas();

        v.set_biome_view(false);
        let frame = ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = v.show(ui, &mut None);
        });
        assert!(!v.tiles[&key].texture_is_biome);
        assert_eq!(v.tiles[&key].texture.as_ref().unwrap().id(), tex);
        assert!(frame.textures_delta.set.iter().any(|(id, _)| *id == tex));
        frame.drop_without_applying_deltas();
    }

    #[test]
    fn pack_water_uses_the_same_biome_in_detail_and_overview() {
        let mut colors = MaterialColors::from([("minecraft:water".to_owned(), [64, 122, 224])]);
        colors.water.insert("test:lake".into(), [120, 60, 30]);
        let mut detail = detail_test_raster(4);
        detail.cells = vec![vec![Some((64, "water".into())); 8]; 8];
        detail.block_palette = vec!["minecraft:water".into()];
        detail.block_cells = vec![vec![Some(0); 8]; 8];
        detail.biome_palette = vec!["test:lake".into()];
        detail.biome_cells = detail.block_cells.clone();
        detail.water = vec![1; 64];
        detail.water[1] = 16;
        let image = MapRaster::new(detail).unwrap().color_image(&colors);
        assert_eq!(image.pixels()[0].to_array(), [120, 60, 30, 255]);
        assert_eq!(image.pixels()[1].to_array(), [72, 36, 18, 255]);

        let mut tile = sample_tile((0, 0, 0, 16), true);
        tile.cells = vec![vec![Some((64, "water".into())); 16]; 16];
        tile.block_palette = vec!["minecraft:water".into()];
        tile.block_cells = vec![vec![Some(0); 16]; 16];
        tile.biome_palette = vec!["test:lake".into()];
        tile.biome_cells = tile.block_cells.clone();
        tile.water = vec![1; 256];
        tile.water[1] = 16;
        let tile = SurfaceTile::new(tile, 0).unwrap();
        let overview = tile.surface_image(&colors).unwrap();
        assert_eq!(&overview.pixels()[..2], &image.pixels()[..2]);
        colors.water.insert("test:lake".into(), [5, 55, 105]);
        let changed = tile.surface_image(&colors).unwrap();
        assert_eq!(changed.pixels()[0].to_array(), [5, 55, 105, 255]);
    }

    #[test]
    fn texture_pack_average_recolors_sampled_granite_but_not_unmapped_rock() {
        let mut src = detail_test_raster(4);
        src.cells[0][0] = Some((83, "stone".into()));
        src.cells[0][1] = Some((83, "stone".into()));
        src.block_palette = vec![
            "minecraft:granite".to_owned(),
            "minecraft:andesite".to_owned(),
        ];
        src.block_cells = vec![vec![None; 8]; 8];
        src.block_cells[0][0] = Some(0);
        src.block_cells[0][1] = Some(1);
        let raster = MapRaster::new(src).unwrap();
        let fallback = raster.color_image(&MaterialColors::default());
        let mapped = raster.color_image(&MaterialColors::from([(
            "minecraft:granite".to_owned(),
            [172, 92, 69],
        )]));
        assert_eq!(raster.block_id([-0.95, -0.95]), Some("minecraft:granite"));
        assert!(mapped.pixels()[0].r() > mapped.pixels()[0].b() + 50);
        assert_ne!(mapped.pixels()[0], fallback.pixels()[0]);
        assert_eq!(mapped.pixels()[1], fallback.pixels()[1]);
    }

    fn tile_with_granite(key: TerrainKey) -> TerrainTile {
        let mut tile = sample_tile(key, false);
        let width = tile.cells.len();
        tile.cells[1][0] = Some((71, "stone".into()));
        tile.block_cells = vec![vec![None; width]; width];
        tile.block_cells[1][0] = Some(0);
        tile.block_palette = vec!["minecraft:granite".to_owned()];
        tile
    }

    #[test]
    fn pack_changes_reupload_cached_tile_without_blank_or_new_world_reads() {
        let ctx = egui::Context::default();
        let mut v = MapViewport::default();
        v.set_overview(Some([-112, -32, 111, 31]), Vec::new());
        v.fit_world();
        let k = (-2, 0, 0, 16);
        let t = SurfaceTile::new(tile_with_granite(k), 0).unwrap();
        let c = MaterialColors::from([("minecraft:granite".to_owned(), [172, 92, 69])]);
        let wanted = t.surface_image(&c).unwrap();
        let untinted = t.image.as_ref().unwrap();
        assert_ne!(wanted.pixels()[16], untinted.pixels()[16]);
        assert_eq!(wanted.pixels()[17], untinted.pixels()[17]);
        assert_eq!(wanted.pixels()[0], untinted.pixels()[0]);
        assert!(t.image_bytes > 16 * 16 * 10);
        let frame = |v: &mut MapViewport| {
            ctx.run_ui(egui::RawInput::default(), |ui| {
                let _ = v.show(ui, &mut None);
            })
        };
        for tx in -6..=6 {
            assert!(v.set_terrain_tile(tile_with_granite((tx, 0, 0, 16))));
        }
        frame(&mut v).drop_without_applying_deltas();
        frame(&mut v).drop_without_applying_deltas();
        assert_eq!(v.terrain_stats().0, 13);
        let initial = v.tiles[&k].texture.as_ref().unwrap().id();
        let plan = v.terrain_requests();
        v.hover_world = Some([-31.75, 1.25]);
        assert_eq!(v.hovered_block_id(), Some("minecraft:granite"));
        v.set_material_colors(c);
        frame(&mut v).drop_without_applying_deltas();
        assert_eq!(
            v.terrain_stats().0,
            13,
            "over-budget recolors retain old terrain"
        );
        assert_eq!(v.terrain_requests(), plan);
        let changed = v
            .tiles
            .values()
            .filter(|t| t.texture_color_generation == v.material_generation)
            .count();
        assert_eq!(changed, MAX_TEXTURE_UPLOADS_PER_FRAME);
        frame(&mut v).drop_without_applying_deltas();
        assert_eq!(v.tiles[&k].texture.as_ref().unwrap().id(), initial);
        assert_eq!(v.tiles[&k].texture_color_generation, v.material_generation);
    }

    #[test]
    fn detailed_tile_cache_respects_byte_limit_not_just_maximum_count() {
        let mut v = MapViewport::default();
        v.set_overview(Some([-32, -32, 31, 31]), Vec::new());
        v.fit_world();
        let active = (0, 0, 0, 2);
        assert!(v.set_terrain_tile(sample_tile(active, false)));
        for i in 1..=270 {
            assert!(v.set_terrain_tile(sample_tile((i + 10, 100, 0, 2), false)));
        }
        assert!(v.tiles.contains_key(&active));
        assert_eq!(v.tile_image_bytes, v.tiles.len() * 128 * 128 * 12);
        assert!(v.tile_image_bytes <= TILE_CACHE_IMAGE_BUDGET);
        assert!(v.tile_image_bytes + 128 * 128 * 12 > TILE_CACHE_IMAGE_BUDGET);
        assert!(v.tiles.len() < TILE_CACHE_CAPACITY);
    }

    #[test]
    fn invalid_tile_coordinates_are_rejected_and_empty_tiles_have_no_texture() {
        let mut v = MapViewport::default();
        let key = (-1, -3, 0, 16);
        let mut tile = sample_tile(key, true);
        tile.min_cz += 1;
        assert!(!v.set_terrain_tile(tile));
        assert!(v.set_terrain_tile(sample_tile(key, true)));
        assert_eq!(v.tiles[&key].populated, 0);
        assert!(v.tiles[&key].image.is_none());
        for x in 0..(2 * TILE_CACHE_CAPACITY) {
            assert!(v.set_terrain_tile(sample_tile((x as i32, 0, 0, 16), true)));
        }
        assert_eq!(v.terrain_tiles_loaded(), TILE_CACHE_CAPACITY);
    }

    #[test]
    fn foreground_click_returns_chunk_and_leaves_existing_selection_untouched() {
        let ctx = egui::Context::default();
        let mut viewport = MapViewport::default();
        viewport.set_foreground_overlay(2, true, &BTreeSet::from([(0, 0)]));
        viewport.center_on(-5, -4);
        let b = [-8, -10, 1, 1];
        let mut selection = Some(b);
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(720., 400.));
        let p = pos2(360., 200.);
        let button = |pressed| egui::Event::PointerButton {
            pos: p,
            button: PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let mut toggled = None;
        for events in [
            vec![],
            vec![egui::Event::PointerMoved(p), button(true)],
            vec![button(false)],
        ] {
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ui| {
                    toggled = viewport.show(ui, &mut selection).or(toggled);
                },
            )
            .drop_without_applying_deltas();
        }
        assert_eq!(toggled, Some([-5, -4]));
        assert_eq!(selection, Some(b));
        assert_eq!(viewport.foreground_clicked(selection, [3.0, 20.0]), None);
    }

    #[test]
    fn egui_pointer_frames_select_pan_and_zoom_independently() {
        let context = egui::Context::default();
        let mut viewport = MapViewport::default();
        let mut selection = None;
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(720.0, 400.0));
        fn frame(
            ctx: &egui::Context,
            screen: Rect,
            map: &mut MapViewport,
            selection: &mut Option<[i32; 4]>,
            events: Vec<egui::Event>,
        ) {
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let _ = map.show(ui, selection);
                },
            )
            .drop_without_applying_deltas();
        }
        let from = pos2(230.0, 144.0);
        let to = pos2(421.0, 223.0);
        let button = |pos, button, pressed| egui::Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        viewport.center_on(-8, -16);
        frame(&context, screen, &mut viewport, &mut selection, Vec::new());
        frame(
            &context,
            screen,
            &mut viewport,
            &mut selection,
            vec![
                egui::Event::PointerMoved(from),
                button(from, PointerButton::Primary, true),
            ],
        );
        frame(
            &context,
            screen,
            &mut viewport,
            &mut selection,
            vec![egui::Event::PointerMoved(to)],
        );
        frame(
            &context,
            screen,
            &mut viewport,
            &mut selection,
            vec![button(to, PointerButton::Primary, false)],
        );
        let original = selection.expect("left drag selected chunks");
        assert!(original[0] < original[2] && original[1] < original[3]);
        assert!(original[2] < 0 && original[3] < 0);

        let center_before = viewport.camera.center;
        frame(
            &context,
            screen,
            &mut viewport,
            &mut selection,
            vec![
                egui::Event::PointerMoved(from),
                button(from, PointerButton::Secondary, true),
            ],
        );
        frame(
            &context,
            screen,
            &mut viewport,
            &mut selection,
            vec![egui::Event::PointerMoved(to)],
        );
        frame(
            &context,
            screen,
            &mut viewport,
            &mut selection,
            vec![button(to, PointerButton::Secondary, false)],
        );
        assert_eq!(selection, Some(original));
        let panned = viewport.camera.center;
        assert!(panned[0] < center_before[0] && panned[1] < center_before[1]);

        let span = viewport.camera.span;
        let hovered = viewport.hover_world.expect("pointer remains on map");
        frame(
            &context,
            screen,
            &mut viewport,
            &mut selection,
            vec![egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, 110.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(viewport.camera.span < span);
        assert_ne!(viewport.camera.center, panned);
        let after = viewport.hover_world.unwrap();
        assert!((hovered[0] - after[0]).abs() < 1e-8);
        assert!((hovered[1] - after[1]).abs() < 1e-8);
        assert_eq!(selection, Some(original));
    }
}

#[cfg(test)]
mod navigation_checks {
    use super::*;
    #[test]
    fn exact_negative_block_and_selection_fit() {
        let mut v = MapViewport::default();
        v.go_to_block([-1, -17]);
        assert_eq!(v.camera.center, [-0.03125, -1.03125]);
        v.hover_world = Some(v.camera.center);
        assert_eq!(v.hovered_block(), Some([-1, -17]));
        let bounds = [-23, -16, 33, 13];
        v.fit_bounds(bounds);
        assert_eq!(intersection(v.visible_bounds(), bounds), Some(bounds));
        v.set_block_selection(true, Some([-2, -1, 1, 2]));
        v.fit_selection([-1, -1, 0, 0]);
        assert_eq!(v.camera.center, [0., 1. / 16.]);
        v.go_to_block([-30_000_000, 29_999_999]);
        v.hover_world = Some(v.camera.center);
        assert_eq!(v.hovered_block(), Some([-30_000_000, 29_999_999]));
        v.pixel_zoom(1.5);
        assert_eq!(
            v.camera.scale(Rect::from_min_size(Pos2::ZERO, v.size)) * 1.5,
            16.
        );
    }

    #[test]
    #[ignore = "requires local 26.3 assets and the benchmark world"]
    fn map_render_route() {
        use std::{env, path::PathBuf, time::Instant};
        let world = PathBuf::from(env::var_os("MAP_WORLD").unwrap());
        let assets = PathBuf::from(env::var_os("MAP_ASSETS").unwrap());
        let tools = crate::Tools {
            engine: PathBuf::new(),
            blender: None,
            python: Some(env::var_os("MAP_PYTHON").unwrap().into()),
            pipeline: env::var_os("MAP_PIPELINE").unwrap().into(),
        };
        let region = animatic_studio_engine::world::region_dir(&world).unwrap();
        let probe = animatic_studio_engine::terrain::Atlas::new(region.clone());
        let mut ids = std::collections::BTreeSet::new();
        for x in [145, 161] {
            ids.extend(
                probe
                    .preview([x, -42, x + 15, -35], 1)
                    .unwrap()
                    .blocks
                    .palette,
            );
        }
        drop(probe);
        let names = ids.into_iter().collect::<Vec<_>>();
        let mut packs = Vec::new();
        for pass in 0..2 {
            if pass == 1 {
                packs.push(PathBuf::from(env::var_os("MAP_PACK").unwrap()));
            }
            let start = Instant::now();
            let biomes = ["minecraft:river".to_owned(), "minecraft:swamp".to_owned()];
            let colors =
                std::sync::Arc::new(tools.map_palette(&assets, &packs, &names, &biomes).unwrap());
            assert!(!colors.blocks.is_empty());
            if pass == 0 {
                assert_eq!(colors.water["minecraft:river"], [63, 118, 228]);
                assert_eq!(colors.water["minecraft:swamp"], [97, 123, 100]);
            }
            println!(
                "packs {pass} palette {}/{} in {} us",
                colors.blocks.len(),
                names.len(),
                start.elapsed().as_micros()
            );
            let atlas = animatic_studio_engine::terrain::Atlas::new(region.clone());
            let mut frames = Frames::default();
            for round in 0..3 {
                let mut times = Vec::new();
                for dx in 0..24 {
                    let begin = Instant::now();
                    let job = crate::PreviewJob {
                        world: world.clone(),
                        revision: 1,
                        bounds: [145 + dx, -42, 152 + dx, -35],
                        step: 1,
                    };
                    let raster = if round == 2 {
                        frames.get(&job, job.bounds).expect("cached view").1
                    } else {
                        let raster =
                            MapRaster::read(&atlas, job.bounds, 1, (0, colors.clone())).unwrap();
                        if round == 0 {
                            frames.insert(job, raster.clone());
                        }
                        raster
                    };
                    let image_copy = raster.rendered.as_ref().unwrap().1.clone();
                    std::hint::black_box(image_copy);
                    times.push(begin.elapsed().as_micros());
                    let image = &raster.rendered.as_ref().unwrap().1;
                    assert_eq!(image.resolution(), [128, 128]);
                    assert_eq!(
                        raster.preview.cells.iter().flatten().flatten().count(),
                        16384
                    );
                }
                times.sort_unstable();
                println!(
                    "round {round} total {} us pan p50 {} p95 {} us stats {:?}",
                    times.iter().sum::<u128>(),
                    times[11],
                    times[22],
                    atlas.stats()
                );
            }
        }
    }
}
