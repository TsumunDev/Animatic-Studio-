//! Java animation clocks run at 20 ticks/s, independently of camera cuts.
use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct Meta {
    width: Option<u16>,
    height: Option<u16>,
    frametime: Option<u16>,
    #[serde(default)]
    interpolate: bool,
    #[serde(default)]
    frames: Vec<Key>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Key {
    Id(u16),
    Timed { index: u16, time: Option<u16> },
}

pub(in crate::stage) struct Cycle {
    pub frames: Vec<Vec<u8>>,
    pub ends: Vec<(u32, usize)>,
    pub blend: bool,
}
impl Meta {
    pub(super) fn split(self, w: u16, h: u16, bytes: &[u8]) -> Option<(u16, u16, Cycle)> {
        let (fw, fh) = match (self.width, self.height) {
            (None, None) => (w.min(h), w.min(h)),
            (x, y) => (x.unwrap_or(w), y.unwrap_or(h)),
        };
        if fw == 0 || fh == 0 || !w.is_multiple_of(fw) || !h.is_multiple_of(fh) {
            return None;
        }
        let (nx, ny) = (w / fw, h / fh);
        let count = nx.checked_mul(ny)?;
        if count > 4096 || self.frames.len() > 4096 {
            return None;
        }
        let keys = if self.frames.is_empty() {
            (0..count).map(Key::Id).collect()
        } else {
            self.frames
        };
        let mut ends = vec![];
        let mut end = 0;
        for key in keys {
            let (i, duration) = match key {
                Key::Id(i) => (i, None),
                Key::Timed { index, time } => (index, time),
            };
            let duration = duration.or(self.frametime).unwrap_or(1);
            if i >= count || duration == 0 {
                return None;
            }
            end += u32::from(duration);
            ends.push((end, usize::from(i)));
        }
        let mut frames = vec![];
        for i in 0..count {
            let mut data = vec![];
            for row in 0..fh {
                let p = (usize::from(i / nx * fh + row) * usize::from(w)
                    + usize::from(i % nx * fw))
                    * 4;
                data.extend_from_slice(bytes.get(p..p + usize::from(fw) * 4)?)
            }
            frames.push(data)
        }
        Some((
            fw,
            fh,
            Cycle {
                frames,
                ends,
                blend: self.interpolate,
            },
        ))
    }
}
impl Cycle {
    pub(in crate::stage) fn sample(&self, tick: u32) -> std::borrow::Cow<'_, [u8]> {
        let at = tick % self.ends.last().unwrap().0;
        let i = self.ends.partition_point(|(end, _)| *end <= at);
        let (end, index) = self.ends[i];
        let start = if i == 0 { 0 } else { self.ends[i - 1].0 };
        let a = &self.frames[index];
        if !self.blend || at == start {
            return a.as_slice().into();
        }
        let b = &self.frames[self.ends[(i + 1) % self.ends.len()].1];
        a.iter()
            .zip(b)
            .enumerate()
            .map(|(channel, (&v, &w))| {
                if channel % 4 == 3 {
                    v
                } else {
                    ((u32::from(v) * (end - at) + u32::from(w) * (at - start)) / (end - start))
                        as u8
                }
            })
            .collect::<Vec<_>>()
            .into()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reordered_tiles_interpolate_repeat_and_seek() {
        let meta: Meta =
            serde_json::from_str(r#"{"frames":[{"index":1,"time":2},0],"interpolate":true}"#)
                .unwrap();
        let (_, _, cycle) = meta.split(1, 2, &[0, 0, 0, 0, 200, 100, 10, 255]).unwrap();
        for (tick, v) in [(0, 200), (1, 100), (2, 0), (3, 200), (1, 100)] {
            assert_eq!(cycle.sample(tick)[0], v)
        }
        for bad in [r#"{"width":0}"#, r#"{"frametime":0}"#, r#"{"frames":[2]}"#] {
            assert!(
                serde_json::from_str::<Meta>(bad)
                    .unwrap()
                    .split(1, 2, &[0; 8])
                    .is_none()
            )
        }
    }
}
