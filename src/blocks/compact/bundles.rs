//! Share recurring combinations of textured faces with one point per anchor.
//! Large rectangles and rare patterns stay on the ordinary instancing path.
use super::{Face, Mesh, Model, Pos, Repeat, Result, Stats};
use std::collections::{BTreeMap, HashMap};
use std::io::Write;

pub type Plane = ((u16, u16, u16), [u8; 3]);
#[derive(Default)]
pub struct Bundles {
    pub cells: Vec<(Pos, Plane)>,
}

impl Bundles {
    pub fn emit(
        &mut self,
        models: &[Model],
        stats: &mut Stats,
        singles: &mut BTreeMap<Repeat, Vec<Pos>>,
        out: &mut impl Write,
    ) -> Result<Vec<[i32; 4]>> {
        let mut points = Vec::new();
        if self.cells.is_empty() {
            return Ok(points);
        }
        let mut groups = HashMap::<Vec<Plane>, Vec<Pos>>::new();
        self.cells.sort_unstable();
        let fallback = |((id, v, i), span): Plane, p, singles: &mut BTreeMap<Repeat, Vec<Pos>>| {
            singles
                .entry(Repeat::Face(id, v.into(), i.into(), span.map(i32::from)))
                .or_default()
                .push(p);
        };
        for cell in self.cells.chunk_by(|a, b| a.0 == b.0) {
            let p = cell[0].0;
            if !(2..=6).contains(&cell.len()) {
                for &(_, plane) in cell {
                    fallback(plane, p, singles);
                }
                continue;
            }
            let mut pattern = [Plane::default(); 6];
            for (dst, (_, plane)) in pattern.iter_mut().zip(cell) {
                *dst = *plane;
            }
            let key = &pattern[..cell.len()];
            if let Some(list) = groups.get_mut(key) {
                list.push(p);
            } else {
                groups.insert(key.to_vec(), vec![p]);
            }
        }
        self.cells.clear();
        // Allocate scarce prototypes to frequent bundles first, with stable ties.
        let mut ranked: Vec<_> = groups.into_iter().collect();
        let benefit =
            |(planes, positions): &(Vec<Plane>, Vec<Pos>)| (planes.len() - 1) * positions.len();
        ranked.sort_unstable_by(|a, b| benefit(b).cmp(&benefit(a)).then_with(|| a.0.cmp(&b.0)));
        for (pattern, positions) in ranked {
            let index = if let Some(&idx) = stats.bundles.get(&pattern) {
                idx
            } else if positions.len() * (pattern.len() - 1) >= 128
                && stats.bundles.len() < 576
                && stats.model_count() < 2048
            {
                let idx = stats.model_count() as u32;
                let mut mesh = Mesh::default();
                for &((id, v, i), span) in &pattern {
                    let f: &Face = &models[id as usize].variants[v as usize][i as usize];
                    mesh.add(f, [0; 3], span.map(i32::from));
                }
                stats.stored += mesh.count() as u64;
                mesh.send(out, "T", [0; 3], idx)?;
                stats.bundles.insert(pattern, idx);
                idx
            } else {
                // Reuse a known subset instead of emitting one point for
                // every face of a rare combination. Never reuse a face twice.
                let mut rest = pattern;
                if rest.len() >= 3 {
                    let matched = (0..rest.len()).find_map(|skip| {
                        let mut subset = rest.clone();
                        let extra = subset.remove(skip);
                        stats.bundles.get(&subset).map(|&idx| (idx, extra))
                    });
                    if let Some((idx, extra)) = matched {
                        for &[x, y, z] in &positions {
                            points.push([x, -z, y, idx as i32]);
                            fallback(extra, [x, y, z], singles);
                        }
                        rest.clear();
                    }
                }
                for plane in rest {
                    for &p in &positions {
                        fallback(plane, p, singles);
                    }
                }
                continue;
            };
            for [x, y, z] in positions {
                points.push([x, -z, y, index as i32]);
            }
        }
        Ok(points)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recurring_faces_are_shared_without_losing_rare_layers() {
        let face = |mat| Face {
            v: [[0.; 3]; 4],
            uv: [[0.; 2]; 4],
            cull: 6,
            mat,
            opaque: false,
            repeat: false,
            missing: false,
            axis: None,
            source: (0, 0, 0),
        };
        let model = Model {
            variants: vec![vec![face(1), face(2), face(3)]],
            ..Default::default()
        };
        let mut batch = Bundles::default();
        for x in 0..128 {
            batch.cells.push(([x, 0, 0], ((0, 0, 1), [1; 3])));
            batch.cells.push(([x, 0, 0], ((0, 0, 0), [1; 3])));
        }
        batch.cells.push(([0, 1, 0], ((0, 0, 1), [1; 3])));
        for i in 0..3 {
            batch.cells.push(([1, 1, 0], ((0, 0, i), [1; 3])));
        }
        let mut stats = Stats::default();
        let mut singles = BTreeMap::new();
        let result = batch
            .emit(&[model], &mut stats, &mut singles, &mut Vec::new())
            .unwrap();
        assert_eq!(result.len(), 129);
        assert!(result.iter().all(|p| p[3] == 0));
        assert_eq!(stats.stored, 2);
        assert_eq!(singles.len(), 2);
        assert_eq!(singles.values().next().unwrap(), &[[0, 1, 0]]);
        assert_eq!(singles.values().last().unwrap(), &[[1, 1, 0]]);
    }
}
