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
    pub(in crate::stage) fn encode([w, h]: [u32; 2], pixels: impl AsRef<[u8]>) -> Option<Vec<u8>> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, w, h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_compression(png::Compression::Fast);
        encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(pixels.as_ref()).ok()?;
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
    pub(in crate::stage) fn capture_board(
        &self,
        ctx: &egui::Context,
        composition: &egui::Context,
        output: egui::FullOutput,
        size: [u32; 2],
    ) -> R<Capture> {
        use eframe::egui_wgpu::{Renderer, RendererOptions, ScreenDescriptor};
        let state = &self.render.state;
        let device = &state.device;
        let cap = device.limits().max_texture_dimension_2d;
        if size.iter().any(|&v| v == 0 || v > cap)
            || u64::from(size[0]) * u64::from(size[1]) > 12_000_000
        {
            output.drop_without_applying_deltas();
            return Err("Planche trop grande. Choisis moins de vignettes.".into());
        }
        let format = w::TextureFormat::Rgba8Unorm;
        let texture = device.create_texture(&w::TextureDescriptor {
            label: Some("Storyboard board"),
            size: w::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: w::TextureDimension::D2,
            format,
            usage: w::TextureUsages::RENDER_ATTACHMENT | w::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let mut renderer = Renderer::new(device, format, RendererOptions::PREDICTABLE);
        let screen = ScreenDescriptor {
            size_in_pixels: size,
            pixels_per_point: output.pixels_per_point,
        };
        let primitives = composition.tessellate(output.shapes, output.pixels_per_point);
        for (id, delta) in &output.textures_delta.set {
            for image in delta {
                renderer.update_texture(device, &state.queue, *id, image);
            }
        }
        let mut encoder = device.create_command_encoder(&Default::default());
        let commands =
            renderer.update_buffers(device, &state.queue, &mut encoder, &primitives, &screen);
        state.queue.submit(commands);
        let view = texture.create_view(&Default::default());
        {
            let pass = encoder.begin_render_pass(&w::RenderPassDescriptor {
                label: Some("Storyboard board"),
                color_attachments: &[Some(w::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: w::Operations {
                        load: w::LoadOp::Clear(w::Color::BLACK),
                        store: w::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            renderer.render(&mut pass.forget_lifetime(), &primitives, &screen);
        }
        let (buffer, result) = stills::read_texture(state, ctx, &texture, size, encoder);
        Ok(Capture {
            device: device.clone(),
            started: Instant::now(),
            buffer,
            result,
            size,
        })
    }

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
