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
        view.validate()?;
        let size = if view.aspect >= 1. {
            [640, (640. / view.aspect).round() as u32]
        } else {
            [(640. * view.aspect).round() as u32, 640]
        };
        let (buffer, result) = stills::readback(&mut self.render, ctx, view, size);
        Ok(Capture {
            device: self.render.state.device.clone(),
            started: Instant::now(),
            buffer,
            result,
            size,
        })
    }
}
