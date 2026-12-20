//! Spatial subdivision for ray tracing. Keep each Anvil section intact,
//! including its global neighbour halo. Split only if bounding-box surface
//! weighted by section count drops enough to justify an extra object.
use super::{section::Section, Pos};
use std::collections::BTreeSet;

type Part<'a> = (Pos, &'a Section);
fn cost(parts: &[Part<'_>]) -> u64 {
    let (mut lo, mut hi) = (parts[0].0, parts[0].0);
    for &(p, _) in parts {
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    let [x, y, z] = [0, 1, 2].map(|i| (hi[i] - lo[i] + 1) as u64);
    (x * y + x * z + y * z) * parts.len() as u64
}

pub(super) fn split(parts: &mut [Part<'_>], depth: u8, cuts: &mut BTreeSet<Pos>) {
    if parts.len() < 32 || depth >= 2 {
        return;
    }
    let mut best = cost(parts) * 3 / 4;
    let mut pivot = None;
    for axis in 0..3 {
        parts.sort_unstable_by_key(|(p, _)| (p[axis], *p));
        for n in 1..8 {
            let at = parts.len() * n / 8;
            let v = parts[at].0[axis];
            let j = parts.partition_point(|(p, _)| p[axis] < v);
            if j < 8 || parts.len() - j < 8 {
                continue;
            }
            let score = cost(&parts[..j]) + cost(&parts[j..]);
            if score < best {
                best = score;
                pivot = Some((axis, j));
            }
        }
    }
    if let Some((axis, j)) = pivot {
        parts.sort_unstable_by_key(|(p, _)| (p[axis], *p));
        let (a, b) = parts.split_at_mut(j);
        split(a, depth + 1, cuts);
        split(b, depth + 1, cuts);
        cuts.insert(b[0].0);
    } else {
        parts.sort_unstable_by_key(|(p, _)| *p);
    }
}
#[test]
fn distant_bands_split_without_duplicates() {
    let section = Section::Single(1);
    let mut parts: Vec<_> = (0..32)
        .map(|i| ([i % 4, if i < 16 { -4 } else { 12 }, i % 16 / 4], &section))
        .collect();
    let mut cuts = BTreeSet::new();
    split(&mut parts, 0, &mut cuts);
    assert_eq!(cuts.len(), 1);
    assert_eq!(parts.iter().map(|p| p.0).collect::<BTreeSet<_>>().len(), 32);
    assert_eq!(parts[16].0[1], 12);
}
