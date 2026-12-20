//! Camera-independent terrain and cast depth maps for the pilot sun.
use super::{ContentKey, DEPTH, Mesh, Surface, TerrainRender, w};

#[cfg(test)]
mod tests_gpu;

const TERRAIN_EDGE: u32 = 2048;
const CAST_EDGE: u32 = 1024;
const SHEAR: [f32; 2] = [-0.334 / 0.9277, -0.167 / 0.9277];
type Projection = [f32; 8];
type CastKey = (ContentKey, [u8; 32]);

struct CastMap {
    view: w::TextureView,
    key: CastKey,
    projection: Projection,
}

pub(super) struct Sunlight {
    terrain: w::TextureView,
    terrain_ready: bool,
    terrain_projection: Projection,
    cast: Option<CastMap>,
    pub layout: w::BindGroupLayout,
    pub bind: w::BindGroup,
    pipeline: w::RenderPipeline,
}

fn depth_view(d: &w::Device, label: &'static str, edge: u32) -> w::TextureView {
    d.create_texture(&w::TextureDescriptor {
        label: Some(label),
        size: w::Extent3d {
            width: edge,
            height: edge,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: w::TextureDimension::D2,
        format: DEPTH,
        usage: w::TextureUsages::RENDER_ATTACHMENT | w::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
    .create_view(&Default::default())
}

fn bind(
    d: &w::Device,
    layout: &w::BindGroupLayout,
    terrain: &w::TextureView,
    cast: &w::TextureView,
) -> w::BindGroup {
    d.create_bind_group(&w::BindGroupDescriptor {
        label: Some("New World shadows"),
        layout,
        entries: &[
            w::BindGroupEntry {
                binding: 0,
                resource: w::BindingResource::TextureView(terrain),
            },
            w::BindGroupEntry {
                binding: 1,
                resource: w::BindingResource::TextureView(cast),
            },
        ],
    })
}

fn depth_pass<'a>(
    encoder: &'a mut w::CommandEncoder,
    label: &'static str,
    view: &w::TextureView,
) -> w::RenderPass<'a> {
    encoder.begin_render_pass(&w::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[],
        depth_stencil_attachment: Some(w::RenderPassDepthStencilAttachment {
            view,
            depth_ops: Some(w::Operations {
                load: w::LoadOp::Clear(0.),
                store: w::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

// Retain the original static map projection to keep the crop's lighting stable.
fn terrain_projection(lo: [f32; 3], hi: [f32; 3]) -> Projection {
    let height = hi[1] - lo[1] + 2.;
    let [dx, dz] = SHEAR;
    [
        lo[0] - 1.,
        lo[1] - 1.,
        lo[2] - 1.,
        height,
        hi[0] - lo[0] + 2. - dx * height,
        hi[2] - lo[2] + 2. - dz * height,
        dx,
        dz,
    ]
}

// Fit the cast in light space rather than sharing the entire terrain crop.
// Receivers can be below the cast's near plane: only caster depths are clipped.
fn cast_projection(positions: impl Iterator<Item = [f32; 3]>) -> Option<Projection> {
    let [dx, dz] = SHEAR;
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for [x, y, z] in positions {
        let projected = [x - y * dx, y, z - y * dz];
        for (i, p) in projected.into_iter().enumerate() {
            if !p.is_finite() {
                return None;
            }
            lo[i] = lo[i].min(p);
            hi[i] = hi[i].max(p);
        }
    }
    let extent = std::array::from_fn::<_, 3, _>(|i| hi[i] - lo[i] + 2.);
    if !extent
        .into_iter()
        .all(|length| length.is_finite() && length > 0.)
    {
        return None;
    }
    let bottom = lo[1] - 1.;
    Some([
        lo[0] - 1. + bottom * dx,
        bottom,
        lo[2] - 1. + bottom * dz,
        extent[1],
        extent[0],
        extent[2],
        0.,
        0.,
    ])
}

impl Sunlight {
    pub fn new(d: &w::Device, mesh: &Mesh, pipeline: w::RenderPipeline) -> Self {
        let entries = [0, 1].map(|binding| w::BindGroupLayoutEntry {
            binding,
            visibility: w::ShaderStages::FRAGMENT,
            ty: w::BindingType::Texture {
                sample_type: w::TextureSampleType::Depth,
                view_dimension: w::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        });
        let layout = d.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
            label: Some("Sun visibility"),
            entries: &entries,
        });
        let terrain = depth_view(d, "New World shadow placeholder", 1);
        Self {
            terrain_projection: terrain_projection(mesh.min, mesh.max),
            bind: bind(d, &layout, &terrain, &terrain),
            layout,
            pipeline,
            terrain,
            terrain_ready: false,
            cast: None,
        }
    }

    fn bind_maps(&mut self, d: &w::Device) {
        let cast = self.cast.as_ref().map_or(&self.terrain, |map| &map.view);
        self.bind = bind(d, &self.layout, &self.terrain, cast);
    }
}

impl TerrainRender {
    pub(super) fn sunlight(&mut self, encoder: &mut w::CommandEncoder, t: &Surface) {
        let Some(key) = self.dynamic.key().map(|key| (key, self.sheet.signature)) else {
            self.encode_sun(encoder, t, None);
            return;
        };
        let cast = if self.cast_shadow == 0 {
            None
        } else if let Some(map) = self.sun.cast.as_ref().filter(|map| map.key == key) {
            Some((key, map.projection))
        } else {
            cast_projection(self.dynamic.vertices().iter().map(|v| v.position))
                .map(|projection| (key, projection))
        };
        self.encode_sun(encoder, t, cast);
    }

    fn encode_sun(
        &mut self,
        encoder: &mut w::CommandEncoder,
        t: &Surface,
        cast: Option<(CastKey, Projection)>,
    ) {
        let s = &self.state;
        s.queue.write_buffer(
            &t.uniform,
            64,
            bytemuck::cast_slice(&self.sun.terrain_projection),
        );
        let mut projection = [0.; 8];
        if let Some((_, fit)) = cast {
            projection = fit;
            projection[6] = f32::from(self.cast_shadow) / 100.;
        }
        s.queue
            .write_buffer(&t.uniform, 96, bytemuck::cast_slice(&projection));
        if !self.sun.terrain_ready {
            self.sun.terrain = depth_view(&s.device, "New World terrain shadow", TERRAIN_EDGE);
            self.sun.terrain_ready = true;
            self.sun.bind_maps(&s.device);
            let mut pass = depth_pass(encoder, "Static terrain towards sun", &self.sun.terrain);
            pass.set_pipeline(&self.sun.pipeline);
            pass.set_bind_group(0, &t.bind, &[]);
            pass.set_bind_group(1, &self.sheet.bind, &[]);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_index_buffer(self.indices.slice(..), w::IndexFormat::Uint32);
            pass.draw_indexed(0..self.count, 0, 0..1);
        }
        if let Some((key, projection)) = cast
            && self.sun.cast.as_ref().is_none_or(|map| map.key != key)
        {
            if let Some(map) = &mut self.sun.cast {
                map.key = key;
                map.projection = projection;
            } else {
                self.sun.cast = Some(CastMap {
                    view: depth_view(&s.device, "New World cast shadow", CAST_EDGE),
                    key,
                    projection,
                });
                self.sun.bind_maps(&s.device);
            }
            let view = &self.sun.cast.as_ref().unwrap().view;
            let mut pass = depth_pass(encoder, "Staged geometry towards sun", view);
            pass.set_pipeline(&self.sun.pipeline);
            pass.set_bind_group(0, &t.bind, &[]);
            pass.set_bind_group(1, &self.sheet.bind, &[]);
            self.dynamic.draw(&mut pass);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project([x, y, z]: [f32; 3], p: Projection) -> [f32; 3] {
        let dy = y - p[1];
        [
            (x - p[0] - SHEAR[0] * dy) / p[4],
            (z - p[2] - SHEAR[1] * dy) / p[5],
            dy / p[3],
        ]
    }

    #[test]
    fn sun_projection_contains_signed_crops_and_flat_sets() {
        for (lo, hi) in [
            ([-320., -2048., -80.], [0., 2048., 240.]),
            ([4., 0., 1.], [5., 0., 2.]),
        ] {
            let p = terrain_projection(lo, hi);
            for a in [lo, hi] {
                for b in [lo, hi] {
                    assert!(
                        project([a[0], b[1], a[2]], p)
                            .into_iter()
                            .all(|v| v > 0. && v < 1.)
                    );
                }
            }
        }
    }

    #[test]
    fn cast_projection_aligns_elevated_casters_and_low_receivers() {
        let cast = [[-7., 10., 4.], [-5., 11., 6.]];
        let p = cast_projection(cast.into_iter()).unwrap();
        for [x, y, z] in cast {
            let [u, v, depth] = project([x, y, z], p);
            let ground = project([x - 12. * SHEAR[0], y - 12., z - 12. * SHEAR[1]], p);
            assert!([u, v, depth].into_iter().all(|v| v > 0. && v < 1.));
            assert!((ground[0] - u).abs() < 1e-6 && (ground[1] - v).abs() < 1e-6);
            assert!(ground[2] < 0.);
        }
        assert!(p[4] < 5. && p[5] < 5.);
        assert!(cast_projection(std::iter::empty()).is_none());
        assert!(cast_projection([[f32::NAN, 1., 1.]].into_iter()).is_none());
    }
}
