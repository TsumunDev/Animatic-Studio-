use super::{RenderState, w};
use crate::stage::textures::{Atlas, Rect};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub(super) struct Sheet {
    pub texture: w::Texture,
    pub bind: w::BindGroup,
    pub signature: [u8; 32],
    pub full: bool,
    cache: BTreeMap<[u8; 32], Rect>,
    cursor: [u16; 3],
}
impl Sheet {
    pub fn new(s: &RenderState, atlas: &Atlas) -> (Self, w::BindGroupLayout) {
        let d = &s.device;
        let texture = d.create_texture(&w::TextureDescriptor {
            label: Some("Stage PNG"),
            size: w::Extent3d {
                width: 4096,
                height: 4096,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: w::TextureDimension::D2,
            format: super::COLOR,
            usage: w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let layout = d.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
            label: None,
            entries: &[w::BindGroupLayoutEntry {
                binding: 0,
                visibility: w::ShaderStages::FRAGMENT,
                ty: w::BindingType::Texture {
                    sample_type: w::TextureSampleType::Float { filterable: false },
                    view_dimension: w::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let view = texture.create_view(&Default::default());
        let bind = d.create_bind_group(&w::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[w::BindGroupEntry {
                binding: 0,
                resource: w::BindingResource::TextureView(&view),
            }],
        });
        let sheet = Self {
            texture,
            bind,
            signature: [0; 32],
            full: false,
            cache: BTreeMap::new(),
            cursor: [0, 2048, 0],
        };
        for tile in atlas.images.values() {
            sheet.write(s, tile.rect, &tile.rgba)
        }
        (sheet, layout)
    }
    pub(super) fn write(&self, s: &RenderState, [x, y, w, h]: Rect, rgba: &[u8]) {
        s.queue.write_texture(
            w::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: w::Origin3d {
                    x: x.into(),
                    y: y.into(),
                    z: 0,
                },
                aspect: w::TextureAspect::All,
            },
            rgba,
            w::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(u32::from(w) * 4),
                rows_per_image: None,
            },
            w::Extent3d {
                width: w.into(),
                height: h.into(),
                depth_or_array_layers: 1,
            },
        );
    }
    pub fn image(&mut self, s: &RenderState, w: u16, h: u16, rgba: &[u8]) -> Rect {
        let mut hash = Sha256::new();
        hash.update(w.to_le_bytes());
        hash.update(h.to_le_bytes());
        hash.update(rgba);
        let id: [u8; 32] = hash.finalize().into();
        if let Some(rect) = self.cache.get(&id) {
            return *rect;
        }
        let [mut x, mut y, mut row] = self.cursor;
        if x + w > 4096 {
            x = 0;
            y += row;
            row = 0
        }
        if y + h > 4096 || self.cache.len() >= 1024 {
            self.full = true;
            return [0; 4];
        }
        let rect = [x, y, w, h];
        self.write(s, rect, rgba);
        self.cursor = [x + w, y, row.max(h)];
        let mut digest = Sha256::new();
        digest.update(self.signature);
        digest.update(id);
        self.signature = digest.finalize().into();
        self.cache.insert(id, rect);
        rect
    }
}
