use super::{Pos, Result};
use serde::Deserialize;
use std::{collections::HashMap, io::Write};

#[derive(Deserialize, Clone)]
pub struct Face {
    pub v: [[f32; 3]; 4],
    pub uv: [[f32; 2]; 4],
    pub mat: u32,
    pub cull: u8,
    pub opaque: bool,
    pub repeat: bool,
    pub missing: bool,
    #[serde(skip)]
    pub axis: Option<usize>,
}
fn unit(v: f32) -> bool {
    v == 0. || v == 1.
}
fn edge<const N: usize>(a: [f32; N], b: [f32; N]) -> bool {
    a.iter().zip(b).filter(|(l, r)| **l != *r).count() == 1
}
fn square<const N: usize>(q: &[[f32; N]; 4]) -> bool {
    q.iter().flatten().copied().all(unit)
        && q[0] != q[2]
        && q[1] != q[3]
        && (0..4).all(|i| edge(q[i], q[(i + 1) % 4]))
}
impl Face {
    pub fn covers(&self) -> bool {
        self.opaque
            && !self.missing
            && self.cull < 6
            && square(&self.v)
            && self
                .v
                .iter()
                .all(|v| v[usize::from(self.cull / 2)] == f32::from(self.cull % 2))
            && self.uv.iter().flatten().all(|x| (0.0..=1.0).contains(x))
    }
    pub fn classify(&mut self) -> Result<()> {
        if self.mat >= 8192
            || self.cull > 6
            || self
                .v
                .iter()
                .flatten()
                .chain(self.uv.iter().flatten())
                .any(|x| !x.is_finite() || x.abs() > 4096.)
        {
            return Err("Face invalide dans la palette.".into());
        }
        // A pack may tag slanted blades or protruding decorations with cullface.
        // A full neighbour only proves coverage of its unit square. Preserve
        // geometry outside it, including faces pointing at a different plane.
        if self.cull < 6 {
            let axis = usize::from(self.cull / 2);
            let edge = f32::from(self.cull % 2);
            if self
                .v
                .iter()
                .any(|v| v[axis] != edge || v.iter().any(|n| !(0.0..=1.0).contains(n)))
            {
                self.cull = 6;
            }
        }
        // Only full unit quads carrying exactly one full UV tile may repeat.
        self.axis = if self.repeat && self.covers() && square(&self.uv) {
            Some(usize::from(self.cull / 2))
        } else {
            None
        };
        Ok(())
    }
    fn scaled_uv(&self, span: Pos) -> [[f32; 2]; 4] {
        let mut uv = self.uv;
        for t in [1, 3] {
            let axis = (0..3).find(|&a| self.v[0][a] != self.v[t][a]).unwrap();
            let u = usize::from(self.uv[0][0] == self.uv[t][0]);
            for (dst, src) in uv.iter_mut().zip(self.uv) {
                dst[u] = self.uv[0][u] + (src[u] - self.uv[0][u]) * span[axis] as f32;
            }
        }
        uv
    }
}
#[derive(Default)]
pub struct Mesh {
    index: HashMap<[u32; 3], u32>,
    xyz: Vec<f32>,
    loops: Vec<u32>,
    uv: Vec<f32>,
    mats: Vec<u32>,
}
impl Mesh {
    pub fn count(&self) -> usize {
        self.mats.len()
    }
    pub fn add(&mut self, f: &Face, p: Pos, span: Pos) {
        let uv = if span == [1; 3] {
            f.uv
        } else {
            f.scaled_uv(span)
        };
        for (v, t) in f.v.iter().zip(uv) {
            let [x, y, z] = [0, 1, 2].map(|i| p[i] as f32 + v[i] * span[i] as f32);
            let xyz = [x, -z, y];
            let idx = self.index.entry(xyz.map(f32::to_bits)).or_insert_with(|| {
                let i = self.xyz.len() / 3;
                self.xyz.extend(xyz);
                i as u32
            });
            self.loops.push(*idx);
            self.uv.extend(t);
        }
        self.mats.push(f.mat);
    }
    pub fn send(&mut self, out: &mut impl Write, tag: &str, loc: Pos, id: u32) -> Result<()> {
        if self.count() == 0 {
            return Ok(());
        }
        writeln!(
            out,
            "{tag} {} {} {} {id} {} {}",
            loc[0],
            loc[1],
            loc[2],
            self.xyz.len() / 3,
            self.count()
        )?;
        for v in &self.xyz {
            out.write_all(&v.to_le_bytes())?;
        }
        for v in &self.loops {
            out.write_all(&v.to_le_bytes())?;
        }
        for v in &self.uv {
            out.write_all(&v.to_le_bytes())?;
        }
        for v in &self.mats {
            out.write_all(&v.to_le_bytes())?;
        }
        self.xyz.clear();
        self.loops.clear();
        self.uv.clear();
        self.mats.clear();
        self.index.clear();
        Ok(())
    }
}

// Sorted row runs of identical width are extended through adjacent rows.
// Input pairs are (row, column). No empty cells are ever covered.
pub fn rectangles(cells: &mut [(i32, i32)], mut emit: impl FnMut(i32, i32, i32, i32)) {
    cells.sort_unstable();
    let mut runs = Vec::new();
    let mut i = 0;
    while i < cells.len() {
        let (y, x) = cells[i];
        let mut end = x + 1;
        i += 1;
        while i < cells.len() && cells[i] == (y, end) {
            end += 1;
            i += 1;
        }
        runs.push((x, end, y));
    }
    runs.sort_unstable();
    let mut i = 0;
    while i < runs.len() {
        let (x, end, y) = runs[i];
        i += 1;
        let mut h = 1;
        while i < runs.len() && runs[i] == (x, end, y + h) {
            h += 1;
            i += 1;
        }
        emit(x, y, end - x, h);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protruding_grass_never_uses_the_cube_occlusion_mask() {
        let mut blade = Face {
            v: [
                [0., 1., 0.],
                [0., 1.25, -0.1],
                [0.5, 1.25, -0.1],
                [0.5, 1., 0.],
            ],
            uv: [[0., 0.]; 4],
            mat: 1,
            opaque: false,
            repeat: false,
            cull: 3,
            missing: false,
            axis: None,
        };
        blade.classify().unwrap();
        assert_eq!(blade.cull, 6);
        assert!(super::super::visible(&blade, 63));
    }
    #[test]
    fn exact_cover_with_holes() {
        for seed in 0..31 {
            let mut cells: Vec<_> = (-6..5)
                .flat_map(|x| (-4..8).map(move |y| (y, x)))
                .filter(|(y, x)| (x * 17 + y * 3 + seed) % 7 != 0)
                .collect();
            let mut actual = vec![];
            rectangles(&mut cells, |x, y, w, h| {
                for j in y..y + h {
                    for i in x..x + w {
                        actual.push((j, i));
                    }
                }
            });
            actual.sort_unstable();
            assert_eq!(actual, cells);
        }
    }
    #[test]
    fn repeat_rotated_uv_without_stretching() {
        let mut face = Face {
            v: [[0., 1., 1.], [0., 0., 1.], [1., 0., 1.], [1., 1., 1.]],
            uv: [[1., 0.], [0., 0.], [0., 1.], [1., 1.]],
            mat: 1,
            opaque: true,
            repeat: true,
            cull: 5,
            missing: false,
            axis: None,
        };
        face.classify().unwrap();
        assert_eq!(face.axis, Some(2));
        assert_eq!(
            face.scaled_uv([3, 5, 1]),
            [[1., 0.], [-4., 0.], [-4., 3.], [1., 3.]]
        );
        for i in 0..4 {
            let mut f = face.clone();
            f.axis = None;
            match i {
                0 => f.opaque = false,
                1 => f.uv[0][0] = 0.5,
                2 => f.v[0][2] = 0.999,
                _ => f.cull = 4,
            }
            f.classify().unwrap();
            assert!(f.axis.is_none());
            assert_eq!(f.cull, if i < 2 { 5 } else { 6 });
        }
    }
}
