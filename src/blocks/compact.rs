//! Binary scene stream. Exchange the palette once with Blender's Java model resolver.
//! No intermediate sector files. Coordinates stay in integer world space until batching.
mod geometry;
mod grid;
mod reader;
mod section;
use super::{record, Result, Selection};
use geometry::{rectangles, Face, Mesh};
use grid::{Grid, HIDDEN, SEALED};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashMap},
    ffi::OsString,
    io::{self, BufRead, BufReader, BufWriter, Read, Write},
    path::Path,
};
type Pos = [i32; 3];
type Key = (u16, usize, u8);
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Repeat {
    Model(Key),
    Face(u16, usize, usize),
}
impl Repeat {
    fn source(self, models: &[Model]) -> (&[Face], u8) {
        match self {
            Self::Model((id, v, mask)) => (&models[id as usize].variants[v], mask),
            Self::Face(id, v, i) => (std::slice::from_ref(&models[id as usize].variants[v][i]), 0),
        }
    }
}

type SliceKey = (u16, usize, usize, i32);

#[derive(Deserialize)]
struct Choice {
    salt: String,
    weights: Vec<u32>,
}
#[derive(Default, Deserialize)]
struct Model {
    choices: Vec<Choice>,
    variants: Vec<Vec<Face>>,
    #[serde(skip)]
    solid: bool,
    #[serde(skip)]
    split: bool,
    #[serde(skip)]
    closed: bool,
    #[serde(skip)]
    mask: u8,
}
impl Model {
    fn prepare(&mut self, split: bool) -> Result<()> {
        let mut size = 1;
        for c in &self.choices {
            if c.salt.len() > 256
                || c.weights.is_empty()
                || c.weights.iter().any(|w| !(1..=1_000_000).contains(w))
            {
                return Err("Poids de modèle invalide".into());
            }
            size *= c.weights.len();
            if size > 512 {
                return Err("Trop de combinaisons par bloc".into());
            }
        }
        if size != self.variants.len() {
            return Err("Palette de variantes incohérente".into());
        }
        self.solid = !split;
        self.split = split;
        self.closed = true;
        for faces in &mut self.variants {
            let mut covered = 0u8;
            for face in faces {
                face.classify()?;
                if face.covers() {
                    covered |= 1 << face.cull;
                }
                if face.cull == 6 {
                    self.closed = false;
                } else {
                    self.mask |= 1 << face.cull;
                }
            }
            self.solid &= covered == 63;
        }
        Ok(())
    }
    fn variant(&self, [x, y, z]: Pos) -> usize {
        if self.choices.is_empty() {
            return 0;
        }
        let prefix = format!("{x},{y},{z};");
        let mut seed = crc32fast::Hasher::new();
        seed.update(prefix.as_bytes());
        let mut idx = 0;
        for c in &self.choices {
            let mut h = seed.clone();
            h.update(c.salt.as_bytes());
            let mut pick = h.finalize() % c.weights.iter().sum::<u32>();
            idx *= c.weights.len();
            for w in &c.weights {
                if pick < *w {
                    break;
                }
                pick -= *w;
                idx += 1;
            }
        }
        idx
    }
}
#[derive(Default)]
struct Stats {
    unmerged: u64,
    merged: u64,
    stored: u64,
    instances: u64,
    missing: u64,
    objects: u32,
    checked: u64,
    prototypes: HashMap<Repeat, u32>,
    dense: bool,
}
impl Stats {
    fn check(&self) -> Result<()> {
        let limit = if self.dense { 16_000_000 } else { 4_000_000 };
        for (name, value, max, can_share) in [
            ("faces stockées", self.stored, 10_000_000, true),
            ("faces avant fusion", self.unmerged, 48_000_000, false),
            ("instances", self.instances, limit, true),
            ("objets individuels", u64::from(self.objects), 8192, false),
        ] {
            if value > max {
                let hint = if can_share && !self.dense {
                    "Essaie les instances avec Partager les faces isolées ou Blender par secteurs."
                } else {
                    "Utilise Blender par secteurs."
                };
                return Err(format!("{value} {name} dépassent le plafond de {max}. {hint} Aucune simplification appliquée.").into());
            }
        }
        Ok(())
    }
}
#[derive(Default)]
struct Batch {
    mesh: Mesh,
    planes: BTreeMap<SliceKey, Vec<(i32, i32)>>,
    repeats: BTreeMap<Repeat, Vec<Pos>>,
    pending: usize,
    expanded: bool,
    no_instances: bool,
}
fn visible(f: &Face, mask: u8) -> bool {
    f.cull == 6 || mask & (1 << f.cull) == 0
}
fn shift(p: Pos, o: Pos) -> Pos {
    [p[0] - o[0], p[1] - o[1], p[2] - o[2]]
}
impl Batch {
    fn add(
        &mut self,
        m: &Model,
        key: Key,
        world: Pos,
        origin: Pos,
        stats: &mut Stats,
        out: &mut impl Write,
    ) -> Result<()> {
        let (id, variant, mask) = key;
        let faces = &m.variants[variant];
        let p = shift(world, origin);
        let mut count = 0;
        let mut tileable = false;
        for f in faces.iter().filter(|f| visible(f, mask)) {
            count += 1;
            tileable |= f.axis.is_some();
            stats.missing += u64::from(f.missing);
        }
        if count == 0 {
            return Ok(());
        }
        stats.unmerged += count;
        if m.split {
            stats.objects += 1;
            stats.stored += count;
            stats.check()?;
            let mut mesh = Mesh::default();
            for f in faces {
                mesh.add(f, [0; 3], [1; 3]);
            }
            mesh.send(out, "B", world, u32::from(id))?;
        } else if self.expanded {
            for f in faces.iter().filter(|f| visible(f, mask)) {
                self.mesh.add(f, p, [1; 3]);
            }
        } else if !self.no_instances && count >= 2 && !tileable {
            self.repeats.entry(Repeat::Model(key)).or_default().push(p);
            self.pending += 1;
        } else {
            for (i, f) in faces.iter().enumerate().filter(|(_, f)| visible(f, mask)) {
                if let Some(axis) = f.axis {
                    self.planes
                        .entry((id, variant, i, p[axis]))
                        .or_default()
                        .push((p[(axis + 2) % 3], p[(axis + 1) % 3]));
                    self.pending += 1;
                } else if stats.dense {
                    self.repeats
                        .entry(Repeat::Face(id, variant, i))
                        .or_default()
                        .push(p);
                    self.pending += 1;
                } else {
                    self.mesh.add(f, p, [1; 3]);
                }
            }
        }
        Ok(())
    }
    fn flush(
        &mut self,
        models: &[Model],
        origin: Pos,
        stats: &mut Stats,
        out: &mut impl Write,
    ) -> Result<()> {
        self.pending = 0;
        for ((id, v, i, plane), mut cells) in std::mem::take(&mut self.planes) {
            let face = &models[id as usize].variants[v][i];
            let axis = face.axis.unwrap();
            rectangles(&mut cells, |x, y, w, h| {
                let mut p = [plane, x, y];
                let mut scale = [1, w, h];
                p.rotate_right(axis);
                scale.rotate_right(axis);
                if stats.dense && w == 1 && h == 1 {
                    self.repeats
                        .entry(Repeat::Face(id, v, i))
                        .or_default()
                        .push(p);
                } else {
                    self.mesh.add(face, p, scale);
                }
                stats.merged += (w * h - 1) as u64;
            });
            if self.mesh.count() > 131072 {
                self.publish(origin, stats, out)?;
            }
        }
        let mut points = Vec::new();
        for (key, positions) in std::mem::take(&mut self.repeats) {
            let (faces, mask) = key.source(models);
            let threshold = if matches!(key, Repeat::Face(..)) {
                16
            } else {
                8
            };
            if positions.len() >= threshold
                && stats.prototypes.len() < 2048
                && !stats.prototypes.contains_key(&key)
            {
                let idx = stats.prototypes.len() as u32;
                let mut mesh = Mesh::default();
                for f in faces.iter().filter(|f| visible(f, mask)) {
                    mesh.add(f, [0; 3], [1; 3]);
                }
                stats.stored += mesh.count() as u64;
                mesh.send(out, "T", [0; 3], idx)?;
                stats.prototypes.insert(key, idx);
            }
            if let Some(idx) = stats.prototypes.get(&key) {
                for [x, y, z] in positions {
                    points.push([x, -z, y, *idx as i32]);
                }
            } else {
                for p in positions {
                    for f in faces.iter().filter(|f| visible(f, mask)) {
                        self.mesh.add(f, p, [1; 3]);
                    }
                    if self.mesh.count() > 131072 {
                        self.publish(origin, stats, out)?;
                    }
                }
            }
        }
        for points in points.chunks(400_000) {
            stats.instances += points.len() as u64;
            stats.check()?;
            writeln!(
                out,
                "P {} {} {} {}",
                origin[0],
                origin[1],
                origin[2],
                points.len()
            )?;
            for p in points {
                for x in p {
                    out.write_all(&x.to_le_bytes())?;
                }
            }
        }
        self.publish(origin, stats, out)
    }
    fn publish(&mut self, origin: Pos, stats: &mut Stats, out: &mut impl Write) -> Result<()> {
        stats.stored += self.mesh.count() as u64;
        stats.check()?;
        self.mesh.send(out, "M", origin, 0)
    }
}
fn palette(
    g: &Grid,
    b: &Selection,
    out: &mut impl Write,
    mut input: impl BufRead,
) -> Result<Vec<Model>> {
    writeln!(out, "GX1 {}", g.states.len())?;
    for s in &g.states {
        record(out, s, 0, 0, 0, 63, b.rules.separates(&s.id))?;
    }
    out.flush()?;
    let mut list = vec![Model::default()];
    let mut total = 0;
    for s in &g.states {
        let mut raw = Vec::new();
        input
            .by_ref()
            .take(8 * 1024 * 1024)
            .read_until(b'\n', &mut raw)?;
        total += raw.len();
        if raw.last() != Some(&b'\n') || total > 96 * 1024 * 1024 {
            return Err("Palette interrompue ou trop volumineuse".into());
        }
        let mut m: Model = serde_json::from_slice(&raw)?;
        m.prepare(b.rules.separates(&s.id))?;
        list.push(m);
    }
    Ok(list)
}
enum Mode {
    Dense,
    Compact,
    Merged,
    Expanded,
}
fn produce(
    g: &Grid,
    b: &Selection,
    side: i32,
    models: &[Model],
    mode: Mode,
    out: &mut impl Write,
) -> Result<()> {
    let mut solid = vec![false; 32768];
    for (i, m) in models.iter().enumerate() {
        solid[i] = m.solid && !b.rules.keep_faces;
    }
    solid[SEALED as usize] = true;
    // The existing fluid resolver emits unit volumes. A shared wall inside the
    // same fluid is not a surface. Never hide a transition or an individual block.
    let mut fluid = vec![0u8; 32768];
    if !b.rules.keep_faces {
        for (i, s) in g.states.iter().enumerate() {
            if !models[i + 1].split {
                fluid[i + 1] = match s.id.as_str() {
                    "minecraft:water" | "minecraft:bubble_column" => 1,
                    "minecraft:lava" => 2,
                    _ => 0,
                };
            }
        }
    }
    let mut stats = Stats {
        dense: matches!(mode, Mode::Dense),
        ..Default::default()
    };
    let mut batch = Batch {
        expanded: matches!(mode, Mode::Expanded),
        no_instances: matches!(mode, Mode::Merged),
        ..Default::default()
    };
    let mut tiles = BTreeMap::<_, Vec<_>>::new();
    for (&pos, sec) in &g.data {
        tiles
            .entry(((pos[0] - b.x0) / side, (pos[2] - b.z0) / side))
            .or_default()
            .push((pos, sec));
    }
    writeln!(out, "G {} {} {}", tiles.len(), g.data.len(), g.bytes)?;
    let mut decoded = [0u16; 4096];
    for ((tx, tz), parts) in tiles {
        let origin = [(b.x0 + tx * side) * 16, 0, (b.z0 + tz * side) * 16];
        writeln!(out, "S {tx} {tz}")?;
        for (pos, packed) in parts {
            packed.unpack(&mut decoded);
            let sec = &decoded;
            let adj = g.adjacent(pos);
            for (i, &id) in sec.iter().enumerate() {
                if id == 0 || id >= SEALED {
                    continue;
                }
                let model = &models[id as usize];
                let mut mask = 0u8;
                if !model.split {
                    for (n, j) in grid::neighbours(sec, &adj, i).into_iter().enumerate() {
                        let neighbour = (j & !HIDDEN) as usize;
                        let medium = fluid[id as usize];
                        mask |= u8::from(
                            solid[neighbour] || (medium != 0 && medium == fluid[neighbour]),
                        ) << n;
                    }
                    mask &= model.mask;
                    if mask == model.mask && model.closed {
                        continue;
                    }
                }
                let k = i as i32;
                let p = [
                    pos[0] * 16 + (k & 15),
                    pos[1] * 16 + (k >> 8),
                    pos[2] * 16 + ((k >> 4) & 15),
                ];
                stats.checked += 1;
                batch.add(
                    model,
                    (id, model.variant(p), mask),
                    p,
                    origin,
                    &mut stats,
                    out,
                )?;
                if batch.pending >= 400_000 || batch.mesh.count() > 131072 {
                    batch.flush(models, origin, &mut stats, out)?;
                }
                if stats.checked.is_multiple_of(16384) {
                    stats.check()?;
                }
            }
        }
        batch.flush(models, origin, &mut stats, out)?;
    }
    if stats.unmerged == 0 {
        return Err("Aucune face visible après application des filtres.".into());
    }
    writeln!(
        out,
        "E {} {} {} {} {} {} {}",
        stats.unmerged,
        stats.merged,
        stats.stored,
        stats.instances,
        stats.prototypes.len(),
        stats.missing,
        stats.objects
    )?;
    out.flush()?;
    Ok(())
}
pub fn run(args: &[OsString]) -> Result<()> {
    let side: i32 = args
        .get(6)
        .and_then(|s| s.to_str())
        .and_then(|s| s.parse().ok())
        .filter(|v| (1..=8).contains(v))
        .ok_or("Taille de secteur invalide")?;
    let mut params = args.to_vec();
    params.remove(6);
    let mode = match params.last().and_then(|s| s.to_str()) {
        Some("--dense") => Mode::Dense,
        Some("--expanded") => Mode::Expanded,
        Some("--no-instances") => Mode::Merged,
        _ => Mode::Compact,
    };
    if !matches!(mode, Mode::Compact) {
        params.pop();
    }
    let b = Selection::parse(&params)?;
    let grid = Grid::load(Path::new(&args[1]), &b, side)?;
    let mut out = BufWriter::with_capacity(256 * 1024, io::stdout().lock());
    let models = palette(&grid, &b, &mut out, BufReader::new(io::stdin().lock()))?;
    produce(&grid, &b, side, &models, mode, &mut out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dense_budget_only_changes_the_point_limit() {
        let mut stats = Stats {
            instances: 4_000_001,
            ..Default::default()
        };
        assert!(stats.check().unwrap_err().to_string().contains("Partager"));
        stats.dense = true;
        stats.instances = 16_000_000;
        assert!(stats.check().is_ok());
        stats.instances += 1;
        assert!(stats.check().is_err());
        stats.instances = 0;
        stats.stored = 10_000_001;
        assert!(stats.check().is_err());
    }

    #[test]
    fn weighted_multipart_uses_world_coordinates() {
        // Python zlib CRC32 modulo 7 gives 5 then 3.
        let model = Model {
            choices: ["north", "south"]
                .map(|s| Choice {
                    salt: s.into(),
                    weights: vec![2, 3, 2],
                })
                .into(),
            ..Default::default()
        };
        assert_eq!(model.variant([-13, -64, 21]), 7);
    }

    #[test]
    fn neighbours_across_negative_section_boundaries() {
        let p = [-1, -1, -1];
        let mut g = Grid::default();
        for (i, offset) in [15, 4080, 3840, 255, 240, 3855].into_iter().enumerate() {
            let mut other = Box::new([0; 4096]);
            other[offset] = i as u16 + 1;
            let mut pos = p;
            pos[i / 2] += if i % 2 == 0 { -1 } else { 1 };
            g.data.insert(pos, section::Section::Wide(other));
        }
        let adj = g.adjacent(p);
        let a = [0; 4096];
        assert_eq!(grid::neighbours(&a, &adj, 0), [1, 0, 3, 0, 5, 0]);
        assert_eq!(grid::neighbours(&a, &adj, 4095), [0, 2, 0, 4, 0, 6]);
        assert_eq!(grid::neighbours(&a, &adj, 513 + 16), [0; 6]);
    }
}
