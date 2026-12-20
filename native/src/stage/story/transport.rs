use super::*;

// The clock remains anchored to the play command. A late repaint cannot lengthen a shot.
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
    fn fire(&mut self, root: &Path, from: u32, to: u32) {
        let mut start = 0;
        let mut hits = Vec::new();
        for s in &self.doc.cut.shots {
            for c in &s.cues {
                let t = c.absolute(start);
                if t >= from && t <= to && !self.muted[c.track as usize] {
                    hits.push((t, c));
                }
            }
            start += s.frames;
        }
        if let Some((_, c)) = hits.into_iter().max_by_key(|(t, _)| *t)
            && let Err(e) = self.audio.trigger(root, c.track, &c.file)
        {
            self.audio_error = e;
        }
    }
    pub(super) fn toggle(&mut self, root: &Path) {
        if self.playing.is_some() {
            self.pause();
            return;
        }
        let total = self.doc.cut.duration();
        if total == 0 {
            return;
        }
        let pos = &mut self.doc.pos;
        let [a, b] = pos.bounds(total);
        if pos.head < a || pos.head >= b || (!pos.repeat && pos.head == b - 1) {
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
        self.audio_error.clear();
        if self
            .doc
            .cut
            .shots
            .iter()
            .any(|s| s.cues.iter().any(|c| !self.muted[c.track as usize]))
            && let Err(e) = self.audio.prepare()
        {
            self.audio_error = e;
        }
        let head = self.doc.pos.head;
        self.fire(root, head, head);
        self.playing = Some((Instant::now(), head));
        self.touch()
    }
    fn tick(&mut self, ctx: &egui::Context, root: &Path) {
        let Some((time, start)) = self.playing else {
            return;
        };
        let bounds = self.doc.pos.bounds(self.doc.cut.duration());
        let (next, stop) = advance(start, time.elapsed(), bounds, self.doc.pos.repeat);
        let prev = self.doc.pos.head;
        if next < prev {
            self.fire(root, prev + 1, bounds[1] - 1);
            self.fire(root, bounds[0], next);
        } else if next > prev {
            self.fire(root, prev + 1, next);
        }
        self.doc.pos.head = next;
        if let Some(e) = self.audio.error() {
            self.audio_error = e;
        }
        if stop {
            self.playing = None;
            self.touch();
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
        self.tick(ctx, root);
        if !enabled || ctx.egui_wants_keyboard_input() {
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
        if ctx.input_mut(|i| {
            let press = i.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Key {
                        key: Key::Space,
                        pressed: true,
                        repeat: false,
                        ..
                    }
                )
            });
            i.consume_key(egui::Modifiers::NONE, Key::Space) && press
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
            if ctx.input(|i| i.key_pressed(Key::ArrowLeft)) {
                self.seek(head.saturating_sub(step))
            }
            if ctx.input(|i| i.key_pressed(Key::ArrowRight)) {
                self.seek(head + step)
            }
            if ctx.input(|i| i.key_pressed(Key::Home)) {
                self.seek(0)
            }
            if ctx.input(|i| i.key_pressed(Key::End)) {
                self.seek(self.doc.cut.duration() - 1)
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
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
