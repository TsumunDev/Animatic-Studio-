//! A shared, grow-on-demand buffer for the stage's non-indexed geometry.
use super::{RenderState, Vertex, w};
use sha2::{Digest, Sha256, digest::Output};

const MAX_VERTICES: usize = 1_000_000;
const VERTEX_BYTES: u64 = size_of::<Vertex>() as u64;
pub(super) type ContentKey = Output<Sha256>;

#[derive(Default)]
pub(super) struct Dynamic {
    vertices: Vec<Vertex>,
    key: Option<ContentKey>,
    uploaded: Option<ContentKey>,
    buffer: Option<w::Buffer>,
}

impl Dynamic {
    pub(super) fn set(&mut self, vertices: &[Vertex], max_bytes: u64) {
        let limit = (max_bytes / VERTEX_BYTES).min(MAX_VERTICES as u64) as usize;
        let len = vertices.len().min(limit);
        let vertices = &vertices[..len - len % 3];
        let bytes: &[u8] = bytemuck::cast_slice(vertices);
        if bytemuck::cast_slice::<_, u8>(&self.vertices) == bytes {
            return;
        }
        self.vertices.clear();
        self.vertices.extend_from_slice(vertices);
        self.key = (!bytes.is_empty()).then(|| Sha256::digest(bytes));
    }

    pub(super) fn key(&self) -> Option<ContentKey> {
        self.key
    }

    pub(super) fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }

    pub(super) fn upload(&mut self, state: &RenderState) {
        if self.key.is_none() || self.uploaded == self.key {
            return;
        }
        let bytes = bytemuck::cast_slice(&self.vertices);
        let size = bytes.len() as u64;
        if self
            .buffer
            .as_ref()
            .is_none_or(|buffer| buffer.size() < size)
        {
            let capacity = size
                .next_power_of_two()
                .min(MAX_VERTICES as u64 * VERTEX_BYTES)
                .min(state.device.limits().max_buffer_size);
            self.buffer = Some(state.device.create_buffer(&w::BufferDescriptor {
                label: Some("Stage dynamic geometry"),
                size: capacity,
                usage: w::BufferUsages::VERTEX | w::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        state
            .queue
            .write_buffer(self.buffer.as_ref().unwrap(), 0, bytes);
        self.uploaded = self.key;
    }

    pub(super) fn draw(&self, pass: &mut w::RenderPass<'_>) {
        if !self.vertices.is_empty() {
            pass.set_vertex_buffer(0, self.buffer.as_ref().unwrap().slice(..));
            // Instance one distinguishes the cast from terrain in silhouette view.
            pass.draw(0..self.vertices.len() as u32, 1..2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VERTEX: Vertex = Vertex {
        position: [1., 2., 3.],
        color: [20, 40, 60, 255],
        uv: [0.; 2],
        rect: [0; 4],
    };

    #[test]
    fn content_key_tracks_drawable_triangle_bytes() {
        let mut dynamic = Dynamic::default();
        let mut triangle = [VERTEX; 3];
        dynamic.set(&triangle, u64::MAX);
        let key = dynamic.key().unwrap();
        dynamic.set(&[VERTEX; 4], u64::MAX);
        assert_eq!(dynamic.key(), Some(key));
        triangle[2].color[1] += 1;
        dynamic.set(&triangle, u64::MAX);
        assert_ne!(dynamic.key(), Some(key));
        dynamic.set(&[], u64::MAX);
        assert_eq!(dynamic.key(), None);
        dynamic.set(&[VERTEX; 3], u64::MAX);
        assert_eq!(dynamic.key(), Some(key));
    }

    #[test]
    fn caps_vertices_at_complete_triangles_and_the_device_limit() {
        let mut dynamic = Dynamic::default();
        dynamic.set(&[VERTEX; 6], VERTEX_BYTES * 5);
        assert_eq!(dynamic.vertices.len(), 3);
        dynamic.set(&[VERTEX; 6], VERTEX_BYTES * 2);
        assert!(dynamic.vertices.is_empty());

        let oversized = vec![VERTEX; MAX_VERTICES + 2];
        dynamic.set(&oversized, u64::MAX);
        assert_eq!(dynamic.vertices.len(), 999_999);
    }
}
