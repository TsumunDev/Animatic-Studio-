//! Inclusive, pre-filter bounds for the batch review. No world I/O here.
use super::super::selection::whole_chunks;
use crate::Preset;

#[derive(Clone, Copy)]
struct Frame {
    xz: [i32; 4],
    y: Option<[i32; 2]>,
    origin: [i32; 3],
}

impl Frame {
    fn from_region(region: &Preset) -> Option<Self> {
        let chunks = whole_chunks(region.bounds?);
        let origin = region
            .filters
            .as_ref()
            .and_then(|f| f.origin)
            .unwrap_or([chunks[0], 0, chunks[1]]);
        Some(Self {
            xz: region.block_bounds.unwrap_or(chunks),
            y: if region.crop_y == Some(true) {
                Some(region.y_bounds?)
            } else {
                None
            },
            origin,
        })
    }

    fn common_columns(self, other: Self) -> u64 {
        if let (Some([a, b]), Some([c, d])) = (self.y, other.y)
            && (a > d || c > b)
        {
            return 0;
        }
        let span = |axis: usize| {
            let lo = self.xz[axis].max(other.xz[axis]);
            let hi = self.xz[axis + 2].min(other.xz[axis + 2]);
            (hi - lo + 1).max(0) as u64
        };
        span(0) * span(1)
    }
}

#[derive(Default)]
pub(super) struct Review {
    pub shared_origin: Option<[i32; 3]>,
    pub pairs: usize,
    pub details: Vec<(usize, usize, u64)>,
}

pub(super) fn review(regions: &[Preset]) -> Option<Review> {
    let frames = regions
        .iter()
        .map(Frame::from_region)
        .collect::<Option<Vec<_>>>()?;
    let first = frames.first()?.origin;
    let mut result = Review::default();
    for (i, frame) in frames.iter().enumerate() {
        if frame.origin != first {
            result.shared_origin = Some(first);
        }
        for (j, other) in frames[..i].iter().enumerate() {
            let columns = frame.common_columns(*other);
            if columns > 0 {
                result.pairs += 1;
                if result.details.len() < 8 {
                    result.details.push((j + 1, i + 1, columns));
                }
            }
        }
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touching_columns_distinct_heights_and_negative_origin() {
        let a = Preset {
            bounds: Some([-1, -1, 0, 0]),
            block_bounds: Some([-9, -1, 0, 3]),
            crop_y: Some(true),
            y_bounds: Some([-12, 9]),
            ..Default::default()
        };
        let mut b = Preset {
            bounds: Some([0, 0, 0, 0]),
            block_bounds: Some([0, 0, 7, 9]),
            y_bounds: Some([9, 11]),
            ..a.clone()
        };
        let compare = |b: &Preset| review(&[a.clone(), b.clone()]).unwrap();
        let result = compare(&b);
        assert_eq!(result.shared_origin, Some([-16, 0, -16]));
        assert_eq!(result.details, [(1, 2, 4)]);
        b.y_bounds = Some([10, 11]);
        assert_eq!(compare(&b).pairs, 0);
        b.crop_y = Some(false);
        assert_eq!(compare(&b).pairs, 1);
        b.block_bounds = Some([1, 0, 7, 9]);
        assert_eq!(compare(&b).pairs, 0);
        let all = review(&vec![a; 128]).unwrap();
        assert_eq!(all.pairs, 8128);
        assert_eq!(all.details.len(), 8);
        assert!(all.shared_origin.is_none());
    }
}
