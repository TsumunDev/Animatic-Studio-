//! Read-only Java Anvil block data. Only the requested chunk is read; the NBT visitor
//! skips unrelated tags without building a general-purpose NBT tree. Classic root
//! "Level" chunks predate our supported schema and are rejected explicitly.
pub mod entities;
mod landmarks;
pub use landmarks::{probe_level_map, LevelMap, MapPoint};
mod pots;
use flate2::read::{GzDecoder, ZlibDecoder};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

type R<T> = io::Result<T>;
type PublicResult<T> = Result<T, Box<dyn Error>>;
const AIR: &str = "minecraft:air";
const SECTOR: u64 = 4096;
const MAX_COMPRESSED: u64 = 8 * 1024 * 1024;
const MAX_INFLATED: u64 = 16 * 1024 * 1024;
fn bad(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}
fn input_error(path: &Path, msg: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        format!("{}: {msg}", path.display()),
    )
}

/// A palette entry. Properties omitted by the save are not filled from a
/// hardcoded registry: the caller may resolve block defaults from its assets.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BlockState {
    pub id: String,
    pub properties: Vec<(String, String)>,
}
impl BlockState {
    fn retained_bytes(&self) -> usize {
        self.properties.iter().fold(
            self.id.capacity().saturating_add(
                self.properties
                    .capacity()
                    .saturating_mul(std::mem::size_of::<(String, String)>()),
            ),
            |n, (key, value)| {
                n.saturating_add(key.capacity())
                    .saturating_add(value.capacity())
            },
        )
    }
}

#[derive(Debug)]
struct Section {
    palette: Vec<BlockState>,
    indices: Vec<u16>,
}
#[derive(Debug)]
struct SectionBiomes {
    palette: Vec<String>,
    // One biome sample per 4×4×4 block cube, in Y/Z/X order.
    indices: Option<[u8; 64]>,
}

#[derive(Debug)]
pub struct Chunk {
    pub data_version: Option<i32>,
    base: i32,
    sections: Vec<Option<Section>>,
    // Kept by signed section Y, independently of blocks: a section may
    // store biomes but no block_states and must remain invisible to meshers.
    biomes: Vec<(i32, SectionBiomes)>,
}
impl Chunk {
    /// Approximate retained heap and value bytes; excludes allocator metadata/decode scratch.
    pub fn retained_bytes(&self) -> usize {
        let mut used = std::mem::size_of::<Self>().saturating_add(
            self.sections
                .capacity()
                .saturating_mul(std::mem::size_of::<Option<Section>>()),
        );
        for sec in self.sections.iter().flatten() {
            used = used
                .saturating_add(
                    sec.indices
                        .capacity()
                        .saturating_mul(std::mem::size_of::<u16>()),
                )
                .saturating_add(
                    sec.palette
                        .capacity()
                        .saturating_mul(std::mem::size_of::<BlockState>()),
                );
            used = sec
                .palette
                .iter()
                .fold(used, |n, state| n.saturating_add(state.retained_bytes()));
        }
        used = used.saturating_add(
            self.biomes
                .capacity()
                .saturating_mul(std::mem::size_of::<(i32, SectionBiomes)>()),
        );
        for (_, section) in &self.biomes {
            used = used.saturating_add(
                section
                    .palette
                    .capacity()
                    .saturating_mul(std::mem::size_of::<String>()),
            );
            used = section
                .palette
                .iter()
                .fold(used, |n, name| n.saturating_add(name.capacity()));
        }
        used
    }
    /// Stored biome at a local X/Z block and absolute Y. Biomes are a
    /// 4×4×4 sampling grid; no interpolation or extrapolation across sections.
    /// Missing and semantically invalid biome data both yield None.
    pub fn biome_at(&self, x: u8, y: i32, z: u8) -> Option<&str> {
        if x >= 16 || z >= 16 {
            return None;
        }
        let section_y = y.div_euclid(16);
        let i = self
            .biomes
            .binary_search_by_key(&section_y, |(section_y, _)| *section_y)
            .ok()?;
        let section = &self.biomes[i].1;
        let x = usize::from(x / 4);
        let z = usize::from(z / 4);
        let y = y.rem_euclid(16) as usize / 4;
        let index = section
            .indices
            .as_ref()
            .map_or(0, |indices| usize::from(indices[y * 16 + z * 4 + x]));
        section.palette.get(index).map(String::as_str)
    }
    /// Signed section indices (multiply by 16 for block-space Y). Light-only sections omitted.
    pub(crate) fn section_data(&self, sy: i32) -> Option<(&[BlockState], &[u16])> {
        let section = self.sections.get((sy - self.base) as usize)?.as_ref()?;
        Some((&section.palette, &section.indices))
    }
    pub fn section_ys(&self) -> impl Iterator<Item = i32> + '_ {
        self.sections
            .iter()
            .enumerate()
            .filter(|(_, s)| s.is_some())
            .map(|(i, _)| self.base + i as i32)
    }
    /// Filling a sealed cavity may create material in a previously empty section.
    pub fn export_sections(&self, fill: bool) -> impl Iterator<Item = i32> + '_ {
        self.sections
            .iter()
            .enumerate()
            .filter(move |(_, s)| fill || s.is_some())
            .map(|(i, _)| self.base + i as i32)
    }
    /// Classify each palette once for the 256 columns, scanning layers in memory order.
    pub(crate) fn surface_columns<T: Copy>(
        &self,
        classify: impl Fn(&str) -> Option<T>,
    ) -> [Option<(i32, T)>; 256] {
        let mut out = [None; 256];
        let mut left = 256;
        for (i, section) in self.sections.iter().enumerate().rev() {
            let Some(section) = section else { continue };
            let base = (self.base + i as i32) * 16;
            let kinds: Vec<_> = section.palette.iter().map(|b| classify(&b.id)).collect();
            if section.indices.is_empty() {
                if let Some(kind) = kinds[0] {
                    for slot in &mut out {
                        slot.get_or_insert((base + 15, kind));
                    }
                    break;
                }
                continue;
            }
            for (dy, layer) in section
                .indices
                .as_chunks::<256>()
                .0
                .iter()
                .enumerate()
                .rev()
            {
                for (column, &id) in out.iter_mut().zip(layer) {
                    if column.is_none() {
                        if let Some(kind) = kinds[usize::from(id)] {
                            *column = Some((base + dy as i32, kind));
                            left -= 1;
                        }
                    }
                }
                if left == 0 {
                    return out;
                }
            }
        }
        out
    }

    /// Scan a stored column from the top, classifying a uniform section only once.
    pub(crate) fn pick_column_top<T>(
        &self,
        x: u8,
        z: u8,
        mut visible: impl FnMut(&str) -> Option<T>,
    ) -> Option<(i32, T)> {
        if x >= 16 || z >= 16 {
            return None;
        }
        let column = usize::from(z) * 16 + usize::from(x);
        for (i, section) in self.sections.iter().enumerate().rev() {
            let Some(section) = section.as_ref() else {
                continue;
            };
            let start = (self.base + i as i32) * 16;
            if section.indices.is_empty() {
                if let Some(value) = visible(&section.palette[0].id) {
                    return Some((start + 15, value));
                }
                continue;
            }
            for y in (0..16).rev() {
                let index = usize::from(section.indices[y * 256 + column]);
                if let Some(value) = visible(&section.palette[index].id) {
                    return Some((start + y as i32, value));
                }
            }
        }
        None
    }

    /// x,z are local [0,15], y is absolute block elevation. Missing sections are air.
    pub fn block_name(&self, x: u8, y: i32, z: u8) -> &str {
        self.block_state(x, y, z).map_or(AIR, |state| &state.id)
    }
    /// Returns the original palette entry, or None outside stored sections.
    pub fn block_state(&self, x: u8, y: i32, z: u8) -> Option<&BlockState> {
        if x >= 16 || z >= 16 {
            return None;
        }
        let section_index = y.div_euclid(16) - self.base;
        let section = self.sections.get(section_index as usize)?.as_ref()?;
        let i = (y.rem_euclid(16) as usize) * 256 + usize::from(z) * 16 + usize::from(x);
        let id = if section.indices.is_empty() {
            0
        } else {
            usize::from(section.indices[i])
        };
        Some(&section.palette[id])
    }
}

/// A world root, dimension root, or actual region directory. Modern world roots
/// take precedence over a stale legacy region/ left behind after an upgrade.
pub fn region_dir(input: &Path) -> PublicResult<PathBuf> {
    if !input.is_dir() {
        return Err(input_error(input, "expected a world or region directory").into());
    }
    if input.file_name().and_then(|s| s.to_str()) == Some("region") {
        return Ok(input.to_owned());
    }
    for path in [
        input.join("dimensions/minecraft/overworld/region"),
        input.join("region"),
    ] {
        if path.is_dir() {
            return Ok(path);
        }
    }
    // A standalone directory of .mca files need not literally be named "region".
    for entry in fs::read_dir(input)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("r.") && name.ends_with(".mca") && entry.file_type()?.is_file() {
            return Ok(input.to_owned());
        }
    }
    Err(input_error(input, "no Java Anvil region directory found").into())
}

/// Read only the stored Java save version from a selected world root or its
/// explicit level.dat. The label is for exact asset matching, not for upgrading
/// a world or choosing fallback assets. Absent or malformed metadata is unknown.
pub fn probe_level_version(path: &Path) -> Option<String> {
    level_version_name(&level_bytes(path)?).ok().flatten()
}

/// Recognise the editor label without treating it as a Minecraft client version.
pub fn probe_level_worldpainter(path: &Path) -> bool {
    level_bytes(path)
        .is_some_and(|bytes| level_version_label(&bytes).ok().flatten() == Some(b"WorldPainter"))
}

fn level_bytes(path: &Path) -> Option<Vec<u8>> {
    const MAX_LEVEL_GZIP: u64 = 2 * 1024 * 1024;
    const MAX_LEVEL_NBT: u64 = 8 * 1024 * 1024;
    let candidate = if path.is_dir() {
        path.join("level.dat")
    } else if path
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("level.dat"))
    {
        path.to_owned()
    } else {
        return None;
    };
    let metadata = fs::symlink_metadata(&candidate).ok()?;
    if !metadata.file_type().is_file() || metadata.len() > MAX_LEVEL_GZIP {
        return None;
    }
    let file = File::open(candidate).ok()?;
    let mut bytes = Vec::new();
    GzDecoder::new(file.take(MAX_LEVEL_GZIP + 1))
        .take(MAX_LEVEL_NBT + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_LEVEL_NBT {
        return None;
    }
    Some(bytes)
}

/// Loads the Anvil slot at chunk coordinates, not block coordinates. A genuinely
/// missing file/slot is None; malformed or unsupported data is never substituted by air.
pub fn read_chunk(world_or_region: &Path, cx: i32, cz: i32) -> PublicResult<Option<Chunk>> {
    read_chunk_impl(world_or_region, cx, cz, false)
}

/// Same non-destructive slot lookup as read_chunk, also retaining the stored
/// biome palette of each section for uses such as a labelled map overlay.
pub fn read_chunk_with_biomes(
    world_or_region: &Path,
    cx: i32,
    cz: i32,
) -> PublicResult<Option<Chunk>> {
    read_chunk_impl(world_or_region, cx, cz, true)
}

fn read_chunk_impl(
    world_or_region: &Path,
    cx: i32,
    cz: i32,
    want_biomes: bool,
) -> PublicResult<Option<Chunk>> {
    let dir = region_dir(world_or_region)?;
    let path = dir.join(format!("r.{}.{}.mca", cx.div_euclid(32), cz.div_euclid(32)));
    let mut file = match File::open(&path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    read_slot(&mut file, &dir, cx, cz, want_biomes).map_err(|e| {
        io::Error::new(
            e.kind(),
            format!("{} chunk ({cx},{cz}): {e}", path.display()),
        )
        .into()
    })
}

pub(crate) fn read_slot(
    f: &mut File,
    dir: &Path,
    cx: i32,
    cz: i32,
    want_biomes: bool,
) -> R<Option<Chunk>> {
    read_payload(f, dir, cx, cz)?
        .map(|bytes| decode(&bytes, cx, cz, want_biomes))
        .transpose()
}

fn read_payload(f: &mut File, dir: &Path, cx: i32, cz: i32) -> R<Option<Vec<u8>>> {
    let size = f.metadata()?.len();
    if size < 2 * SECTOR {
        return Err(bad("short region header"));
    }
    let slot = (cx.rem_euclid(32) + 32 * cz.rem_euclid(32)) as u64;
    f.seek(SeekFrom::Start(slot * 4))?;
    let mut loc = [0u8; 4];
    f.read_exact(&mut loc)?;
    let off = (u32::from_be_bytes(loc) >> 8) as u64;
    let count = u64::from(loc[3]);
    if off == 0 && count == 0 {
        return Ok(None);
    }
    // Closed Java saves can omit unused padding after the last payload.
    // Only the final sector can be partial. Its header and payload must fit.
    if off < 2 || count == 0 || off + count > size.div_ceil(SECTOR) || off * SECTOR + 5 > size {
        return Err(bad("invalid sector allocation"));
    }
    f.seek(SeekFrom::Start(off * SECTOR))?;
    let mut hdr = [0u8; 5];
    f.read_exact(&mut hdr)?;
    let len = u32::from_be_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]) as u64;
    if len == 0 || len + 4 > count * SECTOR || off * SECTOR + 4 + len > size {
        return Err(bad("chunk length exceeds allocated sectors"));
    }
    let external = hdr[4] & 128 != 0;
    let codec = hdr[4] & 127;
    let source: Box<dyn Read + '_> = if external {
        if len != 1 {
            return Err(bad("invalid external chunk marker"));
        }
        let ext = File::open(dir.join(format!("c.{cx}.{cz}.mcc")))?;
        if ext.metadata()?.len() > MAX_COMPRESSED {
            return Err(bad("external chunk exceeds compressed byte limit"));
        }
        Box::new(ext.take(MAX_COMPRESSED))
    } else {
        Box::new(f.take(len - 1))
    };
    let stream: Box<dyn Read + '_> = match codec {
        1 => Box::new(GzDecoder::new(source)),
        2 => Box::new(ZlibDecoder::new(source)),
        3 => source,
        _ => {
            return Err(bad(&format!(
                "unsupported region compression {codec} (supported: gzip 1, zlib 2, none 3)"
            )));
        }
    };
    let mut bytes = Vec::new();
    stream.take(MAX_INFLATED + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_INFLATED {
        return Err(bad("chunk exceeds inflated byte limit"));
    }
    Ok(Some(bytes))
}

// Names of known tags and resource locations are ASCII. Unknown strings may use
// Java modified UTF-8: skip them as raw byte slices, not as Rust UTF-8.
struct Nbt<'a> {
    rest: &'a [u8],
    budget: usize,
}
impl<'a> Nbt<'a> {
    fn take(&mut self, n: usize) -> R<&'a [u8]> {
        if n > self.rest.len() {
            return Err(bad("truncated NBT"));
        }
        let (a, b) = self.rest.split_at(n);
        self.rest = b;
        Ok(a)
    }
    fn u8(&mut self) -> R<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> R<u16> {
        Ok(u16::from_be_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn i32(&mut self) -> R<i32> {
        Ok(i32::from_be_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn length(&mut self) -> R<usize> {
        usize::try_from(self.i32()?).map_err(|_| bad("negative NBT length"))
    }
    fn string(&mut self) -> R<&'a [u8]> {
        let n = self.u16()?;
        self.take(usize::from(n))
    }
    fn charge(&mut self, n: usize) -> R<()> {
        self.budget = self
            .budget
            .checked_sub(n)
            .ok_or_else(|| bad("NBT container item limit exceeded"))?;
        Ok(())
    }
    fn next_field(&mut self) -> R<Option<(u8, &'a [u8])>> {
        let t = self.u8()?;
        if t == 0 {
            return Ok(None);
        }
        self.charge(1)?;
        Ok(Some((t, self.string()?)))
    }
    fn list(&mut self) -> R<(u8, usize)> {
        let t = self.u8()?;
        let n = self.length()?;
        if n > 0 && !(1..=12).contains(&t) {
            return Err(bad("invalid NBT list type"));
        }
        Ok((t, n))
    }
    fn skip(&mut self, t: u8, depth: u8) -> R<()> {
        if depth > 64 {
            return Err(bad("NBT nesting limit exceeded"));
        }
        match t {
            1..=6 => {
                self.take([0, 1, 2, 4, 8, 4, 8][t as usize])?;
            }
            7 | 11 | 12 => {
                let stride = match t {
                    7 => 1,
                    11 => 4,
                    _ => 8,
                };
                let n = self
                    .length()?
                    .checked_mul(stride)
                    .ok_or_else(|| bad("array length overflow"))?;
                self.take(n)?;
            }
            8 => {
                self.string()?;
            }
            9 => {
                let (kind, n) = self.list()?;
                if (1..=6).contains(&kind) {
                    let size = n
                        .checked_mul([0, 1, 2, 4, 8, 4, 8][kind as usize])
                        .ok_or_else(|| bad("list size overflow"))?;
                    self.take(size)?;
                } else {
                    self.charge(n)?;
                    for _ in 0..n {
                        self.skip(kind, depth + 1)?
                    }
                }
            }
            10 => {
                while let Some((kind, _)) = self.next_field()? {
                    self.skip(kind, depth + 1)?
                }
            }
            _ => return Err(bad("unknown NBT type")),
        }
        Ok(())
    }
}

fn level_field<'a, T>(
    p: &mut Nbt<'a>,
    field: &[u8],
    kind: u8,
    consume: impl Fn(&mut Nbt<'a>) -> R<T>,
) -> R<Option<T>> {
    let mut value = None;
    while let Some((tag, key)) = p.next_field()? {
        if key == field {
            if tag != kind || value.is_some() {
                return Err(bad("invalid or duplicate level field"));
            }
            value = Some(consume(p)?);
        } else {
            p.skip(tag, 0)?;
        }
    }
    Ok(value)
}

fn level_version_label(bytes: &[u8]) -> R<Option<&[u8]>> {
    let mut p = Nbt {
        rest: bytes,
        budget: 50_000,
    };
    if p.u8()? != 10 {
        return Err(bad("missing level root compound"));
    }
    p.string()?;
    let name = level_field(&mut p, b"Data", 10, |data| {
        level_field(data, b"Version", 10, |version| {
            level_field(version, b"Name", 8, |entry| entry.string())
        })
    })?
    .flatten()
    .flatten();
    if !p.rest.is_empty() {
        return Err(bad("trailing bytes after level root"));
    }
    Ok(name)
}

fn level_version_name(bytes: &[u8]) -> R<Option<String>> {
    let Some(name) = level_version_label(bytes)? else {
        return Ok(None);
    };
    // Stores release, snapshot and pre-release labels, but not paths, controls
    // or malformed identifier-like data. Matching is still exact and allowlisted
    // independently by the detector of local client assets.
    if name.len() > 48
        || !name.first().is_some_and(u8::is_ascii_digit)
        || !name.last().is_some_and(u8::is_ascii_alphanumeric)
        || !name
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b' '))
    {
        return Ok(None);
    }
    Ok(Some(std::str::from_utf8(name).unwrap().to_owned()))
}

fn name(bytes: &[u8]) -> R<String> {
    // Canonical unqualified names refer to the minecraft namespace.
    let s = std::str::from_utf8(bytes).map_err(|_| bad("non-UTF8 block identifier"))?;
    let (ns, path) = s.split_once(':').unwrap_or(("minecraft", s));
    fn base(b: u8) -> bool {
        b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'.' | b'-')
    }
    if ns.is_empty()
        || path.is_empty()
        || !ns.bytes().all(base)
        || !path.bytes().all(|b| base(b) || b == b'/')
    {
        return Err(bad("invalid block identifier in palette"));
    }
    Ok(if s.contains(':') {
        s.to_owned()
    } else {
        format!("minecraft:{s}")
    })
}

// Disk NBT uses Java modified UTF-8. Most property names and values are ASCII;
// the fallback handles Java's encoded NUL and surrogate pairs for modded states.
fn property_text(bytes: &[u8]) -> R<String> {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return Ok(s.to_owned());
    }
    fn continuation(b: u8) -> Option<u16> {
        (b & 0xC0 == 0x80).then_some(u16::from(b & 0x3F))
    }
    let mut code = Vec::new();
    let mut remaining = bytes;
    while let Some((&first, rest)) = remaining.split_first() {
        let b = u16::from(first);
        let (width, c) = if first < 0x80 {
            (1, b)
        } else if (0xC0..=0xDF).contains(&first) {
            let tail = rest
                .first()
                .copied()
                .and_then(continuation)
                .ok_or_else(|| bad("invalid modified UTF-8 property"))?;
            let c = (b & 31) << 6 | tail;
            if c != 0 && c < 0x80 {
                return Err(bad("invalid modified UTF-8 property"));
            }
            (2, c)
        } else if (0xE0..=0xEF).contains(&first) {
            let tails = rest
                .first()
                .copied()
                .and_then(continuation)
                .zip(rest.get(1).copied().and_then(continuation))
                .ok_or_else(|| bad("invalid modified UTF-8 property"))?;
            let c = (b & 15) << 12 | tails.0 << 6 | tails.1;
            if c < 0x800 {
                return Err(bad("invalid modified UTF-8 property"));
            }
            (3, c)
        } else {
            return Err(bad("invalid modified UTF-8 property"));
        };
        code.push(c);
        remaining = &remaining[width..];
    }
    String::from_utf16(&code).map_err(|_| bad("invalid UTF-16 block property"))
}

fn properties(p: &mut Nbt<'_>) -> R<Vec<(String, String)>> {
    let mut fields = Vec::new();
    while let Some((tag, key)) = p.next_field()? {
        if tag != 8 {
            return Err(bad("block-state property must be an NBT string"));
        }
        let key = property_text(key)?;
        let value = property_text(p.string()?)?;
        fields.push((key, value));
    }
    fields.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    if fields.windows(2).any(|p| p[0].0 == p[1].0) {
        return Err(bad("duplicate block-state property"));
    }
    Ok(fields)
}

fn palette(p: &mut Nbt<'_>) -> R<Vec<BlockState>> {
    let (kind, n) = p.list()?;
    if !(1..=4096).contains(&n) || (kind != 8 && kind != 10) {
        return Err(bad("unsupported block palette list"));
    }
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        if kind == 8 {
            out.push(BlockState {
                id: name(p.string()?)?,
                properties: Vec::new(),
            });
            continue;
        }
        let mut id = None;
        let mut props = None;
        while let Some((tag, key)) = p.next_field()? {
            match (key, tag) {
                // In mixed NBT lists a tag with an empty name wraps the primitive.
                (b"Name" | b"id" | b"", 8) if id.is_none() => id = Some(name(p.string()?)?),
                (b"Properties" | b"properties", 10) if props.is_none() => {
                    props = Some(properties(p)?)
                }
                (b"Name" | b"id" | b"" | b"Properties" | b"properties", _) => {
                    return Err(bad("bad or duplicate block-state field"));
                }
                _ => p.skip(tag, 0)?,
            }
        }
        out.push(BlockState {
            id: id.ok_or_else(|| bad("palette entry without block ID"))?,
            properties: props.unwrap_or_default(),
        });
    }
    Ok(out)
}

fn states(p: &mut Nbt<'_>) -> R<Section> {
    let mut pal = None;
    let mut packed = None;
    while let Some((t, k)) = p.next_field()? {
        match (k, t) {
            (b"palette", 9) if pal.is_none() => pal = Some(palette(p)?),
            (b"data", 12) if packed.is_none() => {
                let n = p.length()?;
                if n > 820 {
                    return Err(bad("oversized section data array"));
                }
                packed = Some(p.take(n * 8)?);
            }
            (b"palette" | b"data", _) => return Err(bad("invalid or duplicate block state field")),
            _ => p.skip(t, 0)?,
        }
    }
    let pal = pal.ok_or_else(|| bad("section block_states without palette"))?;
    if pal.len() == 1 {
        if packed.is_some_and(|p| !p.is_empty()) {
            return Err(bad("unexpected data for single-value palette"));
        }
        return Ok(Section {
            palette: pal,
            indices: Vec::new(),
        });
    }
    let packed = packed.ok_or_else(|| bad("multivalued palette without data"))?;
    let bits = (usize::BITS - (pal.len() - 1).leading_zeros()).max(4);
    let per = 64 / bits as usize;
    let words = 4096_usize.div_ceil(per);
    if packed.len() != words * 8 {
        return Err(bad("incorrect length for padded section data"));
    }
    let mut indices = Vec::with_capacity(4096);
    let mask = (1u64 << bits) - 1;
    for &raw in packed.as_chunks::<8>().0 {
        let mut word = u64::from_be_bytes(raw);
        for _ in 0..per {
            if indices.len() == 4096 {
                break;
            }
            let idx = (word & mask) as u16;
            if usize::from(idx) >= pal.len() {
                return Err(bad("section palette index out of bounds"));
            }
            indices.push(idx);
            word >>= bits;
        }
    }
    Ok(Section {
        palette: pal,
        indices,
    })
}

fn biome_palette(p: &mut Nbt<'_>) -> R<SectionBiomes> {
    let mut palette = None;
    let mut packed = None;
    while let Some((tag, key)) = p.next_field()? {
        match (key, tag) {
            (b"palette", 9) if palette.is_none() => {
                let (kind, n) = p.list()?;
                if kind != 8 || !(1..=64).contains(&n) {
                    return Err(bad("invalid biome palette length or type"));
                }
                p.charge(n)?;
                let mut entries = Vec::with_capacity(n);
                for _ in 0..n {
                    let bytes = p.string()?;
                    if bytes.len() > 512 {
                        return Err(bad("oversized biome identifier"));
                    }
                    entries.push(name(bytes)?);
                }
                palette = Some(entries);
            }
            (b"data", 12) if packed.is_none() => {
                let n = p.length()?;
                // For 64 samples (at most 6 bits), at most 7 padded longs.
                if n > 7 {
                    return Err(bad("oversized biome data array"));
                }
                packed = Some(p.take(n * 8)?);
            }
            (b"palette" | b"data", _) => {
                return Err(bad("invalid or duplicate biome field"));
            }
            _ => p.skip(tag, 0)?,
        }
    }
    let palette = palette.ok_or_else(|| bad("biomes without palette"))?;
    if palette.len() == 1 {
        if packed.is_some_and(|p| !p.is_empty()) {
            return Err(bad("unexpected data for single-value biome palette"));
        }
        return Ok(SectionBiomes {
            palette,
            indices: None,
        });
    }
    let bits = (usize::BITS - (palette.len() - 1).leading_zeros()) as usize;
    let per = 64 / bits;
    let packed = packed.ok_or_else(|| bad("multivalued biome palette without data"))?;
    if packed.len() != 64usize.div_ceil(per) * 8 {
        return Err(bad("incorrect length for padded biome data"));
    }
    let mut indices = [0; 64];
    let mask = (1u64 << bits) - 1;
    for (&raw, cells) in packed
        .as_chunks::<8>()
        .0
        .iter()
        .zip(indices.chunks_mut(per))
    {
        let mut word = u64::from_be_bytes(raw);
        for id in cells {
            let index = word & mask;
            if index as usize >= palette.len() {
                return Err(bad("biome palette index out of bounds"));
            }
            *id = index as u8;
            word >>= bits;
        }
    }
    Ok(SectionBiomes {
        palette,
        indices: Some(indices),
    })
}

/// Consume the full compound using the same structural checks as the old
/// skip-only reader. A safely delimited, unsupported palette does not invalidate
/// the block data, but broken NBT boundaries or resource limits still do.
fn optional_biomes(p: &mut Nbt<'_>) -> R<Option<SectionBiomes>> {
    let before = p.rest;
    p.skip(10, 0)?;
    let bytes = &before[..before.len() - p.rest.len()];
    Ok(biome_palette(&mut Nbt {
        rest: bytes,
        budget: 1_000_000,
    })
    .ok())
}

fn decode(bytes: &[u8], cx: i32, cz: i32, want_biomes: bool) -> R<Chunk> {
    let mut p = Nbt {
        rest: bytes,
        budget: 1_000_000,
    };
    if p.u8()? != 10 {
        return Err(bad("missing chunk root compound"));
    }
    p.string()?;
    let mut map = BTreeMap::new();
    let mut pots = pots::Pots::new();
    let mut biome_map = BTreeMap::new();
    let mut seen = false;
    let mut data_version = None;
    while let Some((t, k)) = p.next_field()? {
        match (k, t) {
            (b"DataVersion", 3) => data_version = Some(p.i32()?),
            (b"xPos" | b"zPos", 3) => {
                let coord = p.i32()?;
                if coord != if k == b"xPos" { cx } else { cz } {
                    return Err(bad("stored chunk coordinate differs from region slot"));
                }
            }
            (b"Level", 10) => return Err(bad("pre-1.18 Level chunks are not supported")),
            (b"block_entities", 9) => pots::read(&mut p, cx, cz, &mut pots)?,
            (b"sections", 9) if !seen => {
                seen = true;
                let (kind, n) = p.list()?;
                if n > 256 || (kind != 10 && n > 0) {
                    return Err(bad("invalid section list"));
                }
                for _ in 0..n {
                    let mut y = None;
                    let mut blocks = None;
                    let mut biomes = None;
                    let mut seen_biomes = false;
                    while let Some((t, k)) = p.next_field()? {
                        match (k, t) {
                            (b"Y", 1) if y.is_none() => y = Some(i32::from(p.u8()? as i8)),
                            (b"block_states", 10) if blocks.is_none() => {
                                blocks = Some(states(&mut p)?)
                            }
                            (b"Y" | b"block_states", _) => {
                                return Err(bad("invalid or duplicate section field"));
                            }
                            (b"biomes", 10) if want_biomes && !seen_biomes => {
                                seen_biomes = true;
                                biomes = optional_biomes(&mut p)?;
                            }
                            (b"biomes", _) if want_biomes => {
                                seen_biomes = true;
                                biomes = None;
                                p.skip(t, 0)?;
                            }
                            _ => p.skip(t, 0)?,
                        }
                    }
                    if let Some(y) = y.filter(|_| seen_biomes) {
                        use std::collections::btree_map::Entry;
                        match biome_map.entry(y) {
                            Entry::Vacant(entry) => {
                                entry.insert(biomes);
                            }
                            Entry::Occupied(mut entry) => {
                                entry.insert(None);
                            }
                        }
                    }
                    if let Some(s) = blocks {
                        let y = y.ok_or_else(|| bad("block section missing Y"))?;
                        if map.insert(y, s).is_some() {
                            return Err(bad("duplicate block section Y"));
                        }
                    }
                }
            }
            (b"sections", _) => return Err(bad("invalid or duplicate sections tag")),
            _ => p.skip(t, 0)?,
        }
    }
    if !seen {
        return Err(bad("no modern sections list at chunk root"));
    }
    if !p.rest.is_empty() {
        return Err(bad("trailing bytes after chunk root"));
    }
    pots::apply(&mut map, pots)?;
    let base = map.keys().next().copied().unwrap_or(0);
    let n = map
        .keys()
        .next_back()
        .map(|max| (1 + *max - base) as usize)
        .unwrap_or(0);
    let mut sections: Vec<Option<Section>> = (0..n).map(|_| None).collect();
    for (y, sec) in map {
        sections[(y - base) as usize] = Some(sec)
    }
    Ok(Chunk {
        data_version,
        base,
        sections,
        biomes: biome_map
            .into_iter()
            .filter_map(|(y, b)| b.map(|b| (y, b)))
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{
        write::{GzEncoder, ZlibEncoder},
        Compression,
    };
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    // Each test creates unique disposable files under the process temp directory.
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!(
                "geonexis-world-rust-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn string(out: &mut Vec<u8>, s: &[u8]) {
        out.extend((s.len() as u16).to_be_bytes());
        out.extend(s)
    }
    fn head(out: &mut Vec<u8>, tag: u8, key: &[u8]) {
        out.push(tag);
        string(out, key)
    }
    fn int(out: &mut Vec<u8>, key: &[u8], v: i32) {
        head(out, 3, key);
        out.extend(v.to_be_bytes())
    }
    fn blockstr(out: &mut Vec<u8>, key: &[u8], id: &str) {
        head(out, 8, key);
        string(out, id.as_bytes())
    }
    #[test]
    fn pot_block_entity_reaches_the_static_model_in_java_order() {
        let mut v = vec![];
        head(&mut v, 10, b"");
        head(&mut v, 9, b"block_entities");
        v.push(10);
        v.extend(1i32.to_be_bytes());
        int(&mut v, b"x", -1);
        int(&mut v, b"y", 0);
        int(&mut v, b"z", 1);
        blockstr(&mut v, b"id", "minecraft:decorated_pot");
        head(&mut v, 9, b"sherds");
        v.push(8);
        v.extend(4i32.to_be_bytes());
        for id in ["angler", "arms_up", "blade", "heart"] {
            string(&mut v, format!("minecraft:{id}_pottery_sherd").as_bytes());
        }
        v.push(0);
        head(&mut v, 9, b"sections");
        v.push(10);
        v.extend(1i32.to_be_bytes());
        head(&mut v, 1, b"Y");
        v.push(0);
        head(&mut v, 10, b"block_states");
        head(&mut v, 9, b"palette");
        v.push(8);
        v.extend(1i32.to_be_bytes());
        string(&mut v, b"minecraft:decorated_pot");
        v.extend([0, 0, 0]);
        let chunk = decode(&v, -1, 0, false).unwrap();
        assert!(chunk.block_state(14, 0, 1).unwrap().properties.is_empty());
        let mut json = b"{\"id\":0".to_vec();
        crate::special::append(&mut json, chunk.block_state(15, 0, 1).unwrap()).unwrap();
        json.push(b'}');
        let result: serde_json::Value = serde_json::from_slice(&json).unwrap();
        let faces = &result["builtin"][0]["faces"];
        for (dir, id) in [
            ("north", "angler"),
            ("west", "arms_up"),
            ("east", "blade"),
            ("south", "heart"),
        ] {
            assert!(faces[dir]["texture"]
                .as_str()
                .unwrap()
                .ends_with(&format!("/{id}_pottery_pattern")));
        }
    }

    fn sample() -> Vec<u8> {
        let mut v = vec![];
        head(&mut v, 10, b"");
        int(&mut v, b"xPos", -33);
        int(&mut v, b"zPos", -1);
        int(&mut v, b"DataVersion", 1234);
        // Unrelated Java MUTF-8 string not representable as Rust UTF-8.
        head(&mut v, 8, b"skip_me");
        string(&mut v, &[0xc0, 0x80]);
        head(&mut v, 9, b"sections");
        v.push(10);
        v.extend(3i32.to_be_bytes());
        head(&mut v, 1, b"Y");
        v.push(252);
        head(&mut v, 10, b"block_states");
        head(&mut v, 9, b"palette");
        v.push(10);
        v.extend(17i32.to_be_bytes());
        for i in 0..17 {
            let key = if i == 0 {
                b"".as_slice()
            } else if i == 1 {
                b"Name".as_slice()
            } else {
                b"id".as_slice()
            };
            blockstr(&mut v, key, &format!("test:b{i}"));
            if i >= 1 {
                head(
                    &mut v,
                    10,
                    if i == 1 { b"Properties" } else { b"properties" },
                );
                blockstr(&mut v, b"waterlogged", "false");
                blockstr(&mut v, b"axis", if i == 1 { "x" } else { "y" });
                v.push(0)
            }
            v.push(0);
        }
        // Five bits, twelve IDs per long; positions 11,12 straddle the word padding.
        let mut words = vec![0u64; 342];
        for (i, w) in [
            (0usize, 2u64),
            (1, 1),
            (11, 16),
            (12, 14),
            (255, 3),
            (256, 4),
            (4095, 5),
        ] {
            words[i / 12] |= w << (5 * (i % 12));
        }
        head(&mut v, 12, b"data");
        v.extend((words.len() as i32).to_be_bytes());
        for w in words {
            v.extend(w.to_be_bytes())
        }
        v.extend([0, 0]); // block states, section
        head(&mut v, 10, b"block_states");
        head(&mut v, 9, b"palette");
        v.push(8);
        v.extend(1i32.to_be_bytes());
        string(&mut v, b"stone");
        v.push(0);
        head(&mut v, 1, b"Y");
        v.push(1);
        v.push(0); // keys deliberately reordered
        head(&mut v, 1, b"Y");
        v.push(2);
        head(&mut v, 7, b"SkyLight");
        v.extend(0i32.to_be_bytes());
        v.push(0);
        v.push(0);
        v
    }
    fn biome_tag(v: &mut Vec<u8>, ids: &[&str], words: Option<&[u64]>) {
        head(v, 10, b"biomes");
        // Exercise out-of-order keys (data first).
        if let Some(words) = words {
            head(v, 12, b"data");
            v.extend((words.len() as i32).to_be_bytes());
            for word in words {
                v.extend(word.to_be_bytes());
            }
        }
        head(v, 9, b"palette");
        v.push(8);
        v.extend((ids.len() as i32).to_be_bytes());
        for id in ids {
            string(v, id.as_bytes());
        }
        v.push(0);
    }

    fn biome_fixture(first_biomes: &[u8], second_biomes: &[u8]) -> Vec<u8> {
        let mut v = Vec::new();
        head(&mut v, 10, b"");
        int(&mut v, b"xPos", -33);
        int(&mut v, b"zPos", -1);
        int(&mut v, b"DataVersion", 5023);
        head(&mut v, 9, b"sections");
        v.push(10);
        v.extend(2i32.to_be_bytes());
        head(&mut v, 1, b"Y");
        v.push(255);
        v.extend(first_biomes);
        head(&mut v, 10, b"block_states");
        head(&mut v, 9, b"palette");
        v.push(8);
        v.extend(1i32.to_be_bytes());
        string(&mut v, b"minecraft:stone");
        v.extend([0, 0]);
        v.extend(second_biomes);
        head(&mut v, 1, b"Y");
        v.push(0);
        // Biome-only section and root end tags.
        v.extend([0, 0]);
        v
    }

    fn biome_sample(first_biomes: &[u8], second_biomes: &[u8]) -> R<Chunk> {
        decode(&biome_fixture(first_biomes, second_biomes), -33, -1, true)
    }

    #[test]
    fn stored_biomes_support_negative_y_and_padded_words() {
        let mut below = Vec::new();
        let mut above = Vec::new();
        let mut packed = [0u64; 4];
        // Five entries → 3 bits, 21 quart cells per padded long.
        // Entries #20, #21 straddle the padding; their Y is -12.
        packed[0] |= 4 << 60;
        packed[1] |= 3;
        packed[3] = 2; // Last cell at local (15,15), absolute Y -1.
        biome_tag(
            &mut below,
            &[
                "forest",
                "minecraft:river",
                "test:deep_cave",
                "minecraft:plains",
                "test:vibrant",
            ],
            Some(&packed),
        );
        biome_tag(&mut above, &["moderner_beta:classic_14a_08"], None);
        let chunk = biome_sample(&below, &above).unwrap();
        assert_eq!(chunk.section_ys().collect::<Vec<_>>(), vec![-1]);
        assert_eq!(chunk.block_name(0, -16, 0), "minecraft:stone");
        assert_eq!(chunk.block_name(0, 0, 0), AIR);
        assert_eq!(chunk.biome_at(0, -16, 0), Some("minecraft:forest"));
        assert_eq!(chunk.biome_at(0, -12, 4), Some("test:vibrant"));
        assert_eq!(chunk.biome_at(4, -12, 4), Some("minecraft:plains"));
        assert_eq!(chunk.biome_at(7, -9, 7), Some("minecraft:plains"));
        assert_eq!(chunk.biome_at(15, -1, 15), Some("test:deep_cave"));
        assert_eq!(
            chunk.biome_at(0, 0, 0),
            Some("moderner_beta:classic_14a_08")
        );
        assert_eq!(chunk.biome_at(0, -17, 0), None);
        assert_eq!(chunk.biome_at(0, 16, 0), None);
        assert_eq!(chunk.biome_at(16, 0, 0), None);
        assert_eq!(chunk.biome_at(0, 0, 16), None);
    }

    #[test]
    fn malformed_optional_biomes_do_not_discard_blocks_or_neighbor_biomes() {
        let mut valid = Vec::new();
        biome_tag(&mut valid, &["minecraft:river"], None);
        let mut bad = Vec::new();
        // 2 bits but index 3 is undefined for the three-entry palette.
        biome_tag(&mut bad, &["forest", "plains", "river"], Some(&[3, 0]));
        let chunk = biome_sample(&bad, &valid).unwrap();
        assert_eq!(chunk.block_name(0, -16, 0), "minecraft:stone");
        assert_eq!(chunk.biome_at(0, -16, 0), None);
        assert_eq!(chunk.biome_at(0, 0, 0), Some("minecraft:river"));

        let mut duplicate = valid.clone();
        duplicate.extend(&valid);
        let chunk = biome_sample(&duplicate, &[]).unwrap();
        assert_eq!(chunk.block_name(0, -16, 0), "minecraft:stone");
        assert_eq!(chunk.biome_at(0, -16, 0), None);
        assert_eq!(chunk.biome_at(0, 0, 0), None);
    }

    fn compressed(nbt: &[u8], codec: u8) -> Vec<u8> {
        match codec {
            1 => {
                let mut enc = GzEncoder::new(vec![], Compression::fast());
                enc.write_all(nbt).unwrap();
                enc.finish().unwrap()
            }
            2 => {
                let mut enc = ZlibEncoder::new(vec![], Compression::fast());
                enc.write_all(nbt).unwrap();
                enc.finish().unwrap()
            }
            _ => nbt.to_vec(),
        }
    }
    fn region(dir: &Path, codec: u8, data: &[u8], external: bool) {
        let size = if external { 1 } else { 1 + data.len() };
        let sectors = (size + 4).div_ceil(4096);
        let mut bytes = vec![0u8; 8192 + sectors * 4096];
        // (-33,-1) is local chunk (31,31) in region (-2,-1).
        bytes[4092..4096].copy_from_slice(&[0, 0, 2, sectors as u8]);
        bytes[8192..8196].copy_from_slice(&(size as u32).to_be_bytes());
        bytes[8196] = codec | if external { 128 } else { 0 };
        if external {
            fs::write(dir.join("c.-33.-1.mcc"), data).unwrap()
        } else {
            bytes[8197..8197 + data.len()].copy_from_slice(data)
        }
        fs::write(dir.join("r.-2.-1.mca"), bytes).unwrap()
    }
    #[test]
    fn biome_reader_is_opt_in_and_keeps_region_bytes_unchanged() {
        let tmp = Temp::new();
        let dir = tmp.0.join("region");
        fs::create_dir(&dir).unwrap();
        let mut below = Vec::new();
        biome_tag(&mut below, &["minecraft:river"], None);
        region(&dir, 2, &compressed(&biome_fixture(&below, &[]), 2), false);
        let file = dir.join("r.-2.-1.mca");
        let before = fs::read(&file).unwrap();
        let blocks = read_chunk(&tmp.0, -33, -1).unwrap().unwrap();
        let both = read_chunk_with_biomes(&tmp.0, -33, -1).unwrap().unwrap();
        assert_eq!(blocks.block_name(0, -16, 0), "minecraft:stone");
        assert_eq!(both.block_name(0, -16, 0), "minecraft:stone");
        assert_eq!(blocks.biome_at(0, -16, 0), None);
        assert_eq!(both.biome_at(0, -16, 0), Some("minecraft:river"));
        assert!(both.retained_bytes() > blocks.retained_bytes());
        assert_eq!(fs::read(&file).unwrap(), before);
    }

    #[test]
    fn reads_negative_region_slot_each_codec_and_new_world_path() {
        for codec in [1, 2, 3] {
            let tmp = Temp::new();
            let dir = tmp.0.join("dimensions/minecraft/overworld/region");
            fs::create_dir_all(&dir).unwrap();
            fs::create_dir(tmp.0.join("region")).unwrap();
            region(&dir, codec, &compressed(&sample(), codec), false);
            let c = read_chunk(&tmp.0, -33, -1).unwrap().unwrap();
            assert_eq!(c.data_version, Some(1234));
            assert_eq!(c.section_ys().collect::<Vec<_>>(), vec![-4, 1]);
            assert_eq!(
                c.block_state(0, -64, 0).unwrap().properties,
                [
                    ("axis".to_owned(), "y".to_owned()),
                    ("waterlogged".to_owned(), "false".to_owned())
                ]
            );
            assert_eq!(
                c.block_state(1, -64, 0).unwrap().properties[0],
                ("axis".to_owned(), "x".to_owned())
            );
            assert!(c.block_state(2, -64, 0).unwrap().properties.is_empty());
            assert!(c.block_state(0, -48, 0).is_none());
            assert_eq!(c.block_name(0, -64, 0), "test:b2");
            assert_eq!(c.block_name(11, -64, 0), "test:b16");
            assert_eq!(c.block_name(12, -64, 0), "test:b14");
            assert_eq!(c.block_name(15, -64, 15), "test:b3");
            assert_eq!(c.block_name(0, -63, 0), "test:b4");
            assert_eq!(c.block_name(15, -49, 15), "test:b5");
            assert_eq!(c.block_name(1, 29, 1), "minecraft:stone");
            assert_eq!(c.block_name(0, -48, 0), AIR);
            assert!(c.retained_bytes() >= 8192);
            assert!(read_chunk(&tmp.0, -34, -1).unwrap().is_none());
            assert!(read_chunk(&tmp.0, 3200, 3200).unwrap().is_none());
        }
    }
    fn level_fixture(version: &str) -> Vec<u8> {
        let mut v = Vec::new();
        head(&mut v, 10, b"");
        blockstr(&mut v, b"Name", "99.99");
        head(&mut v, 10, b"Data");
        blockstr(&mut v, b"LevelName", "99.99");
        int(&mut v, b"DataVersion", 5023);
        head(&mut v, 10, b"Version");
        int(&mut v, b"Id", 5023);
        blockstr(&mut v, b"Name", version);
        v.extend([0, 0, 0]);
        v
    }

    #[test]
    fn map_points_use_only_bounded_save_fields_and_floor_player_coordinates() {
        let tmp = Temp::new();
        let path = tmp.0.join("level.dat");
        let mut v = level_fixture("26.3");
        v.truncate(v.len() - 2);
        int(&mut v, b"SpawnX", 16);
        int(&mut v, b"SpawnZ", -1);
        let read = |mut tags: Vec<u8>| {
            tags.extend([0, 0]);
            fs::write(&path, compressed(&tags, 1)).unwrap();
            probe_level_map(&tmp.0)
        };
        let legacy = read(v.clone()).unwrap();
        assert_eq!(legacy.data_version, Some(5023));
        assert_eq!(legacy.spawn.unwrap().xz, [16, -1]);
        assert!(legacy.player.is_none());
        head(&mut v, 10, b"spawn");
        blockstr(&mut v, b"dimension", "test:sky");
        head(&mut v, 11, b"pos");
        for n in [3_i32, -122, 401, 2] {
            v.extend(n.to_be_bytes());
        }
        v.push(0);
        head(&mut v, 10, b"Player");
        blockstr(&mut v, b"Dimension", "minecraft:the_end");
        head(&mut v, 9, b"Pos");
        v.extend([6, 0, 0, 0, 3]);
        for x in [-0.01_f64, -92.0, -16.3] {
            v.extend(x.to_be_bytes());
        }
        v.push(0);
        let points = read(v.clone()).unwrap();
        assert_eq!(
            points.spawn,
            Some(MapPoint {
                dimension: "test:sky".into(),
                xz: [-122, 2]
            })
        );
        assert_eq!(
            points.player,
            Some(MapPoint {
                dimension: "minecraft:the_end".into(),
                xz: [-1, -17]
            })
        );
        for invalid in [f64::NAN, f64::INFINITY, 30_000_000.0] {
            let mut tags = v.clone();
            let at = tags.len() - 9;
            tags[at..at + 8].copy_from_slice(&invalid.to_be_bytes());
            assert!(read(tags).unwrap().player.is_none());
        }
        int(&mut v, b"SpawnX", 0);
        assert!(read(v).is_none());
    }

    #[test]
    fn level_version_reads_only_standard_metadata_from_world_or_file() {
        let tmp = Temp::new();
        let data = tmp.0.join("level.dat");
        let raw = compressed(&level_fixture("26.3"), 1);
        fs::write(&data, &raw).unwrap();
        assert_eq!(probe_level_version(&tmp.0).as_deref(), Some("26.3"));
        assert_eq!(probe_level_version(&data).as_deref(), Some("26.3"));
        assert_eq!(fs::read(&data).unwrap(), raw);
        assert_eq!(
            level_version_name(&level_fixture("26.3 Pre-Release 1"))
                .unwrap()
                .as_deref(),
            Some("26.3 Pre-Release 1")
        );
        assert_eq!(
            level_version_name(&level_fixture("25w12a"))
                .unwrap()
                .as_deref(),
            Some("25w12a")
        );
    }

    #[test]
    fn level_version_does_not_guess_from_malformed_or_unsafe_metadata() {
        let tmp = Temp::new();
        let data = tmp.0.join("level.dat");
        assert_eq!(probe_level_version(&tmp.0), None);
        for invalid in ["", "26.3/../../asset.jar", "26.3\n", "another world"] {
            fs::write(&data, compressed(&level_fixture(invalid), 1)).unwrap();
            assert_eq!(probe_level_version(&tmp.0), None);
        }
        let mut partial = compressed(&level_fixture("26.3"), 1);
        partial.truncate(partial.len() - 3);
        fs::write(&data, partial).unwrap();
        assert_eq!(probe_level_version(&tmp.0), None);

        let mut decoy = Vec::new();
        head(&mut decoy, 10, b"");
        head(&mut decoy, 10, b"Version");
        blockstr(&mut decoy, b"Name", "99.99");
        decoy.extend([0, 0]);
        fs::write(&data, compressed(&decoy, 1)).unwrap();
        assert_eq!(probe_level_version(&tmp.0), None);
        assert_eq!(probe_level_version(&tmp.0.join("region")), None);
    }

    #[test]
    fn modified_utf8_preserves_java_strings() {
        // Java encodes a NUL and Unicode astral characters via UTF-16 units.
        let bytes = [b'a', 0xC0, 0x80, 0xED, 0xA0, 0xBD, 0xED, 0xB8, 0x80];
        assert_eq!(property_text(&bytes).unwrap(), "a\0😀");
        assert!(property_text(&[0xC0, 0x81]).is_err());
    }
    #[test]
    fn external_zlib_and_unrecognized_compression() {
        let tmp = Temp::new();
        let dir = tmp.0.join("region");
        fs::create_dir(&dir).unwrap();
        region(&dir, 2, &compressed(&sample(), 2), true);
        assert!(read_chunk(&tmp.0, -33, -1).unwrap().is_some());
        region(&dir, 4, &[1], false);
        assert!(read_chunk(&tmp.0, -33, -1)
            .unwrap_err()
            .to_string()
            .contains("compression 4"))
    }
    #[test]
    fn mismatched_coordinate_and_truncated_nbt_are_errors() {
        let mut input = sample();
        assert!(decode(&input, -32, -1, false).is_err());
        input.pop();
        assert!(decode(&input, -33, -1, false).is_err());
        assert!(decode(
            &[10, 0, 0, 10, 0, 5, b'L', b'e', b'v', b'e', b'l', 0, 0],
            0,
            0,
            false
        )
        .unwrap_err()
        .to_string()
        .contains("pre-1.18"));
    }
    #[test]
    fn last_sector_may_omit_padding_but_never_payload_or_allocated_sectors() {
        let tmp = Temp::new();
        let dir = tmp.0.join("region");
        fs::create_dir(&dir).unwrap();
        let path = dir.join("r.-2.-1.mca");
        for codec in [2, 3] {
            let data = compressed(&sample(), codec);
            region(&dir, codec, &data, false);
            let mut raw = fs::read(&path).unwrap();
            raw.truncate(8197 + data.len());
            fs::write(&path, &raw).unwrap();
            assert!(read_chunk(&dir, -33, -1).unwrap().is_some());
            raw[4095] += 1;
            fs::write(&path, &raw).unwrap();
            assert!(read_chunk(&dir, -33, -1).is_err());
            raw[4095] -= 1;
            raw.pop();
            fs::write(&path, raw).unwrap();
            assert!(read_chunk(&dir, -33, -1).is_err());
        }
    }

    #[test]
    fn damaged_sector_size_and_out_of_range_block_id_are_errors() {
        let tmp = Temp::new();
        let dir = tmp.0.join("region");
        fs::create_dir(&dir).unwrap();
        region(&dir, 3, &sample(), false);
        let path = dir.join("r.-2.-1.mca");
        let mut bytes = fs::read(&path).unwrap();
        bytes[8192] = 255;
        fs::write(path, bytes).unwrap();
        assert!(read_chunk(&dir, -33, -1)
            .unwrap_err()
            .to_string()
            .contains("chunk length"));
        let mut v = sample();
        let tag = b"data\0\0\x01\x56";
        let i = v.windows(tag.len()).position(|w| w == tag).unwrap() + tag.len();
        v[i + 7] |= 31;
        assert!(decode(&v, -33, -1, false)
            .unwrap_err()
            .to_string()
            .contains("index out of bounds"));
    }
}
