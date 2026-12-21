use super::*;

// The clock stays anchored to playback start. A late repaint cannot lengthen a shot.
fn window([a, end]: [u32; 2], head: u32, repeat: bool) -> (u32, u32, bool) {
    if repeat && end - a <= 120 * FPS {
        (a, end, true)
    } else {
        (head, end.min(head + 120 * FPS), false)
    }
}
#[test]
fn long_listening_refills_at_the_boundary_without_shortening_the_cut() {
    let b = [0, 121 * FPS];
    assert_eq!(window(b, 0, false), (0, 120 * FPS, false));
    assert_eq!(window(b, 120 * FPS, false), (120 * FPS, 121 * FPS, false));
    assert_eq!(window(b, 119 * FPS, true), (119 * FPS, 121 * FPS, false));
    assert_eq!(window([16, 99], 58, true), (16, 99, true));
}
fn advance(start: u32, elapsed: Duration, bounds: [u32; 2], repeat: bool) -> (u32, bool) {
    let [a, b] = bounds;
    let ticks = elapsed.as_nanos() * u128::from(FPS) / 1_000_000_000;
    let value = u128::from(start) + ticks;
    if value < u128::from(b) {
        (value as u32, false)
    } else if repeat {
        (
            a + ((value - u128::from(a)) % u128::from(b - a)) as u32,
            false,
        )
    } else {
        (b - 1, true)
    }
}
impl Board {
    pub(in crate::stage) fn pause(&mut self) {
        if self.playing.take().is_some() {
            self.audio.stop();
            self.touch()
        }
    }
    fn preview(&self, root: &Path) -> audio::mix::Preview {
        let pos = &self.doc.pos;
        let [a, end] = pos.bounds(self.doc.cut.duration());
        let (first, end, repeat) = window([a, end], pos.head, pos.repeat);
        let mut start = 0;
        let mut cues = Vec::new();
        for s in &self.doc.cut.shots {
            for c in &s.cues {
                let t = c.absolute(start);
                // Include a voice that began before a seek or the loop's in point.
                let tail = if c.file.is_empty() {
                    3
                } else {
                    audio::TAIL_FRAMES
                };
                if t < end && t.saturating_add(tail) > first && self.audible(c.track as usize) {
                    cues.push((t, c.track, c.file.clone()));
                }
            }
            start += s.frames;
        }
        audio::mix::Preview {
            score: audio::mix::Score {
                root: root.to_owned(),
                gain: self.mix.gain,
                frames: end,
                cues,
            },
            first,
            head: pos.head,
            repeat,
        }
    }
    pub(super) fn toggle(&mut self, root: &Path) {
        if self.playing.is_some() {
            self.pause();
            return;
        }
        self.start_playback(root, true);
    }
    pub(super) fn start_playback(&mut self, root: &Path, restart_at_end: bool) {
        let total = self.doc.cut.duration();
        if total == 0 {
            return;
        }
        let pos = &mut self.doc.pos;
        let [a, b] = pos.bounds(total);
        if pos.head < a || pos.head >= b || (restart_at_end && !pos.repeat && pos.head == b - 1) {
            pos.head = a;
        }
        if self.doc.cut.shots.is_empty() {
            pos.mode = Mode::Stage;
        } else if pos.mode == Mode::Board {
            pos.mode = Mode::Film;
        }
        if pos.mode == Mode::Stage {
            pos.follow = true;
        }
        self.begin_listening(root);
        self.touch()
    }

    fn begin_listening(&mut self, root: &Path) {
        self.audio.stop();
        self.audio_error.clear();
        let preview = self.preview(root);
        self.mix.end = (!preview.repeat).then_some(preview.score.frames);
        if let Err(e) = self.audio.start(preview, self.muted) {
            self.audio_error = format!("Lecture muette. {e}");
        }
        self.playing = Some((Instant::now(), self.doc.pos.head));
    }

    fn tick(&mut self, ctx: &egui::Context, root: &Path) {
        if self.playing.is_none() {
            return;
        }
        if self.audio.changed(self.muted) {
            self.begin_listening(root);
        }
        if let Some(result) = self.audio.poll() {
            let anchor = result.unwrap_or_else(|e| {
                self.audio_error = format!("Lecture muette. {e}");
                Instant::now()
            });
            self.playing = Some((anchor, self.doc.pos.head));
        } else if self.audio.pending() {
            ctx.request_repaint_after(Duration::from_millis(8));
            return;
        }
        let Some((time, start)) = self.playing else {
            return;
        };
        let bounds = self.doc.pos.bounds(self.doc.cut.duration());
        let (next, stop) = advance(start, time.elapsed(), bounds, self.doc.pos.repeat);
        self.doc.pos.head = next;
        if let Some(e) = self.audio.error() {
            self.audio_error = format!("Lecture muette. {e}");
            self.audio.stop();
        }
        if !stop && self.mix.end.is_some_and(|end| next >= end || next < start) {
            self.begin_listening(root);
        }
        if stop {
            self.pause();
        } else {
            ctx.request_repaint_after(Duration::from_millis(8));
        }
    }
    pub(in crate::stage) fn seek(&mut self, frame: u32) {
        self.pause();
        self.doc.pos.head = frame.min(self.doc.cut.duration().saturating_sub(1));
        if self.mode() == Mode::Stage {
            self.doc.pos.follow = true;
        }
        self.confirm = None;
        self.duration_draft = None;
        self.group = None;
        self.touch()
    }
    pub(super) fn inspect(&mut self, i: usize) {
        self.cut = Some(i);
        self.seek(self.doc.cut.start(i));
    }
    pub(super) fn loop_cut(&mut self, i: usize, root: &Path) {
        self.pause();
        let at = self.doc.cut.start(i);
        let a = at.saturating_sub(FPS).max(self.doc.cut.start(i - 1));
        let b = (at + FPS).min(self.doc.cut.start(i + 1));
        self.doc.pos.range = Some([a, b]);
        self.doc.pos.repeat = true;
        self.doc.pos.head = a;
        self.toggle(root);
    }
    pub(in crate::stage) fn keys(&mut self, ctx: &egui::Context, root: &Path, enabled: bool) {
        if self.shot_dialog_open() {
            return;
        }
        self.tick(ctx, root);
        if !enabled || ctx.egui_wants_keyboard_input() || crate::studio::theme::settings_open(ctx) {
            return;
        }
        if ctx.input_mut(|i| {
            let undo = i.consume_key(egui::Modifiers::COMMAND, Key::Z);
            if undo {
                // Z also means fly forward on AZERTY. Releasing Ctrl first must not move the camera.
                i.keys_down.remove(&Key::Z);
            }
            undo
        }) {
            self.undo(false)
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::Y)) {
            self.undo(true)
        }
        if self.doc.cut.duration() == 0 {
            return;
        }
        let shortcut = |k| crate::studio::theme::key(ctx, k);
        let play = shortcut(Key::Space);
        if ctx.input_mut(|i| {
            let press = i.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Key {
                        key,
                        pressed: true,
                        repeat: false,
                        ..
                    } if *key == play
                )
            });
            i.modifiers.is_none() && i.consume_key(egui::Modifiers::NONE, play) && press
        }) {
            self.toggle(root);
        }
        if self.mode() != Mode::Stage {
            let head = self.doc.pos.head;
            let step = if ctx.input(|i| i.modifiers.shift) {
                5
            } else {
                1
            };
            if let Some(i) = self.cut
                && ctx.input(|k| k.modifiers.alt)
            {
                for (key, sign) in [(Key::ArrowLeft, -1), (Key::ArrowRight, 1)] {
                    if ctx.input(|k| k.key_pressed(key)) {
                        self.roll(i, sign * step as i32);
                        return;
                    }
                }
            }
            if ctx.input(|i| i.key_pressed(Key::ArrowLeft)) {
                self.seek(head.saturating_sub(step))
            }
            if ctx.input(|i| i.key_pressed(Key::ArrowRight)) {
                self.seek(head + step)
            }
            let start = shortcut(Key::Home);
            let end = shortcut(Key::End);
            if ctx.input(|i| i.modifiers.is_none() && i.key_pressed(start)) {
                self.seek(0)
            }
            if ctx.input(|i| i.modifiers.is_none() && i.key_pressed(end)) {
                self.seek(self.doc.cut.duration() - 1)
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn live_transport_keeps_locked_and_relative_tails_and_skips_muted_tracks() {
        let camera = Camera {
            id: 1,
            name: "Essai".into(),
            view: View::default(),
            revision: 1,
            locked: false,
        };
        let mut b = Board::default();
        let mut first = Shot::new(1, camera.clone());
        first.frames = 24;
        let mut second = Shot::new(2, camera);
        let cue = |at, track, locked| Cue {
            at,
            track,
            locked,
            label: String::new(),
            file: String::new(),
        };
        first.cues = vec![cue(22, 0, false), cue(23, 0, false), cue(25, 1, true)];
        second.cues = vec![cue(0, 0, false), cue(1, 2, false), cue(4, 1, false)];
        b.doc.cut.shots = vec![first, second];
        b.doc.pos.head = 25;
        b.doc.pos.repeat = true;
        b.doc.pos.range = Some([25, 28]);
        b.muted[2] = true;
        let root = Path::new(".");
        let live = b.preview(root);
        assert_eq!((live.first, live.score.frames), (25, 28));
        assert_eq!(
            live.score.cues,
            vec![
                (23, 0, String::new()),
                (25, 1, String::new()),
                (24, 0, String::new())
            ]
        );
        b.muted = [true; 3];
        b.start_playback(root, false);
        assert!(!b.audio.pending() && b.audio_error.is_empty());
        b.seek(26);
        assert!(b.playing.is_none());
        assert_eq!(b.doc.pos.head, 26);
    }

    #[test]
    fn clock_hits_cut_without_accumulating_repaint_rounding() {
        assert_eq!(
            advance(
                0,
                Duration::from_secs(7) - Duration::from_nanos(1),
                [0, 432],
                false
            ),
            (167, false)
        );
        assert_eq!(
            advance(0, Duration::from_secs(7), [0, 432], false),
            (168, false)
        );
        assert_eq!(
            advance(0, Duration::from_secs(18), [0, 432], false),
            (431, true)
        );
        assert_eq!(
            advance(144, Duration::from_secs(14), [144, 192], true),
            (144, false)
        );
    }
}
