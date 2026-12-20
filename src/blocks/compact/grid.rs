//! A single halo shared by the whole selection. Sections with no geometry cost no space.
use super::{Pos, Result, Selection};
use crate::{
    caves::{Cell, Mask},
    world::{self, BlockState},
};
use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
};
pub const HIDDEN: u16 = 0x8000;
pub const SEALED: u16 = 0x7fff;
use super::section::Section;
#[derive(Default)]
pub struct Grid {
    pub keep_faces: bool,
    pub climate: super::climate::Climate,
    pub appearance: crate::appearance::Appearance,
    pub data: BTreeMap<Pos, Section>,
    pub states: Vec<BlockState>,
    pub bytes: usize,
}
fn intern(
    s: &BlockState,
    ids: &mut HashMap<BlockState, u16>,
    states: &mut Vec<BlockState>,
) -> Result<u16> {
    if let Some(i) = ids.get(s) {
        return Ok(*i);
    }
    if states.len() >= 8192 {
        return Err("Trop d’états de blocs différents pour le mode compact.".into());
    }
    states.push(s.clone());
    let id = states.len() as u16;
    ids.insert(s.clone(), id);
    Ok(id)
}
impl Grid {
    pub fn load(
        path: &Path,
        b: &Selection,
        side: i32,
        a: crate::appearance::Appearance,
    ) -> Result<Self> {
        let region = world::region_dir(path)?;
        let r = &b.rules;
        let mut g = Self {
            keep_faces: r.keep_faces,
            appearance: a,
            ..Default::default()
        };
        let mut ids = HashMap::new();
        let stone = if r.fill {
            intern(
                &BlockState {
                    id: "minecraft:stone".into(),
                    properties: vec![],
                },
                &mut ids,
                &mut g.states,
            )?
        } else {
            0
        };
        let mut lookup = vec![0u16; 65536];
        let mut mask = None;
        super::reader::ordered(g.appearance.biomes, &region, b, side, |x, z, ch| {
            if (r.hide || r.fill) && (x - b.x0) % side == 0 && (z - b.z0) % side == 0 {
                mask = Some(Mask::configured(
                    &region,
                    [x, z, b.x1.min(x + side - 1), b.z1.min(z + side - 1)],
                    r,
                    &g.appearance,
                )?);
            }
            let Some(ch) = ch else { return Ok(()) };
            for sy in ch.export_sections(r.fill) {
                if sy * 16 > b.y1 || sy * 16 + 15 < b.y0 {
                    continue;
                }
                let (palette, indices) = ch.section_data(sy).unwrap_or_default();
                let mut lut = Vec::with_capacity(palette.len());
                for s in palette {
                    lut.push(if super::super::is_air(&s.id) || !r.keeps(&s.id) {
                        0
                    } else {
                        intern(s, &mut ids, &mut g.states)?
                    });
                }
                if mask.is_none() && lut.iter().all(|i| *i == 0) {
                    continue;
                }
                let mut section = Box::new([0; 4096]);
                let mut active = false;
                for (i, dst) in section.iter_mut().enumerate() {
                    let mut id = lut
                        .get(indices.get(i).copied().unwrap_or(0) as usize)
                        .copied()
                        .unwrap_or(0);
                    if id == 0 && mask.is_none() {
                        continue;
                    }
                    let k = i as i32;
                    let p = [
                        x * 16 + (k & 15),
                        sy * 16 + (k >> 8),
                        z * 16 + ((k >> 4) & 15),
                    ];
                    if !(b.y0..=b.y1).contains(&p[1]) || !b.inside(p[0], p[2]) {
                        continue;
                    }
                    match mask.as_ref().map(|m| m.at(p)) {
                        Some(Cell::ClosedAir) if r.fill => id = stone,
                        Some(Cell::ClosedAir | Cell::HiddenAir) => id = SEALED,
                        _ => {}
                    }
                    if id == 0 {
                        continue;
                    }
                    if r.excluded(p) {
                        if r.air {
                            continue;
                        }
                        id |= HIDDEN;
                    }
                    *dst = id;
                    active = true;
                }
                if active {
                    if g.appearance.biomes {
                        g.climate.sample(&ch, [x, sy, z])?;
                    }
                    let section = Section::pack(section, &mut lookup);
                    g.bytes += section.bytes();
                    if g.bytes > 384 * 1024 * 1024 || g.data.len() >= 262144 {
                        return Err("Grille compressée au-delà de 384 Mio ou de 262 144 sections. Utilise la sortie par secteurs.".into());
                    }
                    g.data.insert([x, sy, z], section);
                }
            }
            Ok(())
        })?;
        Ok(g)
    }
    pub fn adjacent(&self, p: Pos) -> [&Section; 6] {
        super::super::DIRECTIONS.map(|d| {
            self.data
                .get(&[p[0] + d[0], p[1] + d[1], p[2] + d[2]])
                .unwrap_or(&Section::Single(0))
        })
    }
}
#[inline]
pub fn neighbours(a: &[u16; 4096], adj: &[&Section; 6], i: usize) -> [u16; 6] {
    [
        if i & 15 == 0 {
            adj[0][i + 15]
        } else {
            a[i - 1]
        },
        if i & 15 == 15 {
            adj[1][i - 15]
        } else {
            a[i + 1]
        },
        if i < 256 {
            adj[2][i + 3840]
        } else {
            a[i - 256]
        },
        if i >= 3840 {
            adj[3][i - 3840]
        } else {
            a[i + 256]
        },
        if i & 240 == 0 {
            adj[4][i + 240]
        } else {
            a[i - 16]
        },
        if i & 240 == 240 {
            adj[5][i - 240]
        } else {
            a[i + 16]
        },
    ]
}
