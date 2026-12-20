//! Replay completed Rust mesh batches, including the prototype numbering.
//! Never cache a .blend, script or file name. The ordinary bounded Blender
//! decoder still validates every coordinate, material, index and final count.
use super::{bundles::Plane, checkpoint::Journal, Repeat, Result, Stats};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
};

const HEADER: usize = 512 * 1024;
const BAD: &str = "Lot de reprise endommagé. Choisis un dossier neuf.";
// 10M stored quads at 100 bytes each, 24M points at 16 bytes, plus headers.
const LIMIT: u64 = 1536 * 1024 * 1024;

struct Pending {
    path: std::path::PathBuf,
    part: std::path::PathBuf,
    file: io::BufWriter<File>,
    crc: crc32fast::Hasher,
}

pub(super) struct Capture<'a, W> {
    output: &'a mut W,
    pending: Option<Pending>,
}

impl<'a, W> Capture<'a, W> {
    pub fn new(output: &'a mut W, journal: Option<&Journal>, x: i32, z: i32) -> Result<Self> {
        let Some(cache) = journal else {
            return Ok(Self {
                output,
                pending: None,
            });
        };
        let path = cache.root.join(format!("{x}_{z}.mesh"));
        // A killed worker can leave an incomplete batch. Keep it with the
        // bridge's temporary assets, never among the published checkpoints.
        let scratch = std::env::var_os("GEONEXIS_SCRATCH")
            .and_then(|v| std::path::PathBuf::from(v).canonicalize().ok())
            .filter(|v| {
                v.parent() == cache.root.parent()
                    && v.is_dir()
                    && v.file_name()
                        .and_then(|s| s.to_str())
                        .is_some_and(|s| s.starts_with(".gx-assets-"))
            });
        let part = scratch
            .as_ref()
            .unwrap_or(&cache.root)
            .join(format!("{x}_{z}"))
            .with_extension(format!(
                "{}-{}.tmp",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_nanos()
            ));
        let f = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&part)?;
        Ok(Self {
            output,
            pending: Some(Pending {
                path,
                part,
                file: io::BufWriter::with_capacity(256 * 1024, f),
                crc: crc32fast::Hasher::new_with_initial(cache.checksum(x, z)),
            }),
        })
    }
    pub fn finish(self, s: &Stats) -> Result<()> {
        let Some(mut pending) = self.pending else {
            return Ok(());
        };
        let meta = serde_json::to_vec(&Snapshot::from_stats(s))?;
        if meta.len() > HEADER {
            return Err(BAD.into());
        }
        let len = (meta.len() as u32).to_le_bytes();
        pending.crc.update(&meta);
        pending.crc.update(&len);
        pending.file.write_all(&meta)?;
        pending.file.write_all(&len)?;
        pending
            .file
            .write_all(&pending.crc.finalize().to_le_bytes())?;
        pending.file.flush()?;
        pending.file.get_ref().sync_data()?;
        drop(pending.file);
        fs::hard_link(&pending.part, pending.path)?;
        fs::remove_file(pending.part)?;
        Ok(())
    }
}

impl<W: Write> Write for Capture<'_, W> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.output.write_all(data)?;
        if let Some(pending) = &mut self.pending {
            pending.file.write_all(data)?;
            pending.crc.update(data);
        }
        Ok(data.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        self.output.flush()
    }
}

#[derive(Serialize, Deserialize)]
struct Snapshot {
    counts: [u64; 7],
    prototypes: Vec<(Repeat, u32)>,
    bundles: Vec<(Vec<Plane>, u32)>,
}

impl Snapshot {
    fn from_stats(s: &Stats) -> Self {
        Self {
            counts: [
                s.unmerged,
                s.merged,
                s.stored,
                s.instances,
                s.missing,
                s.objects.into(),
                s.checked,
            ],
            prototypes: s.prototypes.iter().map(|(k, v)| (*k, *v)).collect(),
            bundles: s.bundles.iter().map(|(k, v)| (k.clone(), *v)).collect(),
        }
    }
    fn update(self, s: &mut Stats) -> Result<()> {
        let [unmerged, merged, stored, instances, missing, objects, checked] = self.counts;
        if merged > unmerged
            || missing > unmerged
            || checked > 1_073_741_824
            || self
                .counts
                .iter()
                .zip(Self::from_stats(s).counts)
                .any(|(new, old)| *new < old)
            || self.prototypes.len() + self.bundles.len() > 2048
            || self
                .bundles
                .iter()
                .any(|(v, _)| !(2..=6).contains(&v.len()))
        {
            return Err(BAD.into());
        }
        let new = Stats {
            unmerged,
            merged,
            stored,
            instances,
            missing,
            objects: objects.try_into()?,
            checked,
            dense: s.dense,
            prototypes: self.prototypes.into_iter().collect(),
            bundles: self.bundles.into_iter().collect(),
        };
        new.check()?;
        let mut ids: Vec<_> = new
            .prototypes
            .values()
            .chain(new.bundles.values())
            .copied()
            .collect();
        ids.sort_unstable();
        if ids.into_iter().ne(0..new.model_count() as u32)
            || s.prototypes
                .iter()
                .any(|(k, v)| new.prototypes.get(k) != Some(v))
            || s.bundles.iter().any(|(k, v)| new.bundles.get(k) != Some(v))
        {
            return Err(BAD.into());
        }
        *s = new;
        Ok(())
    }
}

pub(super) fn restore(
    cache: &mut Journal,
    x: i32,
    z: i32,
    s: &mut Stats,
    out: &mut impl Write,
) -> Result<bool> {
    use std::io::{BufRead, Seek, SeekFrom};
    let path = cache.root.join(format!("{x}_{z}.mesh"));
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Ok(m) if m.is_file() && m.len() <= LIMIT && path.canonicalize()? == path => (),
        _ => return Err(BAD.into()),
    }
    let mut file = File::open(path)?;
    let total = file.metadata()?.len();
    if !(8..=LIMIT).contains(&total) {
        return Err(BAD.into());
    }
    file.seek(SeekFrom::End(-8))?;
    let mut footer = [0; 8];
    file.read_exact(&mut footer)?;
    let size = u32::from_le_bytes(footer[..4].try_into()?) as usize;
    if size > HEADER {
        return Err(BAD.into());
    }
    let length = total.checked_sub(size as u64 + 8).ok_or(BAD)?;
    file.rewind()?;
    let mut stream = io::BufReader::with_capacity(256 * 1024, file.take(length));
    let mut crc = crc32fast::Hasher::new_with_initial(cache.checksum(x, z));
    let mut remaining = length;
    // Keep scene framing under engine control. A cached sector can never
    // define another sector, a scene header, or an end marker.
    while remaining > 0 {
        let mut header = Vec::new();
        (&mut stream).take(257).read_until(b'\n', &mut header)?;
        if header.last() != Some(&b'\n') {
            return Err(BAD.into());
        }
        let line = std::str::from_utf8(&header)?;
        let mut parts = line.split_ascii_whitespace();
        let tag = parts.next().ok_or(BAD)?;
        let args = parts
            .map(str::parse::<i32>)
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let bytes = match (tag, args.as_slice()) {
            ("P", [_, _, _, n @ 1..=400000]) => *n as u64 * 16,
            ("T" | "M" | "B" | "C" | "D", [_, _, _, _, v @ 3..=2400000, f @ 1..=600000])
                if *v <= *f * 4 =>
            {
                *v as u64 * 12 + *f as u64 * if matches!(tag, "C" | "D") { 68 } else { 52 }
            }
            _ => return Err(BAD.into()),
        };
        remaining = remaining
            .checked_sub(header.len() as u64 + bytes)
            .ok_or(BAD)?;
        crc.update(&header);
        let mut left = bytes;
        while left > 0 {
            let buf = stream.fill_buf()?;
            if buf.is_empty() {
                return Err(BAD.into());
            }
            let n = buf.len().min(left as usize);
            crc.update(&buf[..n]);
            stream.consume(n);
            left -= n as u64;
        }
    }
    let mut file = stream.into_inner().into_inner();
    let mut meta = vec![0; size];
    file.read_exact(&mut meta)?;
    crc.update(&meta);
    crc.update(&footer[..4]);
    if crc.finalize().to_le_bytes() != footer[4..] {
        return Err(BAD.into());
    }
    let snapshot: Snapshot = serde_json::from_slice(&meta)?;
    snapshot.update(s)?;
    file.rewind()?;
    if io::copy(&mut file.take(length), out)? != length {
        return Err(BAD.into());
    }
    cache.reused += 1;
    Ok(true)
}

#[test]
fn restored_indices_are_dense_and_stable() {
    let mut s = Stats::default();
    s.prototypes.insert(Repeat::Model((1, 0, 0)), 0);
    let mut invalid = Snapshot::from_stats(&s);
    invalid.prototypes[0].1 = 1;
    assert!(invalid.update(&mut s).is_err());
    let mut invalid = Snapshot::from_stats(&s);
    invalid.prototypes.clear();
    assert!(invalid.update(&mut s).is_err());
    Snapshot::from_stats(&s).update(&mut s).unwrap();
}
