//! Binary scene stream. Exchange the palette once with Blender's Java model resolver.
//! No intermediate sector files. Coordinates stay in integer world space until batching.
mod bundles;
mod checkpoint;
mod climate;
mod geometry;
mod grid;
mod liquid;
mod rays;
mod reader;
mod replay;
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
pub const MAX_CHUNKS: u64 = 6144;
type Pos = [i32; 3];
type Key = (u16, usize, u8);
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, Deserialize)]
enum Repeat {
    Model(Key),
    Face(u16, usize, usize, Pos),
}
impl Repeat {
    fn source(self, models: &[Model]) -> (&[Face], u8) {
        match self {
            Self::Model((id, v, mask)) => (&models[id as usize].variants[v], mask),
            Self::Face(id, v, i, _) => {
                (std::slice::from_ref(&models[id as usize].variants[v][i]), 0)
            }
        }
    }
}

type SliceKey = (u16, usize, usize, i32);

// States like leaf distance and persistence can share a plane only after
// resolving variants. Keep ordered corners, winding, tint/material and UV.
fn index_planes(models: &mut [Model]) {
    let mut ids = HashMap::new();
    for (id, model) in models.iter_mut().enumerate() {
        for (v, faces) in model.variants.iter_mut().enumerate() {
            for (i, face) in faces.iter_mut().enumerate() {
                if !face.missing {
                    let key = (
                        face.mat,
                        face.axis,
                        face.v.map(|p| p.map(f32::to_bits)),
                        face.uv.map(|p| p.map(f32::to_bits)),
                    );
                    face.source = *ids.entry(key).or_insert((id as u16, v as u16, i as u16));
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct Choice {
    salt: String,
    weights: Vec<u32>,
}
#[derive(Default, Deserialize)]
struct Model {
    #[serde(skip)]
    tinted: bool,
    #[serde(skip)]
    scatter: [bool; 2],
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
            if faces.len() > 32768 {
                return Err("Trop de faces dans une variante".into());
            }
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
    bundles: HashMap<Vec<bundles::Plane>, u32>,
    dense: bool,
}
impl Stats {
    fn model_count(&self) -> usize {
        self.prototypes.len() + self.bundles.len()
    }
    fn check(&self) -> Result<()> {
        let limit = if self.dense { 24_000_000 } else { 4_000_000 };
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
    bundles: bundles::Bundles,
    broad: bool,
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
                    let (state, choice, face) = f.source;
                    self.planes
                        .entry((state, choice as usize, face as usize, p[axis]))
                        .or_default()
                        .push((p[(axis + 2) % 3], p[(axis + 1) % 3]));
                    self.pending += 1;
                } else if self.broad && !f.missing {
                    // Culling has already been resolved. Non-tiled parts of a
                    // mixed block can share a point with its remaining planes.
                    self.bundles.cells.push((p, (f.source, [1; 3])));
                    self.pending += 1;
                } else if stats.dense {
                    self.repeats
                        .entry(Repeat::Face(id, variant, i, [1; 3]))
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
            rectangles(&mut cells, face.repeat_axes(axis), |x, y, w, h| {
                let mut p = [plane, x, y];
                let mut scale = [1, w, h];
                p.rotate_right(axis);
                scale.rotate_right(axis);
                if stats.dense && self.broad && w * h <= 4 {
                    self.bundles
                        .cells
                        .push((p, (face.source, scale.map(|s| s as u8))));
                } else if stats.dense && w * h <= 4 {
                    self.repeats
                        .entry(Repeat::Face(id, v, i, scale))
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
        let mut points = self.bundles.emit(models, stats, &mut self.repeats, out)?;
        for (key, positions) in std::mem::take(&mut self.repeats) {
            let (faces, mask) = key.source(models);
            // Only promote common short rectangles. A scaled prototype
            // owns its tiled UVs, so Blender never stretches a unit face.
            let (span, threshold) = match key {
                Repeat::Model(_) => ([1; 3], 8),
                Repeat::Face(_, _, _, s) => (s, if s == [1; 3] { 16 } else { 32 }),
            };
            // Weight the threshold by work per occurrence. A full
            // model amortizes a point sooner than a lone textured quad.
            let minimum = if self.broad {
                match key {
                    Repeat::Model(_) => (96 / faces.len().max(1)).clamp(12, 36),
                    Repeat::Face(_, _, _, [1, 1, 1]) => 40,
                    Repeat::Face(..) => 96,
                }
            } else {
                threshold
            };
            if positions.len() >= minimum
                && stats.model_count() < 2048
                && !stats.prototypes.contains_key(&key)
            {
                let idx = stats.model_count() as u32;
                let mut mesh = Mesh::default();
                for f in faces.iter().filter(|f| visible(f, mask)) {
                    mesh.add(f, [0; 3], span);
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
                        self.mesh.add(f, p, span);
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
) -> Result<(Vec<Model>, u64, climate::Table)> {
    use std::hash::{Hash, Hasher};
    let mut stamp = std::collections::hash_map::DefaultHasher::new();
    let a = &g.appearance;
    let advanced = a.biomes || a.fluids || !a.offset_xz.is_empty() || !a.offset_y.is_empty();
    writeln!(
        out,
        "{} {}",
        if advanced {
            "GX2"
        } else if g.appearance != Default::default() {
            "GX3"
        } else {
            "GX1"
        },
        g.states.len()
    )?;
    if g.appearance != Default::default() {
        writeln!(out, "{}", serde_json::to_string(&g.appearance)?)?;
    }
    if advanced {
        writeln!(out, "{}", serde_json::to_string(&g.climate.names)?)?;
    }
    for s in &g.states {
        record(out, s, 0, 0, 0, 63, b.rules.separates(&s.id))?;
    }
    out.flush()?;
    let mut list = vec![Model::default()];
    let mut total = 0;
    let offsets = |list: &str| {
        if list.is_empty() {
            Ok(Default::default())
        } else {
            crate::rules::ids(list)
        }
    };
    let xz = offsets(&a.offset_xz)?;
    let y = offsets(&a.offset_y)?;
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
        raw.hash(&mut stamp);
        let mut m: Model = serde_json::from_slice(&raw)?;
        m.prepare(b.rules.separates(&s.id))?;
        // Never displace opaque terrain or liquid surfaces.
        if !m.solid && !m.closed {
            m.scatter = [xz.contains(&s.id), y.contains(&s.id)];
        }
        list.push(m);
    }
    let table = if advanced {
        let mut raw = Vec::new();
        input.take(1024 * 1024).read_until(b'\n', &mut raw)?;
        if raw.last() != Some(&b'\n') {
            return Err("Teintes absentes".into());
        }
        raw.hash(&mut stamp);
        let mut t: climate::Table = serde_json::from_slice(&raw)?;
        t.validate(g)?;
        for model in &mut list {
            model.tinted = model.variants.iter().flatten().any(|f| t.kind(f) != 0);
        }
        t
    } else {
        Default::default()
    };
    index_planes(&mut list);
    Ok((list, stamp.finish(), table))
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
    (models, table): (&[Model], &climate::Table),
    (mode, partition): (Mode, bool),
    mut journal: Option<checkpoint::Journal>,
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
    let water = liquid::Water::new(g, &solid);
    let mut stats = Stats {
        dense: matches!(mode, Mode::Dense),
        ..Default::default()
    };
    let mut batch = Batch {
        broad: side == 8 && stats.dense,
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
    for ((tx, tz), mut parts) in tiles {
        let origin = [(b.x0 + tx * side) * 16, 0, (b.z0 + tz * side) * 16];
        writeln!(out, "S {tx} {tz}")?;
        if let Some(cache) = journal.as_mut() {
            if replay::restore(cache, tx, tz, &mut stats, out)? {
                continue;
            }
        }
        let mut cuts = std::collections::BTreeSet::new();
        if partition {
            rays::split(&mut parts, 0, &mut cuts);
        }
        let mut capture = replay::Capture::new(out, journal.as_ref(), tx, tz)?;
        let out = &mut capture;
        let mut detail = climate::Detail::default();
        let mut individual = climate::Detail::default();
        let mut submit = |batch: &mut Batch,
                          stats: &mut Stats,
                          pos: Pos,
                          i: usize,
                          id: u16,
                          mask: u8,
                          out: &mut _|
         -> Result<()> {
            let model = &models[id as usize];
            if mask & !model.mask != 0 || (model.split && mask != 0) {
                return Err("Masque de reprise invalide".into());
            }
            let k = i as i32;
            let p = [
                pos[0] * 16 + (k & 15),
                pos[1] * 16 + (k >> 8),
                pos[2] * 16 + ((k >> 4) & 15),
            ];
            stats.checked += 1;
            let liquid = water.state(id);
            let variant = model.variant(p);
            if liquid.present() || model.tinted || model.scatter != [false; 2] {
                let (mesh, o, code) = if model.split {
                    (&mut individual, p, Some(id))
                } else {
                    (&mut detail, origin, None)
                };
                if !liquid.present() || liquid.overlay {
                    for f in model.variants[variant].iter().filter(|f| visible(f, mask)) {
                        stats.missing += u64::from(f.missing);
                        if model.scatter == [false; 2] || liquid.present() {
                            mesh.add(g, table, p, o, f);
                        } else {
                            let mut shifted = f.clone();
                            let delta = climate::plant_offset(p, model.scatter);
                            for v in &mut shifted.v {
                                for i in 0..3 {
                                    v[i] += delta[i];
                                }
                            }
                            mesh.add(g, table, p, o, &shifted);
                        }
                    }
                }
                if liquid.present() {
                    water.faces(p, liquid, table, |f| {
                        stats.missing += u64::from(f.missing);
                        if model.scatter == [false; 2] || liquid.present() {
                            mesh.add(g, table, p, o, f);
                        } else {
                            let mut shifted = f.clone();
                            let delta = climate::plant_offset(p, model.scatter);
                            for v in &mut shifted.v {
                                for i in 0..3 {
                                    v[i] += delta[i];
                                }
                            }
                            mesh.add(g, table, p, o, &shifted);
                        }
                    });
                }
                mesh.flush(o, code, stats, out, model.split)?;
            } else {
                batch.add(model, (id, variant, mask), p, origin, stats, out)?;
            }
            if batch.pending >= 400_000 || batch.mesh.count() > 131072 {
                batch.flush(models, origin, stats, out)?;
            }
            if stats.checked.is_multiple_of(16384) {
                stats.check()?;
            }

            Ok(())
        };
        for (pos, packed) in parts {
            if cuts.contains(&pos) {
                batch.flush(models, origin, &mut stats, out)?;
            }
            // In a section made exclusively of closed opaque blocks, only
            // the shell can contribute. Inspect all six boundary planes.
            let shell = packed.all(|id| {
                id > 0 && id < SEALED && solid[id as usize] && models[id as usize].closed
            });
            packed.unpack(&mut decoded);
            let sec = &decoded;
            let adj = g.adjacent(pos);
            for (i, &id) in sec.iter().enumerate() {
                if shell
                    && !water.state(id).present()
                    && i & 15 != 0
                    && i & 15 != 15
                    && i & 240 != 0
                    && i & 240 != 240
                    && (256..3840).contains(&i)
                {
                    continue;
                }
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
                    if mask == model.mask && model.closed && !water.state(id).overlay {
                        continue;
                    }
                }
                submit(&mut batch, &mut stats, pos, i, id, mask, out)?;
            }
        }
        batch.flush(models, origin, &mut stats, out)?;
        detail.flush(origin, None, &mut stats, out, true)?;
        capture.finish(&stats)?;
    }
    if let Some(cache) = journal {
        cache.report();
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
        stats.model_count(),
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
    let partition = params.last().is_some_and(|p| p == "--ray-partition");
    if partition {
        params.pop();
    }
    let work = if params.len() >= 9 && params[params.len() - 3] == "--work" {
        let context = params.pop().unwrap();
        let path = params.pop().unwrap();
        params.pop();
        Some((path, context))
    } else {
        None
    };
    let a: crate::appearance::Appearance =
        if params.len() >= 8 && params[params.len() - 2] == "--appearance" {
            let json = params.pop().unwrap();
            params.pop();
            let raw = json
                .to_str()
                .filter(|v| v.len() <= 4096)
                .ok_or("Réglages illisibles")?;
            serde_json::from_str(raw)?
        } else {
            Default::default()
        };
    a.validate()?;
    let b = Selection::parse(&params)?;
    let start = std::time::Instant::now();
    let grid = Grid::load(Path::new(&args[1]), &b, side, a)?;
    let read = start.elapsed();
    let mut out = BufWriter::with_capacity(256 * 1024, io::stdout().lock());
    let (models, stamp, table) = palette(&grid, &b, &mut out, BufReader::new(io::stdin().lock()))?;
    let mesh = std::time::Instant::now();
    let journal = work
        .map(|(root, key)| {
            checkpoint::Journal::open(
                Path::new(&root),
                args,
                &grid,
                stamp,
                key.to_str().unwrap_or_default(),
            )
        })
        .transpose()?;
    produce(
        &grid,
        &b,
        side,
        (&models, &table),
        (mode, partition),
        journal,
        &mut out,
    )?;
    eprintln!(
        "GX_TIMES {} {}",
        read.as_millis(),
        mesh.elapsed().as_millis()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_bounds_are_inclusive_and_bounded() {
        let mut args = ["compact", "world", "128", "-64", "223", "-1"].map(OsString::from);
        assert!(Selection::parse(&args).is_ok());
        args[4] = "224".into();
        assert!(Selection::parse(&args).is_err());
    }

    #[test]
    fn plane_sharing_requires_ordered_uv_and_material() {
        let f = Face {
            v: [[0., 0., 1.], [1., 0., 1.], [1., 1., 1.], [0., 1., 1.]],
            uv: [[0., 0.], [1., 0.], [1., 1.], [0., 1.]],
            cull: 5,
            mat: 1,
            opaque: false,
            repeat: true,
            missing: false,
            axis: None,
            source: (0, 0, 0),
        };
        let mut states = vec![Model::default()];
        for i in 0..4 {
            let mut face = f.clone();
            if i == 2 {
                face.uv.rotate_right(1);
            }
            if i == 3 {
                face.mat = 2;
            }
            let mut model = Model {
                variants: vec![vec![face]],
                ..Default::default()
            };
            model.prepare(false).unwrap();
            assert!(!model.solid);
            states.push(model);
        }
        index_planes(&mut states);
        let source = |i: usize| states[i].variants[0][0].source;
        assert_eq!(source(1), source(2));
        assert_ne!(source(1), source(3));
        assert_ne!(source(1), source(4));
    }

    #[test]
    fn dense_budget_only_changes_the_point_limit() {
        let mut stats = Stats {
            instances: 4_000_001,
            ..Default::default()
        };
        assert!(stats.check().unwrap_err().to_string().contains("Partager"));
        stats.dense = true;
        stats.instances = 24_000_000;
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
