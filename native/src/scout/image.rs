use super::{
    BLOCKS, dimensions, preview_dimensions,
    surface::{Source, read_error, summarize},
};
use crate::{backend::Preview, map::MapRaster};
use eframe::egui::ColorImage;
use serde_json::{Value, json};
use std::{path::Path, sync::Arc};

const MAX_OVERLAYS: usize = 32;
const MAX_PROJECTED_RELIEF: i64 = 512;
const BACKGROUND: [u8; 3] = [21, 28, 29];

pub fn render(
    region: &Path,
    bounds: [i32; 4],
    overlays: &[[i32; 4]],
    iso: bool,
) -> Result<(Vec<u8>, Value), String> {
    preview_dimensions(bounds)?;
    if overlays.len() > MAX_OVERLAYS {
        return Err("A scouting map supports at most 32 overlays".into());
    }
    for &overlay in overlays {
        dimensions(overlay)?;
    }
    let mut source = Source::new(region)?;
    let missing = source.missing(bounds)?;
    let raster = MapRaster::read(&source.atlas, bounds, 1, (0, Arc::default()))
        .map_err(|_| read_error(bounds))?;
    let image = raster
        .rendered_image()
        .ok_or("Terrain raster has no image")?;
    let size = image.resolution();
    let mut pixels = raw_rgb(image);
    draw_overlays(&mut pixels, bounds, size[0], overlays);
    let summary = summarize(&raster.preview, bounds, missing, [None; 2])?;
    let [x, z, end_x, end_z] = bounds;
    let block_bounds = [x * 16, z * 16, end_x * 16 + 15, end_z * 16 + 15];
    let (size, pixels, projection, transform) = if iso {
        let min_y = summary.min_altitude.unwrap_or(0);
        let max_y = summary.max_altitude.unwrap_or(0);
        let (size, pixels, transform) = isometric(&raster.preview, size, &pixels, min_y, max_y);
        (size, pixels, "isometric", transform)
    } else {
        let transform = json!({
            "origin_pixel": [0, 0], "x_basis_px": [1, 0], "z_basis_px": [0, 1],
        });
        (size, pixels, "top_down", transform)
    };
    let [width, height] = size;
    let png = encode_png(size, &pixels)?;
    Ok((
        png,
        json!({
            "bounds": bounds, "units": "chunks", "block_bounds": block_bounds,
            "projection": projection, "width": width, "height": height,
            "blocks_per_sample": 1, "coordinate_transform": transform,
            "overlays": overlays, "summary": summary,
        }),
    ))
}

fn raw_rgb(image: &ColorImage) -> Vec<[u8; 3]> {
    image
        .pixels()
        .iter()
        .map(|pixel| [pixel.r(), pixel.g(), pixel.b()])
        .collect()
}

fn draw_overlays(pixels: &mut [[u8; 3]], bounds: [i32; 4], width: usize, overlays: &[[i32; 4]]) {
    let [x, z, end_x, end_z] = bounds;
    let height = pixels.len() / width;
    let block = BLOCKS as i32;
    for (index, &[left, top, right, bottom]) in overlays.iter().enumerate().rev() {
        if right < x || left > end_x || bottom < z || top > end_z {
            continue;
        }
        // Keep real edges, even when the selection extends beyond the cropped map.
        let first = index == 0;
        let color = if first {
            [249, 216, 125]
        } else {
            [195, 175, 244]
        };
        let left = (left - x) * block;
        let top = (top - z) * block;
        let right = (right - x + 1) * block - 1;
        let bottom = (bottom - z + 1) * block - 1;
        for row in top.max(0)..=bottom.min(height as i32 - 1) {
            for col in left.max(0)..=right.min(width as i32 - 1) {
                if col == left || col == right || row == top || row == bottom {
                    pixels[row as usize * width + col as usize] = color;
                }
            }
        }
    }
}

fn isometric(
    preview: &Preview,
    [width, height]: [usize; 2],
    rgb: &[[u8; 3]],
    min_y: i32,
    max_y: i32,
) -> ([usize; 2], Vec<[u8; 3]>, Value) {
    let range = i64::from(max_y) - i64::from(min_y);
    let divisor = ((range + MAX_PROJECTED_RELIEF - 1) / MAX_PROJECTED_RELIEF).max(1);
    let ceiling = (range / divisor) as usize;
    let size = [2 * (width + height) + 1, width + height + ceiling + 1];
    let mut pixels = vec![BACKGROUND; size[0] * size[1]];
    let altitude = |x: usize, z: usize| {
        preview
            .cells
            .get(z)?
            .get(x)?
            .as_ref()
            .map(|(y, _)| ((i64::from(*y) - i64::from(min_y)) / divisor) as usize)
    };
    for depth in 0..width + height - 1 {
        let start_z = depth.saturating_sub(width - 1);
        for z in start_z..=depth.min(height - 1) {
            let x = depth - z;
            let level = altitude(x, z).unwrap_or(0);
            let cx = 2 * (x + height - z);
            let cy = depth + ceiling - level + 1;
            let color = rgb[z * width + x];
            if altitude(x, z).is_some() {
                // Faces join adjacent measured surfaces in the scout image only.
                if let Some(east) = altitude(x + 1, z) {
                    let shade = color.map(|v| (u16::from(v) * 3 / 4) as u8);
                    for dy in 1..=level.saturating_sub(east) {
                        pixels[(cy + dy) * size[0] + cx + 1] = shade;
                    }
                }
                if let Some(south) = altitude(x, z + 1) {
                    let shade = color.map(|v| v / 2);
                    for dy in 1..=level.saturating_sub(south) {
                        pixels[(cy + dy) * size[0] + cx - 1] = shade;
                    }
                }
            }
            let line = cy * size[0] + cx;
            pixels[line - 2..=line + 2].fill(color);
            pixels[line - size[0]] = color;
            pixels[line + size[0]] = color;
        }
    }
    let transform = json!({
        "origin_pixel": [2 * height, ceiling + 1], "origin_altitude": min_y,
        "x_basis_px": [2, 1], "z_basis_px": [-2, 1],
        "vertical_blocks_per_pixel": divisor, "positive_y_direction": [0, -1],
    });
    (size, pixels, transform)
}

fn encode_png([width, height]: [usize; 2], pixels: &[[u8; 3]]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let bytes = pixels.as_flattened();
        let mut writer = encoder
            .write_header()
            .map_err(|_| "Cannot create scouting PNG")?;
        writer
            .write_image_data(bytes)
            .map_err(|_| "Cannot encode scouting PNG")?;
        writer.finish().map_err(|_| "Cannot finish scouting PNG")?;
    }
    Ok(out)
}
