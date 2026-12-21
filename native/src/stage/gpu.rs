//! The plateau and storyboard share indexed terrain and dynamic triangle buffers.
mod atlas;
mod capture;
mod dynamic;
mod stills;
mod sunlight;
#[cfg(test)]
pub(super) mod test_support;

pub(super) use capture::{Capture, Checked};

pub(super) const DEFAULT_CAST_SHADOW: u8 = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Light {
    #[default]
    Day,
    Night,
    Silhouette,
    NewWorld,
    Dawn,
}
impl Light {
    pub fn label(self) -> &'static str {
        match self {
            Self::Day => "Jour",
            Self::Night => "Nuit",
            Self::Silhouette => "Silhouettes",
            Self::NewWorld => "New World",
            Self::Dawn => "Aube",
        }
    }

    pub(super) fn uses_sun(self) -> bool {
        matches!(self, Self::NewWorld | Self::Dawn)
    }
}

use super::{
    cameras::View,
    motion::basis,
    terrain::{Mesh, Vertex},
};
use crate::project::R;
use dynamic::{ContentKey, Dynamic};
use eframe::{
    egui,
    egui_wgpu::RenderState,
    wgpu::{self as w, util::DeviceExt},
};
use std::path::Path;
use stills::Stills;

const COLOR: w::TextureFormat = w::TextureFormat::Rgba8Unorm;
const DEPTH: w::TextureFormat = w::TextureFormat::Depth32Float;

struct Target {
    size: [u32; 2],
    surface: Surface,
    texture: egui::TextureId,
    last: Option<(View, DrawKey)>,
}

#[derive(Clone, Copy, PartialEq)]
struct DrawKey {
    tick: u32,
    dynamic: Option<(ContentKey, [u8; 32])>,
    light: Light,
    cast_shadow: u8,
}

struct Surface {
    color: w::Texture,
    view: w::TextureView,
    depth: w::TextureView,
    uniform: w::Buffer,
    bind: w::BindGroup,
}
impl Surface {
    fn new(
        s: &RenderState,
        size: [u32; 2],
        layout: &w::BindGroupLayout,
        usages: w::TextureUsages,
    ) -> Self {
        let d = &s.device;
        let image = |format, usage| {
            d.create_texture(&w::TextureDescriptor {
                label: Some("Stage viewport"),
                size: w::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: w::TextureDimension::D2,
                format,
                usage: w::TextureUsages::RENDER_ATTACHMENT | usage,
                view_formats: &[],
            })
        };
        let color = image(COLOR, usages);
        let view = color.create_view(&Default::default());
        let depth = image(DEPTH, w::TextureUsages::empty()).create_view(&Default::default());
        let uniform = d.create_buffer(&w::BufferDescriptor {
            label: Some("Camera"),
            size: 128,
            usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = d.create_bind_group(&w::BindGroupDescriptor {
            label: Some("Camera transform"),
            layout,
            entries: &[w::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        Self {
            color,
            view,
            depth,
            uniform,
            bind,
        }
    }
}

impl Target {
    fn new(s: &RenderState, size: [u32; 2], layout: &w::BindGroupLayout) -> Self {
        let surface = Surface::new(s, size, layout, w::TextureUsages::TEXTURE_BINDING);
        let texture = s.renderer.write().register_native_texture(
            &s.device,
            &surface.view,
            w::FilterMode::Linear,
        );
        Self {
            size,
            surface,
            texture,
            last: None,
        }
    }
}

pub(super) struct Scene {
    render: TerrainRender,
    quality: super::terrain::quality::Faces,
    pub(super) actors: Vec<(usize, String, bool)>,
    targets: [Option<Target>; 6],
    stills: Stills,
}

struct TerrainRender {
    tick: u32,
    light: Light,
    cast_shadow: u8,
    state: RenderState,
    vertices: w::Buffer,
    indices: w::Buffer,
    dynamic: Dynamic,
    sheet: atlas::Sheet,
    atlas: std::sync::Arc<super::textures::Atlas>,
    count: u32,
    origin: [i32; 3],
    layout: w::BindGroupLayout,
    land: w::RenderPipeline,
    sky: w::RenderPipeline,
    sun: sunlight::Sunlight,
}
impl Drop for Scene {
    fn drop(&mut self) {
        let mut r = self.render.state.renderer.write();
        for t in self.targets.iter().flatten() {
            r.free_texture(&t.texture)
        }
    }
}
impl TerrainRender {
    fn upload(s: RenderState, mesh: &Mesh, origin: [i32; 3]) -> R<Self> {
        let d = &s.device;
        let buffer = |contents: &[u8], usage| -> R<w::Buffer> {
            if contents.is_empty() || contents.len() as u64 > d.limits().max_buffer_size {
                return Err("Maillage vide ou trop grand pour la carte graphique.".into());
            }
            Ok(d.create_buffer_init(&w::util::BufferInitDescriptor {
                label: Some("Anvil"),
                contents,
                usage,
            }))
        };
        let vertices = buffer(
            bytemuck::cast_slice(&mesh.vertices),
            w::BufferUsages::VERTEX,
        )?;
        let indices = buffer(bytemuck::cast_slice(&mesh.indices), w::BufferUsages::INDEX)?;
        let module = d.create_shader_module(w::ShaderModuleDescriptor {
            label: Some("Animatic Studio Stage"),
            source: w::ShaderSource::Wgsl(include_str!("terrain.wgsl").into()),
        });
        let layout = d.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
            label: Some("Camera"),
            entries: &[w::BindGroupLayoutEntry {
                binding: 0,
                visibility: w::ShaderStages::VERTEX_FRAGMENT,
                ty: w::BindingType::Buffer {
                    ty: w::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        if d.limits().max_texture_dimension_2d < 4096 {
            return Err("Textures 4096 indisponibles sur ce GPU.".into());
        }
        let (sheet, texture_layout) = atlas::Sheet::new(&s, &mesh.atlas);
        let shadow_layout = d.create_pipeline_layout(&w::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout), Some(&texture_layout)],
            immediate_size: 0,
        });
        let attrs = w::vertex_attr_array![0=>Float32x3,1=>Unorm8x4,2=>Float32x2,3=>Uint16x4];
        let buffers = [Some(w::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: w::VertexStepMode::Vertex,
            attributes: &attrs,
        })];
        let pipeline = |layout: &w::PipelineLayout, vertex, fragment, depth_only: bool| {
            let terrain = vertex != "backdrop";
            let color = [Some(w::ColorTargetState {
                format: COLOR,
                blend: None,
                write_mask: w::ColorWrites::ALL,
            })];
            d.create_render_pipeline(&w::RenderPipelineDescriptor {
                label: Some("Plateau"),
                layout: Some(layout),
                vertex: w::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    buffers: if terrain { &buffers } else { &[] },
                    compilation_options: Default::default(),
                },
                primitive: w::PrimitiveState::default(),
                depth_stencil: Some(w::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(terrain),
                    depth_compare: Some(if terrain {
                        w::CompareFunction::Greater
                    } else {
                        w::CompareFunction::Always
                    }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(w::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    targets: if depth_only { &[] } else { &color },
                    compilation_options: Default::default(),
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let sun = sunlight::Sunlight::new(
            d,
            mesh,
            pipeline(&shadow_layout, "sun_vertex", "sun_mask", true),
        );
        let scene_layout = d.create_pipeline_layout(&w::PipelineLayoutDescriptor {
            label: Some("Plateau"),
            bind_group_layouts: &[Some(&layout), Some(&texture_layout), Some(&sun.layout)],
            immediate_size: 0,
        });
        let land = pipeline(&scene_layout, "solid", "shade", false);
        let sky = pipeline(&scene_layout, "backdrop", "sky", false);
        Ok(Self {
            state: s,
            vertices,
            indices,
            tick: 0,
            light: Light::Day,
            cast_shadow: DEFAULT_CAST_SHADOW,
            dynamic: Dynamic::default(),
            sheet,
            atlas: mesh.atlas.clone(),
            count: mesh.indices.len() as u32,
            origin,
            land,
            sky,
            sun,
            layout,
        })
    }

    fn draw_key(&self) -> DrawKey {
        let dynamic = self.dynamic.key().map(|key| (key, self.sheet.signature));
        DrawKey {
            tick: self.tick,
            dynamic,
            light: self.light,
            cast_shadow: if self.light.uses_sun() && dynamic.is_some() {
                self.cast_shadow
            } else {
                0
            },
        }
    }

    fn draw(&mut self, encoder: &mut w::CommandEncoder, t: &Surface, camera: View, identify: bool) {
        let s = &self.state;
        self.dynamic.upload(s);
        let [r, u, f] = basis(camera);
        let [x, y, z] = self.origin;
        let eye = [
            (camera.eye[0] - x as f64) as f32,
            (camera.eye[1] - y as f64) as f32,
            (camera.eye[2] - z as f64) as f32,
        ];
        let height = if camera.ortho {
            camera.scale / 2.
        } else {
            (camera.fov.to_radians() / 2.).tan()
        };
        let transform = [
            eye[0],
            eye[1],
            eye[2],
            f32::from(camera.ortho),
            r[0],
            r[1],
            r[2],
            1. / (height * camera.aspect),
            u[0],
            u[1],
            u[2],
            1. / height,
            f[0],
            f[1],
            f[2],
            if identify {
                -1.
            } else {
                self.light as u8 as f32
            },
        ];
        s.queue
            .write_buffer(&t.uniform, 0, bytemuck::cast_slice(&transform));
        if self.light.uses_sun() {
            self.sunlight(encoder, t);
        }
        let mut pass = encoder.begin_render_pass(&w::RenderPassDescriptor {
            label: Some("Stage"),
            color_attachments: &[Some(w::RenderPassColorAttachment {
                view: &t.view,
                depth_slice: None,
                resolve_target: None,
                ops: w::Operations {
                    load: w::LoadOp::Clear(w::Color::BLACK),
                    store: w::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(w::RenderPassDepthStencilAttachment {
                view: &t.depth,
                depth_ops: Some(w::Operations {
                    load: w::LoadOp::Clear(0.),
                    store: w::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.sky);
        pass.set_bind_group(0, &t.bind, &[]);
        pass.set_bind_group(1, &self.sheet.bind, &[]);
        pass.set_bind_group(2, &self.sun.bind, &[]);
        pass.draw(0..3, 0..1);
        pass.set_pipeline(&self.land);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), w::IndexFormat::Uint32);
        pass.draw_indexed(0..self.count, 0, 0..1);
        self.dynamic.draw(&mut pass);
    }
}

impl Scene {
    pub(super) fn animate_tiles(&mut self, frame: u32) {
        let render = &mut self.render;
        if render.atlas.cycles.is_empty() {
            return;
        }
        let tick = frame.saturating_mul(20) / super::story::FPS;
        if tick == render.tick {
            return;
        }
        for (name, cycle) in &render.atlas.cycles {
            render.sheet.write(
                &render.state,
                render.atlas.images[name].rect,
                &cycle.sample(tick),
            );
        }
        render.tick = tick;
    }
    pub fn set_light(&mut self, light: Light) {
        self.render.light = light;
    }

    pub(super) fn set_cast_shadow(&mut self, percent: u8) {
        self.render.cast_shadow = percent.min(100);
    }
    pub fn upload(s: RenderState, mesh: &Mesh, origin: [i32; 3]) -> R<Self> {
        Ok(Self {
            render: TerrainRender::upload(s, mesh, origin)?,
            quality: mesh.quality.clone(),
            actors: vec![],
            targets: std::array::from_fn(|_| None),
            stills: Stills::new(mesh, origin),
        })
    }

    pub fn atlas(&self) -> &super::textures::Atlas {
        &self.render.atlas
    }
    pub fn image(&mut self, w: u32, h: u32, rgba: &[u8]) -> super::textures::Rect {
        self.render
            .sheet
            .image(&self.render.state, w as u16, h as u16, rgba)
    }
    pub fn material_status(&self) -> String {
        let a = self.atlas();
        if self.render.sheet.full {
            return "Atlas plein · rouvre le plateau".into();
        }
        if a.images.is_empty() {
            "Aperçu sans PNG".into()
        } else {
            format!("{} PNG · {} teintes de secours", a.images.len(), a.fallback)
        }
    }
    /// Set origin-relative, non-indexed triangles using the terrain vertex format.
    /// Excess and incomplete triangles are dropped. An empty slice clears the geometry.
    pub fn set_dynamic(&mut self, vertices: &[Vertex]) {
        let max_bytes = self.render.state.device.limits().max_buffer_size;
        self.render.dynamic.set(vertices, max_bytes);
    }

    pub fn paint(&mut self, ui: &egui::Ui, rect: egui::Rect, camera: View, index: usize) {
        if rect.width() < 2. || rect.height() < 2. {
            return;
        }
        let s = &self.render.state;
        let cap: f32 = if index == 0 { 2560. } else { 900. };
        let px = ui.ctx().pixels_per_point().min(
            cap.min(s.device.limits().max_texture_dimension_2d as f32) / rect.size().max_elem(),
        );
        let size = [rect.width(), rect.height()].map(|v| (v * px).round().max(1.) as u32);
        let slot = &mut self.targets[index];
        if slot.as_ref().is_none_or(|t| t.size != size) {
            if let Some(old) = slot.take() {
                s.renderer.write().free_texture(&old.texture)
            }
            *slot = Some(Target::new(s, size, &self.render.layout));
        }
        let t = slot.as_mut().unwrap();
        let key = (camera, self.render.draw_key());
        if t.last != Some(key) {
            let mut encoder = s.device.create_command_encoder(&Default::default());
            self.render.draw(&mut encoder, &t.surface, camera, false);
            self.render.state.queue.submit([encoder.finish()]);
            t.last = Some(key);
        }
        ui.painter().image(
            t.texture,
            rect,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            egui::Color32::WHITE,
        );
    }

    pub(crate) fn still(
        &mut self,
        ui: &egui::Ui,
        rect: egui::Rect,
        view: View,
        project: &Path,
    ) -> bool {
        self.stills.paint(&mut self.render, ui, rect, view, project)
    }
}
