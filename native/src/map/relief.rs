//! Display colours only. Never change the height, biome or exported material.
use animatic_studio_engine::terrain::Cell;

/// Replace the neutral map tint with the same water colour as the compact
/// shader. Preserve texture brightness and darken deep columns on the map.
pub(super) fn pack_water(sample: [u8; 3], tint: [u8; 3], depth: u8) -> [u8; 3] {
    let attenuation = 1. - 0.4 * (f32::from(depth.clamp(1, 16) - 1) / 15.).sqrt();
    let neutral = [64., 122., 224.];
    std::array::from_fn(|i| {
        (f32::from(sample[i]) * f32::from(tint[i]) * attenuation / neutral[i]).round() as u8
    })
}

pub(super) fn relief(rows: &[Vec<Cell>], x: usize, z: usize, y: i32, width: u32) -> f64 {
    let delta = |x: usize, z: usize| {
        rows.get(z)
            .and_then(|row| row.get(x))
            .and_then(Option::as_ref)
            .map_or(0., |(other, _)| {
                (f64::from(*other) - f64::from(y)).clamp(-12., 12.)
            })
    };
    let west = delta(x.wrapping_sub(1), z);
    let north = delta(x, z.wrapping_sub(1));
    let east = delta(x + 1, z);
    let south = delta(x, z + 1);
    let scale = f64::from(width).sqrt();
    let slope = ((east - west) * 0.043 + (south - north) * 0.056) / scale;
    let hollow = ((west + north + east + south) * 0.014 / scale).clamp(-0.09, 0.17);
    let altitude = ((f64::from(y) - 64.) / 900.).clamp(-0.11, 0.18);
    (1. + altitude + slope.clamp(-0.29, 0.24) - hollow).clamp(0.55, 1.36)
}

pub(super) fn terrain_color(
    kind: &str,
    block: Option<&str>,
    biome: Option<&str>,
    depth: u8,
) -> [u8; 3] {
    let id = block
        .and_then(|s| s.strip_prefix("minecraft:"))
        .unwrap_or("");
    let climate = biome
        .and_then(|s| s.strip_prefix("minecraft:"))
        .unwrap_or("");
    if kind == "water" {
        let (shallow, deep): ([u8; 3], [u8; 3]) = match climate {
            "warm_ocean" | "lukewarm_ocean" | "deep_lukewarm_ocean" => {
                ([84, 203, 196], [19, 99, 149])
            }
            "swamp" | "mangrove_swamp" => ([107, 147, 118], [44, 85, 79]),
            "frozen_river" | "cold_ocean" | "deep_cold_ocean" | "frozen_ocean"
            | "deep_frozen_ocean" => ([99, 158, 192], [39, 61, 118]),
            _ => ([84, 161, 188], [29, 68, 132]),
        };
        let t = if depth == 0 {
            0.52
        } else {
            (f32::from(depth.min(16) - 1) / 15.).sqrt()
        };
        return std::array::from_fn(|i| {
            (f32::from(shallow[i]) * (1. - t) + f32::from(deep[i]) * t).round() as u8
        });
    }
    match id {
        "red_sand" | "red_sandstone" => return [199, 105, 47],
        "podzol" => return [119, 86, 54],
        "mycelium" => return [145, 120, 139],
        "cherry_leaves" => return [235, 166, 196],
        "dirt_path" => return [173, 141, 83],
        "gravel" => return [138, 131, 129],
        "bricks" => return [159, 91, 74],
        "netherrack" => return [112, 53, 52],
        "blackstone" | "obsidian" => return [45, 39, 55],
        "deepslate" | "cobbled_deepslate" => return [79, 79, 85],
        "end_stone" => return [218, 222, 159],
        "terracotta" => return [153, 93, 68],
        _ => {}
    }
    if matches!(kind, "grass" | "leaves") {
        let base: [u8; 3] =
            if climate.contains("savanna") || climate.contains("badlands") || climate == "desert" {
                [183, 171, 87]
            } else if climate.contains("jungle") {
                [94, 174, 48]
            } else if climate.contains("swamp") {
                [100, 123, 59]
            } else if climate.contains("taiga") || climate.starts_with("snowy_") {
                [104, 147, 119]
            } else if climate == "meadow" {
                [132, 179, 93]
            } else {
                return super::swatch(kind);
            };
        return if kind == "leaves" {
            base.map(|v| (u16::from(v) * 3 / 4) as u8)
        } else {
            base
        };
    }
    for suffix in [
        "_wool",
        "_concrete",
        "_concrete_powder",
        "_terracotta",
        "_carpet",
        "_stained_glass",
    ] {
        if let Some(dye) = id.strip_suffix(suffix) {
            let rgb = match dye {
                "white" => [230, 232, 232],
                "orange" => [231, 119, 23],
                "magenta" => [185, 65, 176],
                "light_blue" => [73, 172, 212],
                "yellow" => [238, 190, 40],
                "lime" => [112, 180, 28],
                "pink" => [230, 138, 169],
                "gray" => [64, 69, 72],
                "light_gray" => [145, 147, 141],
                "cyan" => [24, 137, 144],
                "purple" => [120, 50, 165],
                "blue" => [50, 62, 151],
                "brown" => [119, 75, 42],
                "green" => [83, 110, 29],
                "red" => [167, 43, 38],
                "black" => [28, 30, 34],
                _ => break,
            };
            return rgb;
        }
    }
    super::swatch(kind)
}

// Keep the pack average, modulating it by the local climate and water depth.
pub(super) fn tint(rgb: [u8; 3], local: [u8; 3], kind: &str) -> [u8; 3] {
    let base = super::swatch(kind);
    std::array::from_fn(|i| {
        (f32::from(rgb[i]) * (f32::from(local[i]) / f32::from(base[i])).clamp(0.55, 1.55))
            .round()
            .min(255.) as u8
    })
}

/// Absolute colour scale, shared by every tile. Lines mark crossings of 16-block bands.
pub(super) fn elevations(
    size: [usize; 2],
    heights: impl Fn(usize) -> Option<i32>,
) -> eframe::egui::ColorImage {
    let [w, h] = size;
    let mut pixels = Vec::with_capacity(w * h * 3);
    const STOPS: [(i32, [u8; 3]); 6] = [
        (-64, [34, 43, 76]),
        (62, [46, 112, 139]),
        (72, [73, 148, 118]),
        (120, [201, 185, 112]),
        (192, [165, 105, 73]),
        (320, [250, 246, 234]),
    ];
    for i in 0..w * h {
        let Some(y) = heights(i) else {
            pixels.extend_from_slice(&super::SEALED_BACKGROUND);
            continue;
        };
        let j = STOPS
            .partition_point(|(level, _)| *level < y)
            .clamp(1, STOPS.len() - 1);
        let (low, a) = STOPS[j - 1];
        let (high, b) = STOPS[j];
        let t = (y.clamp(low, high) - low) as f32 / (high - low) as f32;
        let edge =
            |n: usize| heights(n).is_some_and(|other| other.div_euclid(16) != y.div_euclid(16));
        let ink = if (!i.is_multiple_of(w) && edge(i - 1)) || (i >= w && edge(i - w)) {
            0.68
        } else {
            1.
        };
        for k in 0..3 {
            pixels.push(((f32::from(a[k]) * (1. - t) + f32::from(b[k]) * t) * ink).round() as u8);
        }
    }
    eframe::egui::ColorImage::from_rgb(size, &pixels)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn elevation_preserves_holes_and_signed_heights() {
        let samples = [Some(-20), None, Some(105), Some(230)];
        let image = elevations([2, 2], |i| samples[i]);
        assert_ne!(image.pixels()[0], image.pixels()[2]);
        assert_eq!(image.pixels()[1].to_array(), [25, 33, 36, 255]);
    }
    #[test]
    fn shadows_need_real_neighbours() {
        let mut rows = vec![vec![None; 3]; 3];
        let flat = relief(&rows, 1, 1, 64, 1);
        rows[0][1] = Some((68, "stone".into()));
        assert!(relief(&rows, 1, 1, 64, 1) < flat);
        rows.reverse();
        assert!(relief(&rows, 1, 1, 64, 1) > flat);
    }
    #[test]
    fn climate_depth_and_dye_are_visible() {
        let water = |d| terrain_color("water", None, Some("minecraft:river"), d);
        assert!(water(1)[1] > water(16)[1]);
        assert_ne!(
            water(1),
            terrain_color("water", None, Some("minecraft:swamp"), 1)
        );
        assert_ne!(
            terrain_color("other", Some("minecraft:red_wool"), None, 0),
            terrain_color("other", Some("minecraft:blue_wool"), None, 0)
        );
    }
}
