use super::{
    BLOCKS, adjacent, preview_dimensions,
    surface::{Source, Summary, summarize},
};
use crate::{backend::Preview, map::valid_block_name};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

const MAX_SEARCH_CHUNKS: usize = 4096;
const TERRAIN_KINDS: &[&str] = &[
    "snow", "grass", "sand", "dirt", "lava", "glass", "water", "stone", "leaves", "wood", "other",
];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Direction {
    Same,
    East,
    West,
    North,
    South,
}

impl Direction {
    fn name(self) -> &'static str {
        match self {
            Self::Same => "same",
            Self::East => "east",
            Self::West => "west",
            Self::North => "north",
            Self::South => "south",
        }
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Query {
    direction: Option<Direction>,
    overlap_chunks: u32,
    rings: u32,
    terrain: Option<String>,
    biome: Option<String>,
    min_altitude: Option<i32>,
    max_altitude: Option<i32>,
    min_water_fraction: Option<f64>,
    max_water_fraction: Option<f64>,
    max_distance_chunks: Option<f64>,
    limit: usize,
}

impl Default for Query {
    fn default() -> Self {
        Self {
            direction: None,
            overlap_chunks: 0,
            rings: 1,
            terrain: None,
            biome: None,
            min_altitude: None,
            max_altitude: None,
            min_water_fraction: None,
            max_water_fraction: None,
            max_distance_chunks: None,
            limit: 8,
        }
    }
}

impl Query {
    fn validate(&self) -> Result<(), String> {
        if self.overlap_chunks > 19 {
            return Err("Overlap must be in 0..=19".into());
        }
        if !(1..=4).contains(&self.rings) || !(1..=20).contains(&self.limit) {
            return Err("Search rings must be 1–4 and limit must be 1–20".into());
        }
        if self
            .terrain
            .as_deref()
            .is_some_and(|kind| !TERRAIN_KINDS.contains(&kind))
        {
            return Err("Search terrain must be a Animatic Studio surface class".into());
        }
        if self
            .biome
            .as_deref()
            .is_some_and(|name| !valid_block_name(name))
        {
            return Err("Search biome must be a namespaced resource ID".into());
        }
        if self
            .min_altitude
            .zip(self.max_altitude)
            .is_some_and(|(lo, hi)| lo > hi)
        {
            return Err("Search altitude range is inverted".into());
        }
        let min_water = self.min_water_fraction.unwrap_or(0.);
        let max_water = self.max_water_fraction.unwrap_or(1.);
        if !(0.0..=1.0).contains(&min_water) || !(min_water..=1.0).contains(&max_water) {
            return Err("Search water fractions must form an ordered range in [0, 1]".into());
        }
        if self
            .max_distance_chunks
            .is_some_and(|distance| !distance.is_finite() || distance < 0.)
        {
            return Err("Maximum search distance must be a nonnegative number".into());
        }
        Ok(())
    }

    fn rank(&self, summary: &Summary<'_>) -> (bool, f64) {
        if summary.sampled_columns == 0 {
            return (false, 0.);
        }
        let samples = summary.sampled_columns as f64;
        let terrain = self
            .terrain
            .as_ref()
            .map(|kind| *summary.terrain.get(kind.as_str()).unwrap_or(&0) as f64 / samples);
        let biome = self
            .biome
            .as_ref()
            .map(|name| *summary.biomes.get(name.as_str()).unwrap_or(&0) as f64 / samples);
        let altitude = self
            .min_altitude
            .or(self.max_altitude)
            .map(|_| summary.altitude_hits as f64 / samples);
        let water = self
            .min_water_fraction
            .or(self.max_water_fraction)
            .map(|_| {
                let range =
                    self.min_water_fraction.unwrap_or(0.)..=self.max_water_fraction.unwrap_or(1.);
                if summary
                    .water_fraction
                    .is_some_and(|fraction| range.contains(&fraction))
                {
                    1.
                } else {
                    0.
                }
            });
        let criteria = [terrain, biome, altitude, water];
        let matched = criteria.iter().flatten().all(|&score| score > 0.);
        let count = criteria.iter().flatten().count();
        let fit = if count == 0 {
            1.
        } else {
            criteria.into_iter().flatten().sum::<f64>() / count as f64
        };
        (matched, fit * summary.coverage_fraction)
    }
}

struct Window {
    direction: Direction,
    bounds: [i32; 4],
    previous: [i32; 4],
    distance: f64,
}

struct Candidate {
    has_surface: bool,
    matched: bool,
    score: f64,
    wet_pairs: usize,
    distance: f64,
    direction: Direction,
    record: Value,
}

fn windows(bounds: [i32; 4], query: &Query) -> Result<(Vec<Window>, Vec<Value>), String> {
    let directions = [
        Direction::Same,
        Direction::East,
        Direction::West,
        Direction::North,
        Direction::South,
    ];
    let mut windows = Vec::new();
    let mut unavailable = Vec::new();
    for direction in directions
        .into_iter()
        .filter(|dir| query.direction.is_none_or(|selected| selected == *dir))
    {
        let mut previous = bounds;
        let rings = if direction == Direction::Same {
            1
        } else {
            query.rings
        };
        for ring in 1..=rings {
            let next = match adjacent(previous, direction.name(), query.overlap_chunks) {
                Ok(next) => next,
                Err(error) if query.direction.is_some() && ring == 1 => return Err(error),
                Err(error) => {
                    unavailable
                        .push(json!({"direction": direction, "ring": ring, "reason": error}));
                    break;
                }
            };
            let distance = f64::from(next[0] - bounds[0]).hypot(f64::from(next[1] - bounds[1]));
            if query
                .max_distance_chunks
                .is_some_and(|limit| distance > limit)
            {
                break;
            }
            windows.push(Window {
                direction,
                bounds: next,
                previous,
                distance,
            });
            previous = next;
        }
    }
    Ok((windows, unavailable))
}

pub fn search(region: &Path, bounds: [i32; 4], query: &Value) -> Result<Value, String> {
    let [width, height] = preview_dimensions(bounds)?;
    let query = Query::deserialize(query).map_err(|_| "Invalid scouting search query")?;
    query.validate()?;
    let (windows, unavailable) = windows(bounds, &query)?;
    let adjacent_count = windows
        .iter()
        .filter(|window| window.direction != Direction::Same)
        .count();
    if (adjacent_count + 1) * width * height > MAX_SEARCH_CHUNKS {
        return Err("Search exceeds the 4096-chunk work budget".into());
    }
    let mut source = Source::new(region)?;
    let (base, base_missing) = source.read(bounds)?;
    let mut edges = BTreeMap::<Direction, Vec<Option<bool>>>::new();
    let mut candidates = Vec::with_capacity(windows.len());
    for window in windows {
        let Window {
            direction,
            bounds,
            previous,
            distance,
        } = window;
        let data;
        let (preview, missing) = if direction == Direction::Same {
            (&base, base_missing.clone())
        } else {
            data = source.read(bounds)?;
            (&data.0, data.1)
        };
        let summary = summarize(
            preview,
            bounds,
            missing,
            [query.min_altitude, query.max_altitude],
        )?;
        let (matched, score) = query.rank(&summary);
        let continuity = if direction == Direction::Same {
            None
        } else {
            let preceding = edges
                .entry(direction)
                .or_insert_with(|| edge(&base, direction));
            let contact = seam(preceding, preview, previous, direction);
            *preceding = edge(preview, direction);
            Some(contact)
        };
        let record = json!({
            "direction": direction, "bounds": bounds, "distance_chunks": distance,
            "matched": matched, "score": score, "summary": summary,
            "water_seam_pairs": continuity.map(|(_, wet)| wet),
            "sampled_seam_pairs": continuity.map(|(sampled, _)| sampled),
        });
        candidates.push(Candidate {
            has_surface: summary.sampled_columns > 0,
            matched,
            score,
            wet_pairs: continuity.map_or(0, |(_, wet)| wet),
            distance,
            direction,
            record,
        });
    }
    candidates.sort_by(|a, b| {
        b.has_surface
            .cmp(&a.has_surface)
            .then_with(|| b.matched.cmp(&a.matched))
            .then_with(|| b.score.total_cmp(&a.score))
            .then_with(|| a.distance.total_cmp(&b.distance))
            .then_with(|| b.wet_pairs.cmp(&a.wet_pairs))
            .then_with(|| a.direction.cmp(&b.direction))
    });
    let total_candidates = candidates.len();
    Ok(json!({
        "base_bounds": bounds, "overlap_chunks": query.overlap_chunks,
        "blocks_per_sample": 1, "unavailable": unavailable, "total_candidates": total_candidates,
        "candidates": candidates.into_iter().take(query.limit).map(|entry| entry.record).collect::<Vec<_>>(),
    }))
}

fn water(preview: &Preview, x: usize, z: usize) -> Option<bool> {
    preview.cells[z][x]
        .as_ref()
        .map(|(_, kind)| kind == "water")
}

fn edge(preview: &Preview, direction: Direction) -> Vec<Option<bool>> {
    let width = preview.cells[0].len();
    let height = preview.cells.len();
    match direction {
        Direction::East => (0..height).map(|z| water(preview, width - 1, z)).collect(),
        Direction::West => (0..height).map(|z| water(preview, 0, z)).collect(),
        Direction::North => (0..width).map(|x| water(preview, x, 0)).collect(),
        Direction::South => (0..width).map(|x| water(preview, x, height - 1)).collect(),
        Direction::Same => Vec::new(),
    }
}

fn seam(
    edge: &[Option<bool>],
    next: &Preview,
    previous: [i32; 4],
    direction: Direction,
) -> (usize, usize) {
    let blocks = BLOCKS as i32;
    edge.iter()
        .enumerate()
        .filter_map(|(offset, &wet)| {
            let wet = wet?;
            let adjacent_wet = match direction {
                Direction::East => water(
                    next,
                    ((previous[2] + 1 - next.min_cx) * blocks) as usize,
                    offset,
                ),
                Direction::West => water(
                    next,
                    ((previous[0] - next.min_cx) * blocks - 1) as usize,
                    offset,
                ),
                Direction::North => water(
                    next,
                    offset,
                    ((previous[1] - next.min_cz) * blocks - 1) as usize,
                ),
                Direction::South => water(
                    next,
                    offset,
                    ((previous[3] + 1 - next.min_cz) * blocks) as usize,
                ),
                Direction::Same => None,
            }?;
            Some(wet && adjacent_wet)
        })
        .fold((0, 0), |(sampled, wet), connected| {
            (sampled + 1, wet + usize::from(connected))
        })
}
