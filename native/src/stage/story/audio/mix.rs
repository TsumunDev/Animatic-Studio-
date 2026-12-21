//! Shared scratch mix. One global gain preserves the balance across cuts and stems.
use super::{click, le16, le32, load_clip};
use std::io::Write;
use std::path::PathBuf;

pub(in crate::stage::story) struct Score {
    pub gain: [u8; 3],
    pub root: PathBuf,
    pub cues: Vec<(u32, u8, String)>,
    pub frames: u32,
}

const SAMPLES: usize = 2000;
const MAX_LIVE_FRAMES: u32 = 120 * super::super::FPS;
const FRAME_BYTES: usize = SAMPLES * 4;
const LIMIT: usize = 16 * 1024 * 1024;
type Pair = [i16; 2];
struct Voice {
    at: usize,
    track: usize,
    pcm: Vec<Pair>,
}

pub(in crate::stage::story) fn peaks(root: &std::path::Path, file: &str) -> Option<Vec<f32>> {
    let samples = stereo(&load_clip(root, file)?);
    Some(
        samples
            .chunks(SAMPLES)
            .map(|p| {
                p.iter()
                    .flatten()
                    .map(|s| s.unsigned_abs())
                    .max()
                    .unwrap_or(0) as f32
                    / 32768.
            })
            .collect(),
    )
}
fn stereo(wave: &[u8]) -> Vec<Pair> {
    // Only canonical PCM from load_clip or click reaches this reader.
    let rate = le32(&wave[24..]) as usize;
    let bytes = le16(&wave[34..]) as usize / 8;
    let channels = le16(&wave[22..]) as usize;
    let frames = le32(&wave[40..]) as usize / (channels * bytes);
    let read = |frame: usize, side: usize| {
        let i = 44 + (frame * channels + side % channels) * bytes;
        if bytes == 1 {
            (wave[i] as i64 - 128) * 256
        } else {
            le16(&wave[i..]) as i16 as i64
        }
    };
    (0..(frames * 48000).div_ceil(rate))
        .map(|n| {
            let i = n * rate / 48000;
            let part = (n * rate % 48000) as i64;
            std::array::from_fn(|side| {
                let a = read(i, side);
                let b = read((i + 1).min(frames - 1), side);
                (a + (b - a) * part / 48000) as i16
            })
        })
        .collect()
}

fn blocks(
    voices: &[Voice],
    frames: u32,
    mut emit: impl FnMut(&[i32]) -> Result<(), String>,
) -> Result<(), String> {
    let mut buffer = vec![0i32; 4 * SAMPLES * 2];
    let mut active: Vec<&Voice> = Vec::new();
    let mut pending = voices.iter().peekable();
    for frame in 0..frames as usize {
        let start = frame * SAMPLES;
        active.retain(|v| v.at + v.pcm.len() > start);
        while let Some(v) = pending.next_if(|v| v.at == start) {
            active.push(v);
        }
        buffer.fill(0);
        for v in &active {
            let offset = v.track * SAMPLES * 2;
            for (i, pair) in v.pcm[start - v.at..].iter().take(SAMPLES).enumerate() {
                for (side, sample) in pair.iter().enumerate() {
                    buffer[offset + i * 2 + side] += *sample as i32;
                    buffer[6 * SAMPLES + i * 2 + side] += *sample as i32;
                }
            }
        }
        emit(&buffer)?;
    }
    Ok(())
}

pub(in crate::stage::story) struct Preview {
    pub score: Score,
    pub first: u32,
    pub head: u32,
    pub repeat: bool,
}

impl Preview {
    pub(super) fn wave(self, cancelled: impl Fn() -> bool) -> Result<Vec<u8>, String> {
        let frames = self.score.frames.saturating_sub(self.first);
        if !(self.first..self.score.frames).contains(&self.head)
            || (!self.repeat && self.first != self.head)
        {
            return Err("Plage d’écoute invalide.".into());
        }
        if frames > MAX_LIVE_FRAMES {
            return Err("Écoute limitée à 120 s. Définis une boucle plus courte.".into());
        }
        let mut pcm = Vec::with_capacity(frames as usize * FRAME_BYTES);
        self.score.render(self.first, cancelled, |block| {
            pcm.extend_from_slice(&block[3 * FRAME_BYTES..]);
            Ok(())
        })?;
        // Start midway through the loop without changing its period or duplicating a tail.
        pcm.rotate_left((self.head - self.first) as usize * FRAME_BYTES);
        Ok(super::wav(2, 48_000, 16, &pcm))
    }
}

impl Score {
    pub(in crate::stage::story) fn write(self, pipe: &mut impl Write) -> Result<(), String> {
        self.render(
            0,
            || false,
            |data| {
                pipe.write_all(data)
                    .map_err(|_| "Envoi du son témoin interrompu.".into())
            },
        )
    }

    fn render(
        self,
        first: u32,
        cancelled: impl Fn() -> bool,
        mut emit: impl FnMut(&[u8]) -> Result<(), String>,
    ) -> Result<(), String> {
        let check = || {
            if cancelled() {
                Err("Écoute annulée.".to_owned())
            } else {
                Ok(())
            }
        };
        let mut voices = Vec::new();
        let mut size = 0;
        for (frame, track, file) in self.cues {
            check()?;
            if frame >= self.frames || track > 2 {
                return Err("Un repère sonore dépasse le montage.".into());
            }
            let wave = if file.is_empty() {
                click(track)
            } else {
                load_clip(&self.root, &file).ok_or_else(|| {
                    format!("WAV absent ou invalide à l’image {frame}. Vérifie le dossier audio.")
                })?
            };
            let mut pcm = stereo(&wave);
            let gain = i32::from(self.gain[track as usize]);
            if gain != 100 {
                for sample in pcm.iter_mut().flatten() {
                    *sample = (i32::from(*sample) * gain / 100).clamp(-32768, 32767) as i16;
                }
            }
            size += pcm.len();
            if size > LIMIT {
                return Err("Sons témoins trop longs pour cette revue (64 Mio décodés).".into());
            }
            let trim = first.saturating_sub(frame) as usize * SAMPLES;
            if trim >= pcm.len() {
                continue;
            }
            pcm.drain(..trim);
            voices.push(Voice {
                at: frame.saturating_sub(first) as usize * SAMPLES,
                track: track as usize,
                pcm,
            });
        }
        voices.sort_by_key(|v| v.at);
        let mut peak = 32767;
        blocks(&voices, self.frames - first, |samples| {
            check()?;
            for &value in samples {
                peak = peak.max(value.abs());
            }
            Ok(())
        })?;
        let mut data = Vec::with_capacity(SAMPLES * 16);
        blocks(&voices, self.frames - first, |samples| {
            check()?;
            data.clear();
            for &value in samples {
                let out = if peak == 32767 {
                    value as i16
                } else {
                    (value as i64 * 32767 / peak as i64) as i16
                };
                data.extend_from_slice(&out.to_le_bytes());
            }
            emit(&data)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn preview(first: u32, head: u32, repeat: bool) -> Preview {
        Preview {
            first,
            head,
            repeat,
            score: Score {
                root: PathBuf::new(),
                gain: [100; 3],
                frames: 6,
                cues: vec![
                    (1, 0, String::new()),
                    (1, 0, String::new()),
                    (2, 1, String::new()),
                    (3, 2, String::new()),
                ],
            },
        }
    }
    #[test]
    fn live_same_lane_overlap_and_resume_match_offline_samples() {
        let mut offline = Vec::new();
        preview(0, 0, false).score.write(&mut offline).unwrap();
        let master: Vec<u8> = offline
            .as_chunks::<{ 4 * FRAME_BYTES }>()
            .0
            .iter()
            .flat_map(|frame| frame[3 * FRAME_BYTES..].iter().copied())
            .collect();
        let live = preview(0, 0, false).wave(|| false).unwrap();
        assert_eq!(&live[44..], master);
        let one = stereo(&click(0))[56][0];
        assert_ne!(one, 0);
        assert_eq!(le16(&master[FRAME_BYTES + 56 * 4..]) as i16, 2 * one);
        let resumed = preview(2, 2, false).wave(|| false).unwrap();
        assert_eq!(&resumed[44..], &master[2 * FRAME_BYTES..]);
        let looped = preview(2, 4, true).wave(|| false).unwrap();
        let mut expected = master[2 * FRAME_BYTES..].to_vec();
        expected.rotate_left(2 * FRAME_BYTES);
        assert_eq!(&looped[44..], expected);
        assert_eq!(le32(&looped[40..]), 32000);
    }
    #[test]
    fn live_refuses_missing_sources_overlong_ranges_and_cancelled_jobs() {
        let mut long = preview(0, 0, false);
        long.score.frames = MAX_LIVE_FRAMES + 1;
        assert!(long.wave(|| false).unwrap_err().contains("120 s"));
        let mut missing = preview(0, 0, false);
        missing.score.cues[1].2 = "missing.wav".into();
        assert!(missing.wave(|| false).unwrap_err().contains("WAV"));
        assert!(preview(0, 0, false).wave(|| true).is_err());
        assert!(preview(5, 4, true).wave(|| false).is_err());
    }
    #[test]
    fn mono_and_stereo_preserve_timing_and_channel_order() {
        let mono = stereo(&super::super::wav(1, 24000, 8, &[128, 130, 128]));
        assert_eq!(
            mono,
            [[0, 0], [256, 256], [512, 512], [256, 256], [0, 0], [0, 0]]
        );
        let lr = stereo(&super::super::wav(2, 48000, 16, &[1, 0, 254, 255]));
        assert_eq!(lr, [[1, -2]]);
    }
    #[test]
    fn scratch_overlap_survives_cut_and_stops_at_end() {
        let mut out = Vec::new();
        Score {
            root: PathBuf::new(),
            gain: [100; 3],
            frames: 3,
            cues: vec![(2, 2, String::new()), (1, 0, String::new())],
        }
        .write(&mut out)
        .unwrap();
        assert_eq!(out.len(), 3 * SAMPLES * 16);
        let at = |frame: usize, track: usize, index: usize| {
            le16(&out[(frame * 4 + track) * SAMPLES * 4 + index * 4..]) as i16
        };
        assert!(out[..SAMPLES * 16].iter().all(|v| *v == 0));
        assert_eq!(at(1usize, 2usize, 56usize), 0);
        assert_ne!(at(2, 2, 56), 0);
        assert_ne!(at(2, 0, 56), 0);
        assert_eq!(at(2, 3, 56), at(2, 2, 56) + at(2, 0, 56));
    }
    #[test]
    fn missing_wav_refuses_instead_of_inventing_a_click() {
        let mut out = Vec::new();
        assert!(
            Score {
                root: PathBuf::new(),
                gain: [100; 3],
                frames: 3,
                cues: vec![(1, 0, "absent.wav".into())]
            }
            .write(&mut out)
            .is_err()
        );
        assert!(out.is_empty());
    }
}
