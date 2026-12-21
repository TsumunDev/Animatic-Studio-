//! A bounded readback from the same renderer as the live viewports.
use super::{R, Scene, View, egui, stills, w};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

pub(in crate::stage) struct Capture {
    device: w::Device,
    started: Instant,
    buffer: w::Buffer,
    result: mpsc::Receiver<bool>,
    pub size: [u32; 2],
}

impl Capture {
    pub(in crate::stage) fn encode([w, h]: [u32; 2], pixels: Vec<u8>) -> Option<Vec<u8>> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, w, h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_compression(png::Compression::Fast);
        encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&pixels).ok()?;
        writer.finish().ok()?;
        Some(bytes)
    }

    pub fn poll(&self, ctx: &egui::Context) -> Result<Option<Vec<u8>>, String> {
        if self.device.poll(w::PollType::Poll).is_err()
            || self.started.elapsed() > Duration::from_secs(8)
        {
            return Err("Lecture GPU interrompue. Relance le partage de l’image.".into());
        }
        match self.result.try_recv() {
            Ok(true) => stills::unpack(self.size, &self.buffer)
                .map(Some)
                .ok_or_else(|| "Lecture GPU impossible.".into()),
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(16));
                Ok(None)
            }
            _ => Err("Capture GPU impossible.".into()),
        }
    }
}

impl Scene {
    pub(in crate::stage) fn capture(&mut self, ctx: &egui::Context, view: View) -> R<Capture> {
        self.read_frame(ctx, view, false)
    }
    fn read_frame(&mut self, ctx: &egui::Context, view: View, identify: bool) -> R<Capture> {
        view.validate()?;
        let size = if view.aspect >= 1. {
            [640, (640. / view.aspect).round() as u32]
        } else {
            [(640. * view.aspect).round() as u32, 640]
        };
        let (buffer, result) = stills::readback(&mut self.render, ctx, view, size, identify);
        Ok(Capture {
            device: self.render.state.device.clone(),
            started: Instant::now(),
            buffer,
            result,
            size,
        })
    }
}

/// Read both passes before another frame can replace the dynamic buffers.
pub(in crate::stage) struct Checked {
    pub size: [u32; 2],
    ids: Option<Capture>,
    color: Capture,
}
impl Checked {
    pub(in crate::stage) fn poll(
        &mut self,
        ctx: &egui::Context,
        scene: &Scene,
    ) -> R<Option<Vec<u8>>> {
        if let Some(ids) = &self.ids {
            let Some(data) = ids.poll(ctx)? else {
                return Ok(None);
            };
            scene.check_visible(&data)?;
            self.ids = None;
        }
        self.color.poll(ctx)
    }
}

impl Scene {
    pub(in crate::stage) fn checked(&mut self, ctx: &egui::Context, view: View) -> R<Checked> {
        if self.actors.last().map_or(0, |v| v.0) != self.render.dynamic.vertices().len() {
            return Err("Géométrie des acteurs incomplète".into());
        }
        let ids = self.read_frame(ctx, view, true)?;
        let color = self.capture(ctx, view)?;
        Ok(Checked {
            size: color.size,
            ids: Some(ids),
            color,
        })
    }

    fn check_visible(&self, data: &[u8]) -> R<()> {
        let mut previous = 0;
        for pixel in data.as_chunks::<4>().0 {
            let id = usize::from(pixel[0])
                | (usize::from(pixel[1]) << 8)
                | (usize::from(pixel[2]) << 16);
            if id == 0 || id == previous {
                continue;
            }
            previous = id;
            if id < 1 << 23 {
                self.quality.check(id - 1)?;
            } else {
                let v = (id - (1 << 23)) * 3;
                let i = self.actors.partition_point(|a| a.0 <= v);
                let (_, name, proxy) = self.actors.get(i).ok_or("Acteur non identifié")?;
                if *proxy
                    || self
                        .render
                        .dynamic
                        .vertices()
                        .get(v)
                        .is_none_or(|p| p.rect[2] == 0)
                {
                    return Err(format!("{name} · modèle simplifié ou texture absente"));
                }
            }
        }
        Ok(())
    }
}
