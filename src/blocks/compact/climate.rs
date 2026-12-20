//! Compact quart samples, shared across tile boundaries. Colours are sRGB
//! bytes. Blender converts the CORNER attribute to linear for the shader.
use super::{shift, Face, Grid, Mesh, Pos, Result, Stats};
use crate::world::Chunk;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashMap},
    io::Write,
};

#[derive(Default, Hash)]
pub struct Climate {
    pub names: Vec<String>,
    ids: BTreeMap<String, u16>,
    data: BTreeMap<Pos, Box<[u16; 64]>>,
}
impl Climate {
    pub fn sample(&mut self, c: &Chunk, p: Pos) -> Result<()> {
        let mut ids = Box::new([0; 64]);
        for (i, d) in ids.iter_mut().enumerate() {
            if let Some(name) = c.biome_at(
                (i % 4 * 4) as u8,
                p[1] * 16 + (i / 16 * 4) as i32,
                (i / 4 % 4 * 4) as u8,
            ) {
                *d = if let Some(&v) = self.ids.get(name) {
                    v
                } else {
                    if self.names.len() >= 1024 {
                        return Err("Plus de 1024 biomes".into());
                    }
                    self.names.push(name.to_owned());
                    let v = self.names.len() as u16;
                    self.ids.insert(name.into(), v);
                    v
                };
            }
        }
        self.data.insert(p, ids);
        Ok(())
    }
    fn get(&self, [x, y, z]: Pos) -> u16 {
        let key = [x, y, z].map(|v| v.div_euclid(4));
        self.data.get(&key).map_or(0, |ids| {
            ids[((y & 3) * 16 + (z & 3) * 4 + (x & 3)) as usize]
        })
    }
    // Integrate over the intersection with each 4x4 quart, without resampling
    // the same stored value once per block. Unknown neighbours carry no weight.
    fn blend(&self, [x, y, z]: Pos, r: i32, kind: usize, colors: &[Swatch]) -> [u8; 4] {
        let mut rgb = [0u32; 3];
        let mut weight = 0;
        let overlap = |a: i32, k: i32| (a + r + 1).min(4 * k + 4) - (a - r).max(4 * k);
        for qx in (x - r).div_euclid(4)..=(x + r).div_euclid(4) {
            for qz in (z - r).div_euclid(4)..=(z + r).div_euclid(4) {
                let id = self.get([qx, y.div_euclid(4), qz]);
                if id == 0 {
                    continue;
                }
                let w = (overlap(x, qx) * overlap(z, qz)) as u32;
                weight += w;
                for (dst, c) in rgb.iter_mut().zip(colors[id as usize][kind]) {
                    *dst += w * u32::from(c);
                }
            }
        }
        let [r, g, b] = if weight == 0 {
            colors[0][kind]
        } else {
            rgb.map(|c| ((c + weight / 2) / weight) as u8)
        };
        [r, g, b, 255]
    }
}
type Swatch = [[u8; 3]; 3];
#[derive(Default, Deserialize)]
pub struct Table {
    pub colors: Vec<Swatch>,
    pub tint: Vec<u8>,
    pub water: Vec<Face>,
    pub lava: Vec<Face>,
}
impl Table {
    pub fn validate(&mut self, g: &Grid) -> Result<()> {
        if self.colors.len() != g.climate.names.len() + 1
            || self.tint.len() > 8192
            || self.tint.iter().any(|&v| v > 3)
        {
            return Err("Palette des biomes invalide".into());
        }
        if g.appearance.fluids {
            for faces in [&mut self.water, &mut self.lava] {
                if faces.len() != 12 {
                    return Err("Palette des liquides invalide".into());
                }
                for (i, f) in faces.iter_mut().enumerate() {
                    f.classify()?;
                    if f.v.iter().flatten().any(|&v| v != 0. && v != 1.) || f.cull as usize != i % 6
                    {
                        return Err("Orientation liquide invalide".into());
                    }
                }
            }
        }
        Ok(())
    }
    pub fn kind(&self, f: &Face) -> u8 {
        self.tint.get(f.mat as usize).copied().unwrap_or(0)
    }
}

#[derive(Default)]
pub struct Detail {
    mesh: Mesh,
    colors: Vec<[u8; 4]>,
    cache: HashMap<(Pos, u8), [u8; 4]>,
}
impl Detail {
    pub fn add(&mut self, g: &Grid, table: &Table, p: Pos, origin: Pos, f: &Face) {
        self.mesh.add(f, shift(p, origin), [1; 3]);
        let kind = table.kind(f);
        if kind == 0 {
            self.colors.extend([[255; 4]; 4]);
            return;
        }
        if self.cache.len() > 131072 {
            self.cache.clear();
        }
        for v in f.v {
            let at = if g.appearance.smooth {
                std::array::from_fn(|i| p[i] + v[i].round() as i32)
            } else {
                p
            };
            self.colors
                .push(*self.cache.entry((at, kind)).or_insert_with(|| {
                    g.climate.blend(
                        at,
                        g.appearance.radius.into(),
                        usize::from(kind - 1),
                        &table.colors,
                    )
                }));
        }
    }
    pub fn flush(
        &mut self,
        origin: Pos,
        code: Option<u16>,
        stats: &mut Stats,
        out: &mut impl Write,
        force: bool,
    ) -> Result<()> {
        let n = self.mesh.count();
        if n == 0 || (!force && n < 65536) {
            return Ok(());
        }
        stats.stored += n as u64;
        stats.unmerged += n as u64;
        if code.is_some() {
            stats.objects += 1;
        }
        stats.check()?;
        self.mesh.send(
            out,
            if code.is_some() { "D" } else { "C" },
            origin,
            code.unwrap_or(0).into(),
        )?;
        out.write_all(self.colors.as_flattened())?;
        self.colors.clear();
        Ok(())
    }
}
// Both halves of a tall plant must get exactly the same translation.
pub fn plant_offset([x, _, z]: Pos, [horizontal, vertical]: [bool; 2]) -> [f32; 3] {
    let seed = i64::from(x.wrapping_mul(3129871)) ^ (i64::from(z) * 116129781);
    let n = seed
        .wrapping_mul(seed)
        .wrapping_mul(42317861)
        .wrapping_add(seed.wrapping_mul(11))
        >> 16;
    let draw = |shift: u32| ((n >> shift) & 15) as f32 / 15.;
    let axis = |shift| {
        if horizontal {
            (draw(shift) - 0.5) * 0.5
        } else {
            0.
        }
    };
    [
        axis(0),
        if vertical { (draw(4) - 1.) * 0.2 } else { 0. },
        axis(8),
    ]
}

#[test]
fn same_stem_across_sections() {
    let v = plant_offset([-24, 15, 209], [true, true]);
    assert_eq!(v, plant_offset([-24, 16, 209], [true, true]));
    assert!(v[0].abs() <= 0.25 && v[2].abs() <= 0.25 && (-0.2..=0.).contains(&v[1]));
}
#[test]
fn negative_quarts_blend_across_zero() {
    let mut c = Climate::default();
    c.data.insert([-1, 0, 0], Box::new([1; 64]));
    c.data.insert([0, 0, 0], Box::new([2; 64]));
    let rgb = [[[0; 3]; 3], [[30; 3]; 3], [[90; 3]; 3]];
    assert_eq!(c.blend([0, 0, 1], 1, 0, &rgb), [70, 70, 70, 255]);
    assert_eq!(c.blend([-1, 0, 1], 0, 0, &rgb), [30, 30, 30, 255]);
}
