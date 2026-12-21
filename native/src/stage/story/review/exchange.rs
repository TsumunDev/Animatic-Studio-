//! Stream the actual stage through a bounded pipe. The host only receives a new review.
use super::*;
use std::process::{Child, Stdio};
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Default)]
pub(in crate::stage::story) struct Exchange {
    job: Option<Job>,
    last: Option<(PathBuf, u64)>,
}

struct Job {
    start: u32,
    count: u32,
    sent: u32,
    revision: u64,
    folder: PathBuf,
    child: Option<Child>,
    errors: mpsc::Receiver<String>,
    tx: Option<SyncSender<Vec<u8>>>,
    capture: Option<gpu::Checked>,
    ready: Option<Vec<u8>>,
    waiting: Instant,
}

const FAILED: &str = "Transfert interrompu. Vérifie les logiciels installés, la place libre et les limites de la revue.";

fn scripts() -> R<PathBuf> {
    #[cfg(test)]
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../benchmarks");
    #[cfg(not(test))]
    let dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent()?.parent().map(|d| d.join("studio/exchange")))
        .ok_or(FAILED)?;
    let dir = crate::project::canonical(&dir)?;
    for (name, expected) in [
        (
            "exchange.py",
            include_bytes!("../../../../../benchmarks/exchange.py").as_slice(),
        ),
        (
            "check_sound.py",
            include_bytes!("../../../../../benchmarks/check_sound.py").as_slice(),
        ),
        (
            "check_review.py",
            include_bytes!("../../../../../benchmarks/check_review.py").as_slice(),
        ),
        (
            "check_plate.py",
            include_bytes!("../../../../../benchmarks/check_plate.py").as_slice(),
        ),
    ] {
        let path = dir.join(name);
        if crate::project::canonical(&path)? != path
            || fs::metadata(&path).map_err(|_| FAILED)?.len() != expected.len() as u64
            || fs::read(&path).map_err(|_| FAILED)? != expected
        {
            return Err("Les outils d’échange ne correspondent pas à cette installation.".into());
        }
    }
    Ok(dir)
}

impl Job {
    fn start(live: &Live, mode: &str) -> R<Self> {
        let doc = &live.board.doc;
        if mode != "effects" && doc.cut.total() > crate::stage::story::MAX_LEN {
            return Err("Export limité à 14 400 images. Réduis la durée de la séquence.".into());
        }
        let (start, count, shot) = match mode {
            "movie" | "film" | "scratch" => (0, doc.cut.total(), 0),
            "sound" | "stems" => (0, 0, 0),
            "effects" => {
                let (i, _) = doc.cut.locate(doc.pos.head).ok_or("Choisis un plan.")?;
                let s = &doc.cut.shots[i];
                if s.frames > 600 {
                    return Err("EffectCraft · limite de 600 images par composition.".into());
                }
                (doc.cut.start(i), s.frames, s.id)
            }
            _ => return Err(FAILED.into()),
        };
        doc.cut.validate()?;
        let score = if matches!(mode, "scratch" | "stems") {
            let mut cues = vec![];
            let mut cursor = 0;
            for shot in &doc.cut.shots {
                if let Some(take) = &shot.card.accepted {
                    take.verify(&live.project.root)?;
                }
                for cue in &shot.cues {
                    if live.board.audible(cue.track as usize) {
                        cues.push((cue.absolute(cursor), cue.track, cue.file.clone()));
                    }
                }
                cursor += shot.frames;
            }
            if cues.is_empty() {
                return Err("Ajoute un son témoin et vérifie que sa piste est audible.".into());
            }
            Some(audio::mix::Score {
                root: live.project.root.clone(),
                gain: live.board.mix.gain,
                cues,
                frames: doc.cut.total(),
            })
        } else {
            None
        };
        let python = live
            .project
            .tools
            .python
            .as_deref()
            .ok_or("Python indisponible.")?;
        let scripts = scripts()?;
        let review = publish(&live.project, doc, vec![])?;
        let hash = format!("{:x}", Sha256::digest(report(doc, vec![])?.decisions));
        let at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| FAILED)?
            .as_nanos();
        let name = format!("{mode}-{at}");
        let mut child = crate::backend::quiet_command(python);
        child
            .current_dir(&scripts)
            .args(["-I", "-S", "-B"])
            .arg(scripts.join("exchange.py"))
            .arg(mode)
            .arg(&review)
            .arg(&name)
            .arg(hash)
            .arg(shot.to_string())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .stdin(Stdio::piped());
        let mut child = child
            .spawn()
            .map_err(|_| "Impossible de démarrer le transfert.")?;
        let mut pipe = child.stdin.take().ok_or(FAILED)?;
        let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(2);
        let (error, errors) = mpsc::channel();
        let writer = std::thread::Builder::new()
            .name("review-stream".into())
            .spawn(move || {
                if let Some(score) = score
                    && let Err(e) = score.write(&mut pipe)
                {
                    let _ = error.send(e);
                    return;
                }
                for png in rx {
                    if pipe
                        .write_all(&(png.len() as u32).to_le_bytes())
                        .and_then(|_| pipe.write_all(&png))
                        .is_err()
                    {
                        break;
                    }
                }
            });
        if writer.is_err() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(FAILED.into());
        }
        Ok(Self {
            start,
            count,
            sent: 0,
            revision: doc.revision,
            folder: review.join(name),
            child: Some(child),
            errors,
            tx: (count > 0).then_some(tx),
            capture: None,
            ready: None,
            waiting: Instant::now(),
        })
    }
    fn advance(&mut self, live: &mut Live, ctx: &egui::Context) -> R<bool> {
        if let Ok(reason) = self.errors.try_recv() {
            return Err(reason);
        }
        if let Some(exit) = self
            .child
            .as_mut()
            .ok_or(FAILED)?
            .try_wait()
            .map_err(|_| FAILED)?
        {
            if exit.success()
                && self.sent == self.count
                && self.folder.join("livraison.json").is_file()
                && crate::project::canonical(&self.folder)? == self.folder
            {
                return Ok(true);
            }
            return Err(FAILED.into());
        }
        if self.waiting.elapsed() > Duration::from_secs(300) {
            return Err("Délai de transfert dépassé.".into());
        }
        let doc = &live.board.doc;
        if doc.revision != self.revision
            || live.board.pending
            || live.brush.busy()
            || live.brush.compare
            || live.board.playing.is_some()
        {
            return Err("La scène a changé. Relance le transfert.".into());
        }
        if self.sent == self.count {
            return Ok(false);
        }
        if let Some(capture) = &mut self.capture
            && let Some(data) = capture.poll(ctx, &live.scene)?
        {
            self.ready = Some(gpu::Capture::encode(capture.size, data).ok_or(FAILED)?);
            self.capture = None;
        }
        if let Some(png) = self.ready.take() {
            match self.tx.as_ref().ok_or(FAILED)?.try_send(png) {
                Ok(()) => {
                    self.sent += 1;
                    self.waiting = Instant::now();
                }
                Err(TrySendError::Full(png)) => {
                    self.ready = Some(png);
                    return Ok(false);
                }
                Err(_) => return Err(FAILED.into()),
            }
        }
        if self.sent == self.count {
            self.tx = None;
        } else if self.capture.is_none() {
            let frame = self.start + self.sent;
            self.capture = Some(live.delivery_frame(ctx, frame)?);
        }
        Ok(false)
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(mut child) = self.child.take()
            && !matches!(child.try_wait(), Ok(Some(_)))
        {
            // Closing the pipe lets the worker discard temporary media on cancellation.
            std::thread::spawn(move || {
                for _ in 0..50 {
                    if matches!(child.try_wait(), Ok(Some(_))) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                let _ = child.kill();
                let _ = child.wait();
            });
        }
    }
}

impl Live {
    pub(in crate::stage) fn exchange_busy(&self) -> bool {
        self.board.exchange.job.is_some()
    }
    pub(in crate::stage::story) fn exchange_menu(&mut self, ui: &mut Ui) {
        ui.separator();
        let idle = !self.board.doc.cut.shots.is_empty()
            && !self.brush.busy()
            && !self.brush.compare
            && self.transfer.is_none();
        for (mode, title, help) in [
            (
                "movie",
                "Animatique MP4",
                "Vidéo muette du plateau à 24 i/s. Nécessite FFmpeg et ffprobe.",
            ),
            (
                "scratch",
                "MP4 avec sons témoins",
                "Mixage vidéo et pistes WAV à 48 kHz. Pistes coupées exclues. Un repère sans fichier donne un clic. Fin au dernier plan.",
            ),
            (
                "film",
                "FilmCraft · montage animé",
                "Un clip par plan, un projet vérifié et la vidéo complète.",
            ),
            (
                "sound",
                "SoundCraft · repères",
                "Plages et repères à 48 kHz. Trois pistes vides, sans mixage.",
            ),
            (
                "stems",
                "SoundCraft · pistes WAV",
                "Session avec repères et trois pistes à 48 kHz. Les pistes coupées restent silencieuses.",
            ),
            (
                "effects",
                "EffectCraft · plan courant",
                "Composition du plan sous le curseur. Vérifie chaque PNG et les deux extrémités.",
            ),
        ] {
            if ui
                .add_enabled(idle, Button::new(title))
                .on_hover_text(help)
                .clicked()
            {
                self.board.pause();
                if self.board.flush(&self.project) {
                    match Job::start(self, mode) {
                        Ok(job) => self.board.exchange.job = Some(job),
                        Err(e) => self.board.error(e),
                    }
                }
                ui.close();
                return;
            }
        }
        ui.weak("Contrôle Java sur chaque image · rendus liés exclus");
        if let Some((folder, rev)) = &self.board.exchange.last {
            let folder = folder.clone();
            let caption = if self.board.pending || *rev != self.board.doc.revision {
                "Voir le transfert précédent"
            } else {
                "Voir le transfert"
            };
            if ui.button(caption).clicked() {
                let explorer = std::env::var_os("SystemRoot")
                    .map(PathBuf::from)
                    .map(|p| p.join("explorer.exe"));
                if !crate::project::canonical(&folder).is_ok_and(|p| p == folder)
                    || !explorer.is_some_and(|p| {
                        p.is_absolute() && std::process::Command::new(p).arg(folder).spawn().is_ok()
                    })
                {
                    self.board
                        .error("Dossier de transfert indisponible.".into());
                }
            }
        }
    }

    pub(in crate::stage) fn exchange_progress(&mut self, ui: &mut Ui) -> bool {
        let Some(mut job) = self.board.exchange.job.take() else {
            return false;
        };
        let ctx = ui.ctx();
        let finishing = job.sent == job.count;
        let cancel = egui::Modal::new(egui::Id::unique("review-exchange")).show(ctx, |ui| {
            ui.set_min_width(295.);
            if finishing {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.strong("Vérification de la nouvelle copie…");
                });
                false
            } else {
                ui.heading("Transfert du plateau");
                ui.add(
                    egui::ProgressBar::new(job.sent as f32 / job.count as f32)
                        .text(format!("{} / {} images", job.sent, job.count)),
                );
                ui.button("Annuler le transfert").clicked()
            }
        });
        if cancel.inner || (!finishing && cancel.should_close()) {
            self.board.notice = "Transfert annulé.".into();
        } else {
            match job.advance(self, ctx) {
                Ok(false) => {
                    self.board.exchange.job = Some(job);
                    ctx.request_repaint_after(Duration::from_millis(if finishing {
                        70
                    } else {
                        5
                    }));
                    return true;
                }
                Ok(true) => {
                    if job.count > 0 {
                        self.board.delivery_issue = None;
                    }
                    let current = Document::load(&self.project.root, &self.board.doc.scope)
                        .is_ok_and(|d| d.revision == job.revision && d.cut == self.board.doc.cut);
                    self.board.notice = if current {
                        "Copie vérifiée · Revue → Voir le transfert".into()
                    } else {
                        "Copie vérifiée d’une version antérieure. Le montage a changé sur disque."
                            .into()
                    };
                    self.board.review = Some(job.folder.clone());
                    self.board.exchange.last = Some((job.folder.clone(), job.revision));
                }
                Err(e) if job.sent < job.count => self.delivery_error(job.start + job.sent, e),
                Err(e) => self.board.error(e),
            }
        }
        self.stage_frame();
        ctx.request_repaint();
        true
    }
}
