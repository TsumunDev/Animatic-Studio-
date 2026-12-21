//! One fresh GPU readback per shot. No storyboard cache, linked media or host connection.
use super::*;

pub(super) struct Plate {
    pub file: String,
    pub size: [u32; 2],
    pub light: gpu::Light,
    pub shadow: u8,
    pub missing: usize,
    pub fallbacks: usize,
    pub png: Vec<u8>,
}

pub(in crate::stage::story) struct Batch {
    pub(super) sheet: Option<bool>,
    revision: u64,
    plates: Vec<Plate>,
    capture: Option<gpu::Capture>,
}

impl Batch {
    pub(super) fn new(revision: u64) -> Self {
        Self {
            revision,
            sheet: None,
            plates: Vec::new(),
            capture: None,
        }
    }

    fn step(&mut self, live: &mut Live, ctx: &egui::Context) -> R<Option<PathBuf>> {
        let doc = &live.board.doc;
        if doc.revision != self.revision
            || live.board.pending
            || live.brush.busy()
            || live.brush.compare
            || live.board.playing.is_some()
        {
            return Err("Le plateau a changé. Relance la revue.".into());
        }
        let cut = &doc.cut;
        let i = self.plates.len();
        let shot = cut.shots.get(i).ok_or("Plan indisponible.")?;
        let local = if self.sheet.is_some() {
            shot.poster()
        } else {
            0
        };
        let frame = cut.start(i) + local;
        if let Some(capture) = &self.capture {
            if let Some(pixels) = capture.poll(ctx)? {
                let size = capture.size;
                let png = gpu::Capture::encode(size, pixels).ok_or("Encodage PNG impossible.")?;
                if png.len() > 2 << 20
                    || self.plates.iter().map(|p| p.png.len()).sum::<usize>() + png.len() > 96 << 20
                {
                    return Err("Images trop volumineuses. Crée la revue sans images.".into());
                }
                self.plates.push(Plate {
                    file: format!(
                        "P{:02}-f{frame}-cam{}-r{}.png",
                        shot.id, shot.camera.id, shot.camera.revision
                    ),
                    size,
                    light: live.light,
                    shadow: live.cast_shadow,
                    missing: live.missing,
                    fallbacks: live.brush.source.atlas.fallback,
                    png,
                });
                self.capture = None;
                if self.plates.len() == cut.shots.len() {
                    if let Some(notes) = self.sheet {
                        return super::board::publish_sheet(
                            &live.project,
                            doc,
                            &self.plates,
                            notes,
                        )
                        .map(Some);
                    }
                    return publish(&live.project, doc, std::mem::take(&mut self.plates)).map(Some);
                }
            }
        } else {
            cut.cast.draw(&mut live.scene, live.floor.origin, frame);
            self.capture = Some(live.scene.capture(ctx, cut.shot_view(i, local))?);
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(12));
        Ok(None)
    }
}

impl Live {
    pub(in crate::stage) fn review_progress(&mut self, ui: &mut Ui) -> bool {
        let Some(mut job) = self.board.batch.take() else {
            return false;
        };
        let ctx = ui.ctx();
        let cancel = egui::Modal::new(egui::Id::unique("review-plates")).show(ctx, |ui| {
            ui.heading("Revue du plateau");
            let total = self.board.doc.cut.shots.len().max(1);
            ui.add(
                egui::ProgressBar::new(job.plates.len() as f32 / total as f32)
                    .text(format!("Plan {} / {total}", job.plates.len() + 1)),
            );
            ui.button("Annuler la revue").clicked()
        });
        if !cancel.inner && !cancel.should_close() {
            match job.step(self, ctx) {
                Ok(None) => {
                    self.board.batch = Some(job);
                    return true;
                }
                Ok(Some(dir)) => {
                    self.board.notice = format!(
                        "Revue créée · {}",
                        dir.file_name().unwrap_or_default().to_string_lossy()
                    );
                    self.board.review = Some(dir);
                }
                Err(e) => self.board.error(e),
            }
        }
        self.stage_frame();
        ctx.request_repaint();
        true
    }
}
