use super::*;
use serde_json::Value;
use std::sync::Arc;

pub(super) struct Rendered {
    pub plan: Plan,
    pub local: Frame,
    pub bytes: Arc<Vec<u8>>,
    pub iso: bool,
    pub meta: Value,
    pub changed: bool,
}
pub(super) struct Preview {
    pub data: Rendered,
    pub texture: egui::TextureHandle,
}
impl Preview {
    pub fn load(ctx: &egui::Context, data: Rendered) -> R<Self> {
        let mut dec = png::Decoder::new(std::io::Cursor::new(data.bytes.as_slice()))
            .read_info()
            .map_err(|_| "PNG illisible.")?;
        let mut pixels = vec![
            0;
            dec.output_buffer_size()
                .filter(|n| *n <= 5_000_000)
                .ok_or("Image trop grande.")?
        ];
        let i = dec
            .next_frame(&mut pixels)
            .map_err(|_| "Aperçu incomplet.")?;
        let image = egui::ColorImage::from_rgb(
            [i.width as usize, i.height as usize],
            &pixels[..i.buffer_size()],
        );
        let texture = ctx.load_texture("scout", image, egui::TextureOptions::NEAREST);
        Ok(Self { data, texture })
    }
}
impl Desk {
    pub(super) fn render(&mut self, app: &Studio, publish: bool) -> R<()> {
        let local = self.frame(app)?;
        let p = self.project.clone().ok_or("Projet absent.")?;
        if p.region(&local.dimension)?
            != crate::project::canonical(app.world.as_deref().ok_or("Monde absent.")?)?
        {
            return Err("Dimension hors projet.".into());
        }
        let iso = self.iso;
        let revision = self.revision;
        let prior = self.state.draft.clone();
        // Reopening a sparse connector preset does not expand it or bump its revision.
        let unchanged = self
            .preview
            .as_ref()
            .is_some_and(|pre| pre.data.local == local && pre.data.plan.revision == revision);
        let frame = if publish && !unchanged {
            local.clone()
        } else {
            prior.ok_or("Brouillon absent.")?
        };
        let rev = if publish {
            p.draft(revision, frame.clone())?.revision
        } else {
            revision
        };
        self.observed = Some(local.clone());
        self.pending_edit = false;
        self.revision = rev;
        self.note("Calcul du plan…");
        self.preview = None;
        self.worker = Some(thread::spawn(move || {
            let plan = p.plan(rev, frame)?;
            let (bytes, meta) = p.preview(&plan.frame, iso)?;
            let state = p.state()?;
            let changed = state
                .locations
                .iter()
                .rev()
                .find(|s| {
                    s.frame.dimension == plan.frame.dimension
                        && s.frame.bounds() == plan.frame.bounds()
                        && s.frame.slate == plan.frame.slate
                })
                .is_some_and(|s| {
                    s.source != plan.source || s.client != plan.client || s.packs != plan.packs
                });
            Ok(ResultData::Preview(Box::new(Rendered {
                plan,
                local,
                bytes: Arc::new(bytes),
                iso,
                meta,
                changed,
            })))
        }));
        Ok(())
    }
    pub(super) fn save(&mut self, app: &Studio, export: bool) -> R<()> {
        let mut p = self.project.clone().ok_or("Projet absent.")?;
        p.tools = app.tools.clone().ok_or("Vérifie les outils.")?;
        let r = &self.preview.as_ref().ok_or("Prépare le plan.")?.data;
        if r.local != self.frame(app)? || self.iso != r.iso {
            return Err("Recalcule le plan.".into());
        }
        let plan = r.plan.clone();
        let bytes = r.bytes.clone();
        self.note("Vérification des sources…");
        self.worker = Some(thread::spawn(move || {
            if p.inputs_changed(&plan)? {
                return Err("Sources modifiées. Recalcule le plan.".into());
            }
            p.save(&plan, &bytes)?;
            let job = if export {
                Some(Box::new(Job::start(p, plan)?))
            } else {
                None
            };
            Ok(ResultData::Saved(job))
        }));
        Ok(())
    }
    pub(super) fn capture(&mut self, ctx: &egui::Context) {
        if self.capture.is_none() || self.preview.is_none() {
            return;
        }
        if self.capture_at.get_or_insert_with(Instant::now).elapsed() < Duration::from_secs(3) {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        let path = self.capture.take().unwrap();
        let exit = ctx.clone();
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
            egui::ScreenshotCallback::new(move |im| {
                if let Ok(file) = std::fs::File::create_new(path) {
                    let [w, h] = im.resolution();
                    let mut enc = png::Encoder::new(file, w as u32, h as u32);
                    enc.set_color(png::ColorType::Rgb);
                    if let Ok(mut writer) = enc.write_header() {
                        let rgb = im
                            .pixels()
                            .iter()
                            .flat_map(|p| [p.r(), p.g(), p.b()])
                            .collect::<Vec<_>>();
                        let _ = writer.write_image_data(&rgb);
                    }
                }
                exit.send_viewport_cmd(egui::ViewportCommand::Close);
            }),
        ));
    }
}
