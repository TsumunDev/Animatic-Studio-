//! One cancellable sequence reader per board. Only a user request can publish a reference.
#[cfg(test)]
#[path = "sequence_tests.rs"]
mod tests;
use super::*;
mod candidate;
pub(in crate::stage::story) use candidate::ReturnDesk;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
type ResultOf<T> = Result<T, String>;
const LIMIT: u64 = 8 << 30;
const CHANGED: &str = "Retour périmé · la séquence PNG a changé.";
const BUSY: &str = "Vérification de la séquence en cours.";
const INTERRUPTED: &str = "Vérification interrompue.";
const MISSING: &str = "Image de la séquence absente ou inaccessible";

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    stamp: Stamp,
    count: u32,
    trim: u32,
}

fn filename(key: Hash) -> String {
    format!("retour-sequence-{:x}.json", Sha256::digest(key))
}
fn load_manifest(root: &Path, key: Hash) -> ResultOf<Option<Manifest>> {
    let path = root.join(filename(key));
    match path.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Ok(m) if ordinary_file(&m) && m.len() <= 4096 && canonical(&path)? == path => {}
        _ => return Err(INVALID.into()),
    }
    let record: Manifest = crate::project::read(&path).map_err(|_| INVALID)?;
    if record.stamp.version != 1
        || record.stamp.binding != key
        || !(1..=MAX_FRAMES).contains(&record.count)
        || record.stamp.frames == 0
        || record
            .trim
            .checked_add(record.stamp.frames)
            .is_none_or(|v| v > record.count)
    {
        return Err(INVALID.into());
    }
    Ok(Some(record))
}

#[derive(Clone)]
struct Verified {
    manifest: Manifest,
    proofs: Arc<[Proof]>,
}
type Outcome = ResultOf<Option<Verified>>;

fn metadata(root: &Path, relative: &Path, offset: u32) -> ResultOf<(SystemTime, u64)> {
    let path = local_path(root, relative)?;
    let meta = path
        .symlink_metadata()
        .map_err(|_| format!("{MISSING} · n° {}", offset + 1))?;
    if !ordinary_file(&meta) || meta.len() > MAX_FILE_BYTES {
        return Err(format!("{INVALID_PNG} · n° {}", offset + 1));
    }
    Ok((meta.modified().map_err(|_| UNREADABLE)?, meta.len()))
}

fn check_files(root: &Path, src: &Source, proofs: &[Proof], cancel: &AtomicBool) -> ResultOf<()> {
    for (i, p) in proofs.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(INTERRUPTED.into());
        }
        let at = i as u32;
        if metadata(root, &src.frame_path(at)?, at)? != (p.modified, p.bytes) {
            return Err(format!("{CHANGED} Image {}.", at + 1));
        }
    }
    Ok(())
}

fn scan(
    root: &Path,
    src: &Source,
    mut manifest: Manifest,
    aspect: Option<f32>,
    cancel: &AtomicBool,
) -> ResultOf<Verified> {
    src.validate()?;
    if src.frames != Some(manifest.count) {
        return Err(CHANGED.into());
    }
    let mut proofs = Vec::with_capacity(manifest.count as usize);
    let mut digest = Sha256::new();
    let mut total = 0;
    let mut dimensions = None;
    for at in 0..manifest.count {
        if cancel.load(Ordering::Relaxed) {
            return Err(INTERRUPTED.into());
        }
        let path = src.frame_path(at)?;
        let (modified, bytes) = metadata(root, &path, at)?;
        total += bytes;
        if total > LIMIT {
            return Err("La séquence dépasse 8 Gio.".into());
        }
        let data = read_png(root, &path).map_err(|e| format!("{e} · n° {}", at + 1))?;
        if data.len() as u64 != bytes {
            return Err(CHANGED.into());
        }
        // Previously accepted frames are identified byte for byte. Decode only on explicit capture.
        if let Some(aspect) = aspect {
            let (frame, _) = png_pixels(&data).map_err(|e| format!("{e} · n° {}", at + 1))?;
            let size = egui::vec2(frame.width as f32, frame.height as f32);
            if (size.x - size.y * aspect).abs() > 1. || dimensions.is_some_and(|s| s != size) {
                return Err(format!(
                    "Format incompatible avec le plan ou la séquence · n° {}",
                    at + 1
                ));
            }
            dimensions = Some(size);
            let media = Media::read(&data)?;
            if manifest.stamp.media.is_some_and(|prior| prior != media) {
                return Err(format!(
                    "Couleur, profondeur ou alpha incohérent · image {}",
                    path.display()
                ));
            }
            manifest.stamp.media = Some(media);
        } else if let Some(expected) = manifest.stamp.media
            && Media::read(&data).ok() != Some(expected)
        {
            return Err(format!("{CHANGED} Couleur ou format · {}", path.display()));
        }
        let hash: Hash = Sha256::digest(&data).into();
        digest.update(hash);
        proofs.push(Proof {
            modified,
            bytes,
            digest: hash,
        });
    }
    let hash: Hash = digest.finalize().into();
    if aspect.is_none() && hash != manifest.stamp.png {
        return Err(CHANGED.into());
    }
    manifest.stamp.png = hash;
    // Catch writes to earlier frames while the rest of the sequence was being read.
    check_files(root, src, &proofs, cancel)?;
    Ok(Verified {
        manifest,
        proofs: proofs.into(),
    })
}

#[derive(Clone, PartialEq)]
struct Target {
    root: PathBuf,
    key: Hash,
    src: Source,
}
impl Target {
    fn new(root: &Path, doc: &Document, index: usize) -> ResultOf<Self> {
        let shot = doc.cut.shots.get(index).ok_or(INVALID)?;
        let src = shot
            .source
            .as_ref()
            .filter(|s| s.frames.is_some())
            .ok_or(INVALID)?;
        src.validate()?;
        Ok(Self {
            root: root.into(),
            key: binding(doc, shot, src)?,
            src: src.clone(),
        })
    }

    fn verify(&self, last: Option<Verified>, cancel: &AtomicBool) -> Outcome {
        let Some(manifest) = load_manifest(&self.root, self.key)? else {
            if last.is_some() {
                return Err(INVALID.into());
            }
            return Ok(None);
        };
        if let Some(previous) = last
            && previous.manifest.stamp.png == manifest.stamp.png
            && previous.manifest.stamp.media == manifest.stamp.media
            && previous.manifest.count == manifest.count
        {
            check_files(&self.root, &self.src, &previous.proofs, cancel)?;
            return Ok(Some(Verified {
                manifest,
                proofs: previous.proofs,
            }));
        }
        scan(&self.root, &self.src, manifest, None, cancel).map(Some)
    }
}

struct Entry {
    target: Target,
    at: Instant,
    value: Outcome,
}
struct Job {
    target: Target,
    save: Option<(usize, u64)>,
    cancel: Arc<AtomicBool>,
    worker: JoinHandle<Outcome>,
}
#[derive(Default)]
pub(in crate::stage::story::renders) struct Scans {
    entries: VecDeque<Entry>,
    job: Option<Job>,
}
impl Drop for Scans {
    fn drop(&mut self) {
        self.cancel()
    }
}
impl Scans {
    pub(in crate::stage::story::renders) fn cancel(&mut self) {
        if let Some(job) = &self.job {
            job.cancel.store(true, Ordering::Relaxed)
        }
        self.entries.clear();
    }
    fn start(
        &mut self,
        target: Target,
        save: Option<(usize, u64)>,
        work: impl FnOnce(&Target, &AtomicBool) -> Outcome + Send + 'static,
    ) -> ResultOf<()> {
        if self.job.is_some() {
            return Err(BUSY.into());
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let data = target.clone();
        let worker = thread::Builder::new()
            .name("geonexis-sequence".into())
            .spawn(move || work(&data, &flag))
            .map_err(|_| INTERRUPTED)?;
        self.job = Some(Job {
            target,
            save,
            cancel,
            worker,
        });
        Ok(())
    }
    fn record(&mut self, target: Target, value: Outcome) {
        self.entries.retain(|e| e.target != target);
        self.entries.push_front(Entry {
            target,
            at: Instant::now(),
            value,
        });
        self.entries.truncate(crate::stage::story::MAX_SHOTS);
    }
    fn request(&mut self, target: Target) -> ResultOf<Option<Option<Verified>>> {
        if self
            .job
            .as_ref()
            .is_some_and(|j| j.save.is_some() && j.target == target)
        {
            return Ok(None);
        }
        let entry = self.entries.iter().find(|e| e.target == target);
        let value = entry.map(|e| e.value.clone()).transpose()?;
        if self.job.is_none() && entry.is_none_or(|e| e.at.elapsed() > Duration::from_secs(3)) {
            let last = value.clone().flatten();
            self.start(target, None, move |t, c| t.verify(last, c))?;
        }
        Ok(value)
    }
}

pub(super) enum State {
    Pending,
    Legacy,
    Verified([Option<Proof>; 2]),
}

impl Renders {
    pub(super) fn sequence_label(
        &self,
        root: &Path,
        doc: &Document,
        index: usize,
    ) -> ResultOf<String> {
        let target = Target::new(root, doc, index)?;
        let shot = &doc.cut.shots[index];
        let record = &self
            .sequences
            .entries
            .iter()
            .find(|entry| entry.target == target)
            .and_then(|e| e.value.as_ref().ok()?.as_ref())
            .ok_or(INVALID)?
            .manifest;
        let begin = numbered(&target.src.path)?.first + shot.trim;
        let end = begin
            .checked_add(shot.frames)
            .and_then(|n| n.checked_sub(1))
            .ok_or(OUTSIDE_SEQUENCE)?;
        let current = doc
            .pos
            .head
            .checked_sub(doc.cut.start(index))
            .filter(|&v| v < shot.frames)
            .map(|local| format!(" · image {} → PNG {}", doc.pos.head, begin + local))
            .unwrap_or_default();
        let treatment = record
            .stamp
            .media
            .map(|m| format!(" · {}", m.label()))
            .unwrap_or_default();
        Ok(format!(
            "Séquence complète · empreinte conforme · {} PNG · entrée {} · {begin} à {end}{current}{treatment}",
            record.count, record.trim
        ))
    }
    pub(in crate::stage::story) fn sequence_busy(&self) -> bool {
        self.sequences.job.is_some()
    }
    pub(super) fn sequence_state(
        &mut self,
        root: &Path,
        doc: &Document,
        index: usize,
        offset: u32,
    ) -> ResultOf<State> {
        let target = Target::new(root, doc, index)?;
        let Some(value) = self.sequences.request(target)? else {
            return Ok(State::Pending);
        };
        let Some(verified) = value else {
            return Ok(State::Legacy);
        };
        let record = &verified.manifest;
        self.checks.matches(&record.stamp, doc, index)?;
        if doc.cut.shots[index].trim != record.trim {
            return Err(format!("{STALE} · entrée de séquence"));
        }
        let at = offset as usize;
        let current = *verified.proofs.get(at).ok_or(OUTSIDE_SEQUENCE)?;
        Ok(State::Verified([
            Some(current),
            verified.proofs.get(at + 1).copied(),
        ]))
    }
}

impl Board {
    pub(in crate::stage::story) fn remember_sequence(
        &mut self,
        p: &Project,
        index: usize,
    ) -> ResultOf<()> {
        if self.pending || self.conflict || self.playing.is_some() {
            return Err("Arrête la lecture et enregistre le plan avant de mémoriser.".into());
        }
        let target = Target::new(&p.root, &self.doc, index)?;
        let shot = &self.doc.cut.shots[index];
        let aspect = shot.camera.view.aspect;
        let manifest = Manifest {
            stamp: Stamp {
                version: 1,
                binding: target.key,
                camera: camera(shot)?,
                animation: self.renders.checks.animation(&self.doc.cut.cast)?,
                start: self.doc.cut.start(index),
                frames: shot.frames,
                png: [0; 32],
                media: None,
            },
            trim: shot.trim,
            count: target.src.frames.ok_or(INVALID)?,
        };
        self.renders
            .sequences
            .start(target, Some((index, self.doc.revision)), move |t, c| {
                scan(&t.root, &t.src, manifest, Some(aspect), c).map(Some)
            })
    }

    fn publish_sequence(
        &mut self,
        p: &Project,
        target: &Target,
        index: usize,
        revision: u64,
        record: &Manifest,
    ) -> ResultOf<()> {
        if self.pending
            || self.conflict
            || self.playing.is_some()
            || self.doc.revision != revision
            || Target::new(&p.root, &self.doc, index)? != *target
            || self.doc.cut.shots[index].trim != record.trim
        {
            return Err("Le plan a changé pendant la vérification. Recommence.".into());
        }
        self.renders
            .checks
            .matches(&record.stamp, &self.doc, index)?;
        let _lock = p.lock_for_edit()?;
        p.state()?;
        let saved = Document::load(&p.root, &self.doc.scope)?;
        if saved.revision != revision
            || Target::new(&p.root, &saved, index)? != *target
            || saved.cut.shots[index].trim != record.trim
        {
            return Err("Plan modifié ailleurs. Recharge avant de mémoriser.".into());
        }
        self.renders.checks.matches(&record.stamp, &saved, index)?;
        load_manifest(&p.root, target.key)?;
        atomic(
            &p.root,
            &filename(target.key),
            &serde_json::to_vec(record).map_err(|_| INVALID)?,
        )
    }

    pub(in crate::stage) fn poll_sequence(&mut self, p: &Project, ctx: &egui::Context) {
        let Some(job) = self.renders.sequences.job.as_ref() else {
            return;
        };
        if !job.worker.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        let job = self.renders.sequences.job.take().unwrap();
        if job.cancel.load(Ordering::Relaxed) {
            return;
        }
        let mut result = job
            .worker
            .join()
            .unwrap_or_else(|_| Err(INTERRUPTED.into()));
        if let Some((index, revision)) = job.save {
            result = result.and_then(|v| {
                let verified = v.ok_or(INVALID)?;
                self.publish_sequence(p, &job.target, index, revision, &verified.manifest)?;
                Ok(Some(verified))
            });
            if let Err(e) = &result {
                self.error(e.clone());
                self.renders
                    .sequences
                    .entries
                    .retain(|e| e.target != job.target);
                return;
            }
            self.renders.clear();
        }
        self.renders.sequences.record(job.target, result);
        ctx.request_repaint();
    }
}
