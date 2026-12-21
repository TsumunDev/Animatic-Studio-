//! Reuse an existing full-resolution window while it covers the camera.
use super::{MapRaster, intersection};
use crate::PreviewJob;
use std::{collections::VecDeque, sync::Arc};

const BUDGET: usize = 24 * 1024 * 1024;
#[derive(Default)]
pub struct Frames {
    entries: VecDeque<(PreviewJob, Arc<MapRaster>)>,
    bytes: usize,
}
impl MapRaster {
    fn payload(&self) -> usize {
        let p = &self.preview;
        let palette = |v: &Vec<String>| {
            v.capacity() * size_of::<String>() + v.iter().map(String::capacity).sum::<usize>()
        };
        let pixels = self.dimensions[0] * self.dimensions[1];
        pixels
            * (size_of::<animatic_studio_engine::terrain::Cell>()
                + 2 * size_of::<Option<u16>>()
                + 4)
            + p.water.capacity()
            + palette(&p.biome_palette)
            + palette(&p.block_palette)
            + self.dimensions[1] * 3 * size_of::<Vec<u8>>()
    }
}
impl Frames {
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    pub fn insert(&mut self, job: PreviewJob, raster: Arc<MapRaster>) {
        let size = raster.payload();
        if size > BUDGET {
            return;
        }
        while self.entries.len() >= 64 || self.bytes + size > BUDGET {
            let Some((_, old)) = self.entries.pop_front() else {
                break;
            };
            self.bytes -= old.payload();
        }
        self.bytes += size;
        self.entries.push_back((job, raster));
    }
    pub fn get(
        &mut self,
        job: &PreviewJob,
        visible: [i32; 4],
    ) -> Option<(PreviewJob, Arc<MapRaster>)> {
        let index = self.entries.iter().rposition(|(key, _)| {
            key.step == job.step
                && key.revision == job.revision
                && key.world == job.world
                && intersection(key.bounds, visible) == Some(visible)
        })?;
        let hit = self.entries.remove(index)?;
        self.entries.push_back(hit.clone());
        Some(hit)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn containment_and_world_isolation() {
        let mut frames = Frames::default();
        let mut job = PreviewJob {
            world: "a".into(),
            revision: 0,
            bounds: [-1, -1, 0, 0],
            step: 1,
        };
        let image = Arc::new(MapRaster::new(super::super::tests::detail_test_raster(1)).unwrap());
        frames.insert(job.clone(), image);
        assert!(frames.get(&job, [-1, -1, 0, -1]).is_some());
        assert!(frames.get(&job, [-1, -1, 1, 0]).is_none());
        job.revision += 1;
        assert!(frames.get(&job, job.bounds).is_none());
        frames.clear();
        assert_eq!(frames.bytes, 0);
    }
}
