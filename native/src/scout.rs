//! Bounded, read-only scouting shared by the desktop and connector.

mod image;
mod search;
mod surface;

use crate::backend::{CHUNK_MAX, CHUNK_MIN};

pub use image::render;
pub use search::search;

const BLOCKS: usize = 16;
const MAX_AXIS: usize = 20;

fn dimensions([x, z, end_x, end_z]: [i32; 4]) -> Result<[usize; 2], String> {
    if x > end_x
        || z > end_z
        || [x, z, end_x, end_z]
            .iter()
            .any(|v| !(CHUNK_MIN..=CHUNK_MAX).contains(v))
    {
        return Err("Invalid inclusive X/Z chunk bounds".into());
    }
    Ok([(end_x - x + 1) as usize, (end_z - z + 1) as usize])
}

fn preview_dimensions(bounds: [i32; 4]) -> Result<[usize; 2], String> {
    let [width, height] = dimensions(bounds)?;
    if width > MAX_AXIS || height > MAX_AXIS {
        return Err("Scout bounds exceed 20 × 20 chunks".into());
    }
    Ok([width, height])
}

pub fn adjacent(bounds: [i32; 4], direction: &str, overlap: u32) -> Result<[i32; 4], String> {
    let [width, height] = dimensions(bounds)?;
    let (axis, sign) = match direction {
        "east" => (0, 1),
        "west" => (0, -1),
        "south" => (1, 1),
        "north" => (1, -1),
        "same" => return Ok(bounds),
        _ => return Err("Direction must be east, west, north, south or same".into()),
    };
    let span = [width, height][axis];
    if overlap as usize >= span {
        return Err("Overlap must be smaller than the span along the extension axis".into());
    }
    let shift = (span - overlap as usize) as i32 * sign;
    let mut next = bounds;
    next[axis] += shift;
    next[axis + 2] += shift;
    dimensions(next)?;
    Ok(next)
}

#[cfg(test)]
mod tests;
