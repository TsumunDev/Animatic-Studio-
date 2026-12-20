//! Compute the same corner from either side of an Anvil section boundary.
use super::{occlusion::Boundary, Face, Grid, Pos, SEALED};
use crate::world::BlockState;
mod stairs;

#[derive(Clone, Copy, Default)]
pub struct Liquid {
    kind: u8,
    level: u8,
    pub overlay: bool,
    stair_quarters: u8,
    lo: f32,
    hi: f32,
}
impl Liquid {
    pub fn present(self) -> bool {
        self.kind != 0
    }
    fn depth(self) -> f32 {
        if self.level == 0 || self.level >= 8 {
            8. / 9.
        } else {
            (8 - self.level) as f32 / 9.
        }
    }
    fn parse(s: &BlockState) -> Self {
        let prop = |k: &str| {
            s.properties
                .iter()
                .find(|(key, _)| key == k)
                .map(|p| p.1.as_str())
        };
        let kind = match s.id.as_str() {
            "minecraft:lava" => 2,
            "minecraft:water" | "minecraft:bubble_column" => 1,
            _ => 0,
        };
        let overlay = kind == 0
            && (prop("waterlogged") == Some("true")
                || matches!(
                    s.id.as_str(),
                    "minecraft:kelp"
                        | "minecraft:kelp_plant"
                        | "minecraft:seagrass"
                        | "minecraft:tall_seagrass"
                ));
        let slab = s.id.ends_with("_slab");
        let stair = overlay && s.id.starts_with("minecraft:") && s.id.ends_with("_stairs");
        let stair_quarters = if stair {
            stairs::open(prop("facing"), prop("shape"))
        } else {
            0
        };
        let half = if slab {
            prop("type")
        } else if stair {
            prop("half")
        } else {
            None
        };
        let lo = if half == Some("bottom") { 0.5 } else { 0. };
        let hi = if half == Some("top") { 0.5 } else { 1. };
        Self {
            kind: if overlay { 1 } else { kind },
            level: prop("level").and_then(|v| v.parse().ok()).unwrap_or(0),
            overlay,
            stair_quarters,
            lo,
            hi,
        }
    }
}
pub struct Water<'a> {
    grid: &'a Grid,
    states: Vec<Liquid>,
    boundaries: &'a [Boundary],
}
impl<'a> Water<'a> {
    pub fn new(grid: &'a Grid, boundaries: &'a [Boundary]) -> Self {
        let mut states = vec![Liquid::default(); 32768];
        if grid.appearance.fluids {
            for (i, s) in grid.states.iter().enumerate() {
                states[i + 1] = Liquid::parse(s);
            }
        }
        Self {
            grid,
            states,
            boundaries,
        }
    }
    pub fn state(&self, id: u16) -> Liquid {
        self.states[(id & SEALED) as usize]
    }
    fn at(&self, p: Pos) -> usize {
        self.grid
            .data
            .get(&p.map(|v| v.div_euclid(16)))
            .map_or(0, |s| {
                (s[(((p[1] & 15) << 8) | ((p[2] & 15) << 4) | (p[0] & 15)) as usize] & SEALED)
                    as usize
            })
    }
    fn heights(&self, [x, y, z]: Pos, kind: u8) -> [f32; 9] {
        std::array::from_fn(|i| {
            let a = x + i as i32 % 3 - 1;
            let b = z + i as i32 / 3 - 1;
            let id = self.at([a, y, b]);
            let state = self.states[id];
            if state.kind == kind {
                if self.states[self.at([a, y + 1, b])].kind == kind {
                    1.
                } else {
                    state.depth()
                }
            } else if self.boundaries[id].solid() {
                -1.
            } else {
                0.
            }
        })
    }
    pub fn faces(
        &self,
        p: Pos,
        l: Liquid,
        table: &super::climate::Table,
        split: bool,
        mut emit: impl FnMut(&Face),
    ) {
        let src = if l.kind == 1 {
            &table.water
        } else {
            &table.lava
        };
        let h = self.heights(p, l.kind);
        let heights = [[1, 3, 0], [1, 5, 2], [7, 3, 6], [7, 5, 8]]
            .map(|[a, b, d]| corner(h[4], h[a], h[b], h[d]).clamp(l.lo, l.hi));
        let grad = |i: usize| if h[i] < 0. { h[4] } else { h[i] };
        let dx = grad(3) - grad(5);
        let dz = grad(1) - grad(7);
        let moving = dx.abs() + dz.abs() > 0.0001;
        for (i, delta) in crate::blocks::DIRECTIONS.iter().enumerate() {
            let j = self.at(std::array::from_fn(|k| p[k] + delta[k]));
            let neighbor = self.boundaries[j];
            if !split
                && !self.grid.keep_faces
                && !neighbor.split
                && (self.states[j].kind == l.kind || neighbor.covers_opposite(i))
            {
                continue;
            }
            if (i == 2 && l.lo > 0.) || (i == 3 && l.hi < 1.) {
                continue;
            }
            let flow = i != 2 && (i != 3 || moving);
            let mut f = src[i + if flow { 6 } else { 0 }].clone();
            let uv = f.uv;
            for (v, t) in f.v.iter_mut().zip(&mut f.uv) {
                let x = v[0];
                let z = v[2];
                let top = heights[x as usize + 2 * z as usize];
                v[1] = if v[1] > 0.5 { top } else { l.lo };
                if i == 3 && moving {
                    let (sn, cs) = dx.atan2(dz).sin_cos();
                    let u = 0.5 + ((x - 0.5) * cs - (z - 0.5) * sn) * 0.5;
                    let w = 0.5 + ((x - 0.5) * sn + (z - 0.5) * cs) * 0.5;
                    t[0] = uv[0][0] + u * (uv[3][0] - uv[0][0]);
                    t[1] = uv[0][1] + w * (uv[1][1] - uv[0][1]);
                } else if i != 3 && i != 2 {
                    t[1] = uv[1][1] + v[1] * (uv[0][1] - uv[1][1]);
                }
            }
            if i != 2 && f.v.iter().all(|v| v[1] <= l.lo) {
                continue;
            }
            if l.stair_quarters == 0 {
                emit(&f);
            } else {
                stairs::clip(&f, l.stair_quarters, &mut emit);
            }
        }
    }
}
fn corner(c: f32, a: f32, b: f32, d: f32) -> f32 {
    let mut total = 0.;
    let mut n = 0.;
    for h in [c, a, b, if a > 0. || b > 0. { d } else { -1. }] {
        if h >= 1. {
            return 1.;
        }
        if h >= 0. {
            let weight = if h >= 0.8 { 10. } else { 1. };
            total += weight * h;
            n += weight;
        }
    }
    if n > 0. {
        total / n
    } else {
        0.
    }
}
#[test]
fn slab_water_and_dry_plants() {
    let mut s = BlockState {
        id: "minecraft:oak_slab".into(),
        properties: vec![
            ("type".into(), "bottom".into()),
            ("waterlogged".into(), "true".into()),
        ],
    };
    let l = Liquid::parse(&s);
    assert!(l.overlay && l.lo == 0.5 && l.hi == 1.);
    s.properties[0].1 = "top".into();
    assert_eq!(Liquid::parse(&s).hi, 0.5);
    s.properties[1].1 = "false".into();
    assert!(!Liquid::parse(&s).present());
    s.id = "minecraft:sea_pickle".into();
    assert!(!Liquid::parse(&s).present());
}

#[test]
fn levels_and_shore() {
    let source = Liquid {
        kind: 1,
        ..Default::default()
    }
    .depth();
    let thin = Liquid {
        kind: 1,
        level: 7,
        ..Default::default()
    }
    .depth();
    assert!(source > thin && source < 1.);
    assert_eq!(corner(source, 1., thin, 0.), 1.);
    assert!(corner(source, thin, 0., 0.) < source);
    assert!((corner(source, thin, -1., 0.) - corner(thin, source, 0., -1.)).abs() < 0.00001);
}
