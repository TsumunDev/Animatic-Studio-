//! Section-local meshing of *full voxel cubes*, not Minecraft block models.
//!
//! The halo distinguishes hidden interfaces from exposed selection edges. A caller
//! that wants a closed cut returns air outside its selection; a caller meshing many
//! adjacent sections samples the actual neighboring sections (also along Y).
//! Vertices use Minecraft XYZ; quads wind counterclockwise as seen from outside.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Block {
    Air,
    Opaque(u32),
    Transparent(u32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    /// One quad per visible voxel face. Useful as a geometry reference.
    Cull,
    /// Merge rectangular runs sharing the same material, orientation and opacity.
    Greedy,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Quad {
    pub vertices: [[i32; 3]; 4],
    pub material: u32,
}

const N: usize = 16;
const PAD: usize = N + 2;
const LAYER: usize = N * N;

fn offset(x: i32, y: i32, z: i32) -> usize {
    ((y + 1) as usize * PAD + (z + 1) as usize) * PAD + (x + 1) as usize
}

// Opaque walls stay visible through transparent neighbors. Where unlike
// transparent materials touch we keep one interface, not two coplanar quads:
// the lower global material id owns it. This is a deterministic approximation,
// not Blender refraction or Minecraft's fluid/leaf-specific rendering.
fn visible(current: Block, neighbor: Block) -> bool {
    match (current, neighbor) {
        (Block::Air, _) | (_, Block::Opaque(_)) => false,
        (_, Block::Air) | (Block::Opaque(_), Block::Transparent(_)) => true,
        (Block::Transparent(a), Block::Transparent(b)) => a < b,
    }
}

/// Samples the 16³ interior and (on nonempty sections) six 16² face halos once
/// each. No diagonal halo, world-sized allocation, or neighboring section output.
/// Material ids must have the same meaning on both sides of each section seam.
/// Traversal and greedy rectangle ties are fixed: XYZ, negative then positive,
/// ascending plane, ascending row/column, expand width before height.
pub fn mesh_section(
    mode: Mode,
    sample: impl Fn(i32, i32, i32) -> Block,
    mut emit: impl FnMut(Quad),
) {
    let mut cells = vec![Block::Air; PAD * PAD * PAD];
    let mut occupied = false;
    for y in 0..N as i32 {
        for z in 0..N as i32 {
            for x in 0..N as i32 {
                let b = sample(x, y, z);
                occupied |= b != Block::Air;
                cells[offset(x, y, z)] = b;
            }
        }
    }
    if !occupied {
        return;
    }
    let strides = [1, PAD * PAD, PAD];
    for axis in 0..3 {
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        for sign in [-1, 1] {
            let neighbor_delta = sign * strides[axis] as i32;
            let mut xyz = [0; 3];
            xyz[axis] = if sign < 0 { -1 } else { N as i32 };
            for row in 0..N {
                xyz[v] = row as i32;
                for col in 0..N {
                    xyz[u] = col as i32;
                    let [x, y, z] = xyz;
                    cells[offset(x, y, z)] = sample(x, y, z);
                }
            }

            for plane in 0..N {
                let mut mask = [Block::Air; LAYER];
                xyz[axis] = plane as i32;
                xyz[u] = 0;
                xyz[v] = 0;
                let [x, y, z] = xyz;
                let base = offset(x, y, z);
                for (n, entry) in mask.iter_mut().enumerate() {
                    let i = base + (n % N) * strides[u] + (n / N) * strides[v];
                    let b = cells[i];
                    if visible(b, cells[(i as i32 + neighbor_delta) as usize]) {
                        *entry = b;
                    }
                }
                for n in 0..LAYER {
                    let block = mask[n];
                    let material = match block {
                        Block::Air => continue,
                        Block::Opaque(m) | Block::Transparent(m) => m,
                    };
                    let col = n % N;
                    let row = n / N;
                    let (mut width, mut height) = (1, 1);
                    if mode == Mode::Greedy {
                        while col + width < N && mask[n + width] == block {
                            width += 1;
                        }
                        while row + height < N {
                            let next = n + height * N;
                            if mask[next..next + width].iter().any(|&b| b != block) {
                                break;
                            }
                            height += 1;
                        }
                    }
                    for h in 0..height {
                        mask[n + h * N..n + h * N + width].fill(Block::Air);
                    }

                    let mut a = [0; 3];
                    a[axis] = plane as i32 + i32::from(sign > 0);
                    a[u] = col as i32;
                    a[v] = row as i32;
                    let (mut b, mut d) = (a, a);
                    b[u] += width as i32;
                    d[v] += height as i32;
                    let mut c = b;
                    c[v] = d[v];
                    emit(Quad {
                        vertices: if sign > 0 { [a, b, c, d] } else { [a, d, c, b] },
                        material,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn mesh(mode: Mode, sample: impl Fn(i32, i32, i32) -> Block) -> Vec<Quad> {
        let mut result = Vec::new();
        mesh_section(mode, sample, |q| result.push(q));
        result
    }

    fn inside(x: i32, y: i32, z: i32) -> bool {
        [x, y, z].iter().all(|v| (0..16).contains(v))
    }

    // Expand rectangle areas back into (normal axis, sign, plane, u, v, material).
    // Independent of the traversal; duplicate faces and degenerate winding fail.
    type UnitFace = (usize, i32, i32, i32, i32, u32);
    fn faces(quads: &[Quad]) -> BTreeSet<UnitFace> {
        let mut out = BTreeSet::new();
        for q in quads {
            let [a, b, c, d] = q.vertices;
            for k in 0..3 {
                assert_eq!(b[k] + d[k] - a[k], c[k]);
            }
            let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let ad = [d[0] - a[0], d[1] - a[1], d[2] - a[2]];
            let normal = [
                ab[1] * ad[2] - ab[2] * ad[1],
                ab[2] * ad[0] - ab[0] * ad[2],
                ab[0] * ad[1] - ab[1] * ad[0],
            ];
            assert_eq!(normal.iter().filter(|&&n| n != 0).count(), 1);
            let k = normal.iter().position(|&n| n != 0).unwrap();
            let (u, v) = ((k + 1) % 3, (k + 2) % 3);
            for j in a[v].min(c[v])..a[v].max(c[v]) {
                for i in a[u].min(c[u])..a[u].max(c[u]) {
                    assert!(out.insert((k, normal[k].signum(), a[k], i, j, q.material)));
                }
            }
        }
        out
    }

    #[test]
    fn empty_section_does_not_read_halo() {
        let s = mesh(Mode::Greedy, |x, y, z| {
            assert!(inside(x, y, z));
            Block::Air
        });
        assert!(s.is_empty());
    }

    #[test]
    fn solid_section_has_six_outward_faces() {
        let sample = |x, y, z| {
            if inside(x, y, z) {
                Block::Opaque(0)
            } else {
                Block::Air
            }
        };
        let merged = mesh(Mode::Greedy, sample);
        assert_eq!(merged.len(), 6);
        let reference = mesh(Mode::Cull, sample);
        assert_eq!(reference.len(), 1536);
        let f = faces(&merged);
        assert_eq!(f, faces(&reference));
        assert!(f
            .iter()
            .all(|&(_, sign, p, _, _, _)| (sign, p) == (-1, 0) || (sign, p) == (1, 16)));
    }

    #[test]
    fn actual_neighbor_sections_hide_the_shared_face_in_all_six_directions() {
        for k in 0..3 {
            for side in [-1, 16] {
                let sample = |x, y, z| {
                    let p = [x, y, z];
                    if inside(x, y, z)
                        || (p[k] == side
                            && (0..16).contains(&p[(k + 1) % 3])
                            && (0..16).contains(&p[(k + 2) % 3]))
                    {
                        Block::Opaque(2)
                    } else {
                        Block::Air
                    }
                };
                let q = mesh(Mode::Greedy, sample);
                assert_eq!(q.len(), 5);
                assert!(!faces(&q)
                    .iter()
                    .any(|&(axis, sign, _, _, _, _)| axis == k
                        && sign == if side < 0 { -1 } else { 1 }));
            }
        }
    }

    #[test]
    fn transparent_interfaces_are_single_and_not_confused_with_opaque_walls() {
        for (lhs, rhs, expected) in [
            (Block::Opaque(7), Block::Opaque(8), None),
            (Block::Transparent(3), Block::Transparent(3), None),
            (Block::Transparent(4), Block::Transparent(3), Some((-1, 3))),
            (Block::Opaque(7), Block::Transparent(3), Some((1, 7))),
            (Block::Transparent(3), Block::Opaque(7), Some((-1, 7))),
        ] {
            let sample = |x, y, z| match (x, y, z) {
                (6, 7, 5) => lhs,
                (7, 7, 5) => rhs,
                _ => Block::Air,
            };
            for mode in [Mode::Greedy, Mode::Cull] {
                let f = faces(&mesh(mode, sample));
                let at_interface: Vec<_> = f
                    .iter()
                    .filter(|&&(axis, _, p, u, v, _)| (axis, p, u, v) == (0, 7, 7, 5))
                    .map(|&(_, s, _, _, _, m)| (s, m))
                    .collect();
                assert_eq!(at_interface, expected.into_iter().collect::<Vec<_>>());
            }
        }
    }

    #[test]
    fn mixed_cube_surface_and_materials_match_culling_exactly() {
        let sample = |x: i32, y: i32, z: i32| {
            let n = (x * 1471 + y * 83 + z * 71 + (x * y * z) * 17).rem_euclid(23);
            match n {
                0..=4 => Block::Air,
                5..=15 => Block::Opaque((n % 3) as u32),
                _ => Block::Transparent((n % 2 + 3) as u32),
            }
        };
        let merged = mesh(Mode::Greedy, sample);
        assert_eq!(merged, mesh(Mode::Greedy, sample));
        let baseline = mesh(Mode::Cull, sample);
        assert!(merged.len() < baseline.len());
        assert_eq!(faces(&merged), faces(&baseline));
    }
}
