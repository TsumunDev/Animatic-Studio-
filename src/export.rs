//! Streaming, flat-shaded Wavefront OBJ geometry, in Minecraft coordinates (Y up).
//! The cache is local to the current section origin. Shared vertices at section
//! boundaries may be duplicated; no lookup table grows with the entire world.
use crate::mesh::Quad;
use std::collections::HashMap;
use std::io::{self, Write};

const MAX_CACHED_VERTICES: usize = 8192; // Regular 16³ sections need at most 17³.

pub struct ObjWriter<W: Write> {
    out: W,
    vertices: u64,
    quads: u64,
    origin: Option<[i32; 3]>,
    material: Option<u32>,
    local: HashMap<[i32; 3], u64>,
}

impl<W: Write> ObjWriter<W> {
    /// Pass a BufWriter when targeting files. Memory writers need no extra buffering.
    pub fn new(mut writer: W) -> io::Result<Self> {
        writer.write_all(
            b"# Animatic Studio OBJ | Y up | 1 unit = 1 block\no Animatic_Studio\ns off\n",
        )?;
        Ok(Self {
            out: writer,
            vertices: 0,
            quads: 0,
            origin: None,
            material: None,
            local: HashMap::new(),
        })
    }

    /// Preserves the mesher's outward winding. No MTL, UVs or textures are implied.
    /// After an I/O error the stream may be partial; discard it rather than retrying.
    pub fn quad(&mut self, quad: &Quad, origin: [i32; 3]) -> io::Result<()> {
        if self.origin != Some(origin) || self.local.len() > MAX_CACHED_VERTICES - 4 {
            self.local.clear();
            self.origin = Some(origin);
        }
        // Optional machine-readable grouping, without pretending to supply materials.
        if self.material != Some(quad.material) {
            writeln!(self.out, "# geonexis:material {}", quad.material)?;
            self.material = Some(quad.material);
        }
        let mut face = [0; 4];
        for (index, point) in face.iter_mut().zip(quad.vertices) {
            if let Some(existing) = self.local.get(&point) {
                *index = *existing;
                continue;
            }
            let new = self.vertices.checked_add(1).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "OBJ vertex index overflow")
            })?;
            let [x, y, z] =
                std::array::from_fn(|axis| i64::from(origin[axis]) + i64::from(point[axis]));
            writeln!(self.out, "v {x} {y} {z}")?;
            self.local.insert(point, new);
            self.vertices = new;
            *index = new;
        }
        let [a, b, c, d] = face;
        writeln!(self.out, "f {a} {b} {c} {d}")?;
        self.quads += 1;
        Ok(())
    }

    pub fn quad_count(&self) -> u64 {
        self.quads
    }

    /// Surface buffered I/O failures. Does not close, rename or silently replace files.
    pub fn finish(mut self) -> io::Result<W> {
        self.out.flush()?;
        Ok(self.out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn quad() -> Quad {
        Quad {
            // Normal +Y, hence a horizontal surface when opened in Blender.
            vertices: [[0, 0, 0], [0, 0, 1], [1, 0, 1], [1, 0, 0]],
            material: 1,
        }
    }

    #[test]
    fn indices_are_absolute_while_cache_is_section_local() {
        let mut obj = ObjWriter::new(Vec::new()).unwrap();
        obj.quad(&quad(), [-16, -64, 0]).unwrap();
        obj.quad(&quad(), [-16, -64, 0]).unwrap();
        obj.quad(&quad(), [0, -64, 0]).unwrap();
        assert_eq!(obj.quad_count(), 3);
        let text = String::from_utf8(obj.finish().unwrap()).unwrap();
        assert_eq!(text.lines().filter(|l| l.starts_with("v ")).count(), 8);
        assert!(text.contains("v -16 -64 0\nv -16 -64 1\nv -15 -64 1\nv -15 -64 0\n"));
        assert!(text.contains("f 1 2 3 4\nf 1 2 3 4\n"));
        assert!(text.ends_with("f 5 6 7 8\n"));
    }

    #[test]
    fn extreme_origins_do_not_wrap() {
        let mut obj = ObjWriter::new(Vec::new()).unwrap();
        obj.quad(&quad(), [i32::MAX, i32::MIN, 0]).unwrap();
        let text = String::from_utf8(obj.finish().unwrap()).unwrap();
        assert!(text.contains("v 2147483648 -2147483648 1\n"));
    }

    struct FailsFlush;
    impl Write for FailsFlush {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::other("simulated flush error"))
        }
    }
    #[test]
    fn late_io_failure_is_not_reported_as_success() {
        assert!(ObjWriter::new(FailsFlush).unwrap().finish().is_err());
    }
}
