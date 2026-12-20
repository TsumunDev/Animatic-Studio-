//! Per-dimension surface cache for the interactive viewer. No persistent file handles.
use super::*;
use std::{
    borrow::Cow,
    collections::{HashMap, VecDeque},
    fs::File,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};

const MAX_BYTES: usize = 48 * 1024 * 1024;
const MAX_CHUNKS: usize = 8192;

#[derive(Default)]
pub struct Names {
    pub palette: Vec<String>,
    pub cells: Vec<Vec<Option<u16>>>,
}
impl Names {
    fn from_layer(layer: Option<NamedLayer>, width: usize) -> Self {
        let Some(layer) = layer else {
            return Self::default();
        };
        let mut palette = vec![String::new(); layer.ids.len()];
        for (name, id) in layer.ids {
            palette[usize::from(id)] = name;
        }
        Self {
            palette,
            cells: layer.cells.chunks(width).map(<[_]>::to_vec).collect(),
        }
    }
}
pub type Cell = Option<(i32, Cow<'static, str>)>;
pub struct Grid {
    pub water: Vec<u8>,
    pub cells: Vec<Vec<Cell>>,
    pub blocks: Names,
    pub biomes: Names,
    pub unreadable: u32,
    pub invalid: u32,
    pub limited: u32,
}
impl Grid {
    fn finish(r: Raster, d: Diagnostics) -> Self {
        Self {
            water: r.water,
            cells: r
                .cells
                .chunks(r.width)
                .map(|row| {
                    row.iter()
                        .map(|s| s.map(|v| (v.y, Cow::Borrowed(v.kind))))
                        .collect()
                })
                .collect(),
            blocks: Names::from_layer(r.blocks, r.width),
            biomes: Names::from_layer(r.biomes, r.width),
            unreadable: d.unreadable_chunks as u32,
            invalid: d.invalid_regions as u32,
            limited: d.sampling_limited_cells as u32,
        }
    }
}

// One compact top column per block, shared by every sampling stride.
#[derive(Clone, Copy)]
struct Column {
    y: i32,
    block: u16,
    biome: u16,
}
struct Surface {
    columns: [Column; 256],
    depth: [u8; 256],
    names: Vec<String>,
    bytes: usize,
}
const NONE: u16 = u16::MAX;
impl Surface {
    fn build(chunk: &Chunk) -> Self {
        let mut index = HashMap::<String, u16>::new();

        let mut intern = |name: &str| {
            if let Some(id) = index.get(name) {
                return *id;
            }
            let id = index.len() as u16;
            index.insert(name.to_owned(), id);
            id
        };
        let mut columns = [Column {
            y: 0,
            block: NONE,
            biome: NONE,
        }; 256];
        let mut depth = [0; 256];
        for (i, column) in chunk
            .surface_columns(crate::preview::surface_kind)
            .into_iter()
            .enumerate()
        {
            let Some((y, kind)) = column else { continue };
            let (x, z) = ((i % 16) as u8, (i / 16) as u8);
            if kind == "water" {
                depth[i] = 1;
                // The colour ramp saturates at 16 water blocks. Never scan an unbounded column.
                while depth[i] < 16
                    && crate::preview::surface_kind(chunk.block_name(x, y - i32::from(depth[i]), z))
                        == Some("water")
                {
                    depth[i] += 1;
                }
            }
            columns[i] = Column {
                y,
                block: intern(chunk.block_name(x, y, z)),
                biome: chunk.biome_at(x, y, z).map_or(NONE, &mut intern),
            };
        }
        let mut names = vec![String::new(); index.len()];
        for (name, id) in index {
            names[usize::from(id)] = name;
        }
        let bytes = std::mem::size_of::<Self>()
            + names.capacity() * std::mem::size_of::<String>()
            + names.iter().map(String::capacity).sum::<usize>();
        Self {
            columns,
            depth,
            names,
            bytes,
        }
    }
    fn sample(&self, i: usize) -> Option<Sample> {
        let c = self.columns[i];
        let kind = crate::preview::surface_kind(self.names.get(usize::from(c.block))?)?;
        Some(Sample { y: c.y, kind })
    }
    fn draw(&self, r: &mut Raster, dx: usize, dz: usize) -> bool {
        let stride = r.detail.map_or(1, |s| 16 / usize::from(s));
        let step = 16 / stride;
        let mut occupied = false;
        for z in 0..stride {
            for x in 0..stride {
                let i = if r.detail.is_some() {
                    (z * step + step / 2) * 16 + x * step + step / 2
                } else {
                    let Some((_, [sx, sz])) =
                        representative(|x, z| self.sample(usize::from(z) * 16 + usize::from(x)))
                    else {
                        return false;
                    };
                    usize::from(sz) * 16 + usize::from(sx)
                };
                let Some(s) = self.sample(i) else { continue };
                let j = (dz * stride + z) * r.width + dx * stride + x;
                r.cells[j] = Some(s);
                if self.depth[i] > 0 {
                    if r.water.is_empty() {
                        r.water.resize(r.cells.len(), 0);
                    }
                    r.water[j] = self.depth[i];
                }
                let col = self.columns[i];
                if let Some(layer) = &mut r.blocks {
                    layer.set(j, Some(&self.names[usize::from(col.block)]));
                }
                if let Some(layer) = &mut r.biomes {
                    layer.set(
                        j,
                        self.names.get(usize::from(col.biome)).map(String::as_str),
                    );
                }
                occupied = true;
            }
        }
        occupied
    }
}
type Coord = (i32, i32);
#[derive(Default)]
struct Cache {
    items: HashMap<Coord, Arc<Surface>>,
    order: VecDeque<Coord>,
    bytes: usize,
    hits: u64,
    misses: u64,
}
impl Cache {
    fn add(&mut self, key: Coord, s: Arc<Surface>) {
        if self.items.contains_key(&key) || s.bytes > MAX_BYTES {
            return;
        }
        while self.bytes + s.bytes > MAX_BYTES || self.items.len() >= MAX_CHUNKS {
            let Some(k) = self.order.pop_front() else {
                break;
            };
            if let Some(old) = self.items.remove(&k) {
                self.bytes -= old.bytes;
            }
        }
        self.bytes += s.bytes;
        self.items.insert(key, s);
        self.order.push_back(key);
    }
}
pub struct Atlas {
    region: PathBuf,
    cache: Arc<Mutex<Cache>>,
    cancelled: AtomicBool,
}
impl Atlas {
    pub fn new(region: PathBuf) -> Self {
        Self {
            region,
            cache: Arc::default(),
            cancelled: AtomicBool::new(false),
        }
    }
    /// An independent read sharing only completed surfaces with the dimension.
    pub fn request(&self) -> Arc<Self> {
        Arc::new(Self {
            region: self.region.clone(),
            cache: self.cache.clone(),
            cancelled: AtomicBool::new(false),
        })
    }
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
    pub fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }
    fn check(&self) -> Result<()> {
        if self.cancelled() {
            Err(io::Error::from(io::ErrorKind::Interrupted).into())
        } else {
            Ok(())
        }
    }
    pub fn stats(&self) -> (u64, u64, usize) {
        let cache = self.cache.lock().unwrap();
        (cache.hits, cache.misses, cache.bytes)
    }
    pub fn tile(&self, (tx, tz, level, step): (i32, i32, u8, u8)) -> Result<Grid> {
        if !matches!((level, step), (0, 1 | 2 | 4) | (_, 16)) {
            return Err("invalid terrain resolution".into());
        }
        let tile = Tile::new(tx, tz, u32::from(level))?;
        let mut job = Job::new(self);
        let (r, d) = render_with(
            tile,
            &self.region,
            (step != 16).then_some(step),
            true,
            true,
            &|| self.check(),
            |r, i, x, z| {
                // Sparse overviews use five probes, never build unused full columns.
                if level > 0 {
                    return Ok(job.read(x, z)?.map(|c| r.set_chunk(i, &c)));
                }
                Ok(job.surface(x, z)?.map(|s| s.draw(r, i % 16, i / 16)))
            },
        )?;
        self.check()?;
        Ok(Grid::finish(r, d))
    }
    pub fn preview(&self, [x, z, ex, ez]: [i32; 4], step: u32) -> Result<Grid> {
        if !matches!(step, 1 | 2 | 4)
            || x > ex
            || z > ez
            || x < -1875000
            || z < -1875000
            || ex >= 1875000
            || ez >= 1875000
            || ex - x >= 20
            || ez - z >= 20
        {
            return Err("invalid map bounds".into());
        }
        let width = (ex - x + 1) as usize * 16 / step as usize;
        let count = width * (ez - z + 1) as usize * 16 / step as usize;
        if count > 102400 {
            return Err("preview exceeds 102400 samples".into());
        }
        let mut r = Raster {
            water: Vec::new(),
            width,
            cells: vec![None; count],
            blocks: Some(NamedLayer::new(count)),
            biomes: Some(NamedLayer::new(count)),
            detail: Some(step as u8),
        };
        let mut job = Job::new(self);
        for cz in z..=ez {
            for cx in x..=ex {
                self.check()?;
                if let Some(s) = job.surface(cx, cz)? {
                    s.draw(&mut r, (cx - x) as usize, (cz - z) as usize);
                }
            }
        }
        self.check()?;
        Ok(Grid::finish(r, Diagnostics::default()))
    }
}

struct Job<'a> {
    atlas: &'a Atlas,
    file: Option<(Coord, File)>,
}
impl<'a> Job<'a> {
    fn new(atlas: &'a Atlas) -> Self {
        Self { atlas, file: None }
    }
    fn read(&mut self, x: i32, z: i32) -> Result<Option<Chunk>> {
        let key = (x.div_euclid(32), z.div_euclid(32));
        if self.file.as_ref().map(|(k, _)| *k) != Some(key) {
            let path = self.atlas.region.join(format!("r.{}.{}.mca", key.0, key.1));
            self.file = match File::open(path) {
                Ok(f) => Some((key, f)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
                Err(e) => return Err(e.into()),
            };
        }
        world::read_slot(
            &mut self.file.as_mut().unwrap().1,
            &self.atlas.region,
            x,
            z,
            true,
        )
        .map_err(|e| format!("Chunk ({x},{z}) : {e}").into())
    }
    fn surface(&mut self, x: i32, z: i32) -> Result<Option<Arc<Surface>>> {
        {
            let mut cache = self.atlas.cache.lock().unwrap();
            if let Some(s) = cache.items.get(&(x, z)).cloned() {
                cache.hits += 1;
                return Ok(Some(s));
            }
            cache.misses += 1;
        }
        let Some(chunk) = self.read(x, z)? else {
            return Ok(None);
        };
        let surface = Arc::new(Surface::build(&chunk));
        self.atlas
            .cache
            .lock()
            .unwrap()
            .add((x, z), surface.clone());
        Ok(Some(surface))
    }
}
