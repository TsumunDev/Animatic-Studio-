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
    #[serde(skip)]
    pub source: (u16, u16, u16),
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
        self.opaque && self.full_face()
    }
    pub(super) fn full_face(&self) -> bool {
        !self.missing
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
        // A decal or the top of a snow layer need not sit on a block
        // boundary. Permission to repeat never grants coverage or culling.
        self.axis = (self.repeat && !self.missing)
            .then(|| (0..3).find(|&n| self.repeat_axes(n) != 0))
            .flatten();
        Ok(())
    }
    // Bits for the two in-plane directions, in the same order as Batch.
    // On an animation strip one UV direction can cross an entire tile,
    // while the other must stay inside the selected frame.
    pub fn repeat_axes(&self, n: usize) -> u8 {
        if !self.v.iter().all(|v| v[n] == self.v[0][n])
            || !self.uv.iter().flatten().all(|v| (0.0..=1.0).contains(v))
            || !(0..4).all(|i| {
                edge(self.v[i], self.v[(i + 1) % 4]) && edge(self.uv[i], self.uv[(i + 1) % 4])
            })
            || self.v[0] == self.v[2]
            || self.v[1] == self.v[3]
            || self.uv[0] == self.uv[2]
            || self.uv[1] == self.uv[3]
        {
            return 0;
        }
        let mut flags = 0;
        for t in [1, 3] {
            let bit = usize::from(self.v[0][(n + 1) % 3] == self.v[t][(n + 1) % 3]);
            let axis = (n + 1 + bit) % 3;
            let u = usize::from(self.uv[0][0] == self.uv[t][0]);
            if self.v[0][axis] == self.v[t][axis]
                || self.v[0][axis] != self.v[4 - t][axis]
                || self.uv[0][u] != self.uv[4 - t][u]
            {
                return 0;
            }
            if self.v.iter().all(|p| unit(p[axis])) && self.uv.iter().all(|p| unit(p[u])) {
                flags |= 1 << bit;
            }
        }
        flags
    }
    fn scaled_uv(&self, span: Pos) -> [[f32; 2]; 4] {
        let mut uv = self.uv;
        for t in [1, 3] {
            let axis = (0..3).find(|&a| self.v[0][a] != self.v[t][a]).unwrap();
            let u = usize::from(self.uv[0][0] == self.uv[t][0]);
            if span[axis] == 1 {
                continue;
            }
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
fn runs(cells: &mut [(i32, i32)], mut emit: impl FnMut(i32, i32, i32, i32)) {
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
// Evaluate both sweep axes independently. Keep the existing cover on ties.
// Each pass emits disjoint exact runs per layer, including duplicate cells.
pub fn rectangles(cells: &mut [(i32, i32)], axes: u8, mut emit: impl FnMut(i32, i32, i32, i32)) {
    if axes != 3 {
        debug_assert!(matches!(axes, 1 | 2));
        if axes == 2 {
            for p in cells.iter_mut() {
                *p = (p.1, p.0);
            }
        }
        cells.sort_unstable();
        let mut i = 0;
        while i < cells.len() {
            let (y, x) = cells[i];
            let mut end = x + 1;
            i += 1;
            while i < cells.len() && cells[i] == (y, end) {
                i += 1;
                end += 1;
            }
            if axes == 1 {
                emit(x, y, end - x, 1);
            } else {
                emit(y, x, 1, end - x);
            }
        }
        return;
    }
    if cells.len() < 3 {
        runs(cells, emit);
        return;
    }
    let mut first = Vec::new();
    runs(cells, |x, y, w, h| first.push((x, y, w, h)));
    if first.len() > 1 {
        for p in cells.iter_mut() {
            *p = (p.1, p.0);
        }
        let mut second = Vec::new();
        runs(cells, |y, x, h, w| second.push((x, y, w, h)));
        if second.len() < first.len() {
            first = second;
        }
    }
    // Runs can miss a good cover on stepped terrain. Try growing a strip
    // through longer neighbours too. Never discard overlaps or enlarge UVs.
    if first.len() >= 4 && first.len() < cells.len() {
        for transpose in [true, false] {
            if let Some(better) = greedy(cells, transpose, first.len()) {
                first = better;
            }
            if transpose {
                for p in cells.iter_mut() {
                    *p = (p.1, p.0);
                }
            }
        }
    }
    for (x, y, w, h) in first {
        emit(x, y, w, h);
    }
}
type Rect = (i32, i32, i32, i32);

fn greedy(cells: &[(i32, i32)], transpose: bool, limit: usize) -> Option<Vec<Rect>> {
    let (mut y0, mut x0) = cells[0];
    let (mut y1, mut x1) = cells[0];
    for &(y, x) in cells {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    let stride = (x1 - x0 + 2) as usize;
    let size = stride * (y1 - y0 + 2) as usize;
    if size > 262144 || size > cells.len() * 16 {
        return None;
    }
    let mut bits = vec![false; size];
    for &(y, x) in cells {
        let v = &mut bits[(y - y0) as usize * stride + (x - x0) as usize];
        if *v {
            return None;
        }
        *v = true;
    }
    let mut rects = Vec::new();
    for i in 0..size {
        if !bits[i] {
            continue;
        }
        if rects.len() + 1 >= limit {
            return None;
        }
        let mut w = 1;
        while bits[i + w] {
            w += 1;
        }
        let mut j = i;
        while bits[j..j + w].iter().all(|v| *v) {
            bits[j..j + w].fill(false);
            j += stride;
        }
        let x = x0 + (i % stride) as i32;
        let y = y0 + (i / stride) as i32;
        let (w, h) = (w as i32, ((j - i) / stride) as i32);
        rects.push(if transpose {
            (y, x, h, w)
        } else {
            (x, y, w, h)
        });
    }
    Some(rects)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_small_plane_covers_preserve_multiplicity() {
        for mask in 1u32..4096 {
            let mut cells: Vec<_> = (0..12)
                .filter(|i| mask & (1 << i) != 0)
                .map(|i| (i / 4 - 2, i % 4 - 2))
                .collect();
            if mask % 7 == 0 {
                cells.push(cells[0]);
            }
            let mut expected = cells.clone();
            let mut actual = vec![];
            rectangles(&mut cells, 3, |x, y, w, h| {
                for j in y..y + h {
                    for i in x..x + w {
                        actual.push((j, i));
                    }
                }
            });
            expected.sort_unstable();
            actual.sort_unstable();
            assert_eq!(actual, expected);
        }
    }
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
            source: (0, 0, 0),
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
            rectangles(&mut cells.clone(), 3, |x, y, w, h| {
                for j in y..y + h {
                    for i in x..x + w {
                        actual.push((j, i));
                    }
                }
            });
            actual.sort_unstable();
            cells.sort_unstable();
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
            source: (0, 0, 0),
        };
        face.classify().unwrap();
        assert_eq!(face.axis, Some(2));
        assert_eq!(
            face.scaled_uv([3, 5, 1]),
            [[1., 0.], [-4., 0.], [-4., 3.], [1., 3.]]
        );
        let mut strip = face.clone();
        strip.uv = strip.uv.map(|[u, v]| [u, 0.875 + v / 8.]);
        strip.classify().unwrap();
        assert_eq!(strip.axis, Some(2));
        assert_eq!(strip.repeat_axes(2), 2);
        let mut spans = Vec::new();
        rectangles(
            &mut [(0, 0), (1, 0), (0, 1), (1, 1)],
            strip.repeat_axes(2),
            |x, y, w, h| spans.push((x, y, w, h)),
        );
        assert_eq!(spans, [(0, 0, 1, 2), (1, 0, 1, 2)]);
        assert_eq!(
            strip.scaled_uv([1, 2, 1]),
            [[1., 0.875], [-1., 0.875], [-1., 1.], [1., 1.]]
        );
        let mut cutout = face.clone();
        cutout.opaque = false;
        cutout.classify().unwrap();
        assert!(!cutout.covers());
        assert_eq!(cutout.axis, Some(2));
        let mut offset = face.clone();
        offset.cull = 6;
        for v in &mut offset.v {
            v[2] += 1.0 / 1024.;
        }
        offset.classify().unwrap();
        assert_eq!(offset.axis, Some(2));
        assert!(!offset.covers());
        offset.v[2][2] = 1.;
        offset.classify().unwrap();
        assert_eq!(offset.axis, None);
        for i in 0..4 {
            let mut f = face.clone();
            f.axis = None;
            match i {
                0 => f.repeat = false,
                1 => f.uv[0][0] = 0.5,
                2 => f.v[0][2] = 0.999,
                _ => f.cull = 4,
            }
            f.classify().unwrap();
            assert_eq!(f.axis, (i == 3).then_some(2));
            assert_eq!(f.cull, if i < 2 { 5 } else { 6 });
        }
    }
}
