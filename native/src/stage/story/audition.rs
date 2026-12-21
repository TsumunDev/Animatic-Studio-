//! Private clock and audio queue for comparing camera-only alternatives.
use super::*;

#[derive(Default)]
pub(in crate::stage) struct Audition {
    output: audio::Audio,
    anchor: Option<(Instant, u32)>,
    end: u32,
    pub message: Option<String>,
}

impl Board {
    fn audition_window(&self, root: &Path, head: u32, end: u32) -> audio::mix::Preview {
        let frames = end.min(head.saturating_add(120 * FPS));
        let mut start = 0;
        let mut cues = Vec::new();
        for shot in &self.doc.cut.shots {
            for cue in &shot.cues {
                let at = cue.absolute(start);
                let tail = if cue.file.is_empty() {
                    3
                } else {
                    audio::TAIL_FRAMES
                };
                if at < frames && at.saturating_add(tail) > head && self.audible(cue.track as usize)
                {
                    cues.push((at, cue.track, cue.file.clone()));
                }
            }
            start += shot.frames;
        }
        audio::mix::Preview {
            first: head,
            head,
            repeat: false,
            score: audio::mix::Score {
                root: root.to_owned(),
                frames,
                cues,
                gain: self.mix.gain,
            },
        }
    }
}

impl Audition {
    pub fn playing(&self) -> bool {
        self.anchor.is_some()
    }
    pub fn stop(&mut self) {
        if self.anchor.take().is_some() {
            self.output.stop();
        }
    }
    pub fn start(&mut self, board: &Board, root: &Path, frame: u32, last: u32) {
        self.stop();
        let preview = board.audition_window(root, frame, last + 1);
        self.end = preview.score.frames;
        self.message = self
            .output
            .start(preview, board.muted)
            .err()
            .map(|message| format!("Lecture muette. {message}"));
        self.anchor = Some((Instant::now(), frame));
    }
    pub fn tick(
        &mut self,
        board: &Board,
        root: &Path,
        frame: &mut u32,
        last: u32,
        ctx: &egui::Context,
    ) {
        let Some((mut clock, start)) = self.anchor else {
            return;
        };
        ctx.request_repaint_after(Duration::from_millis(12));
        if let Some(result) = self.output.poll() {
            clock = result.unwrap_or_else(|message| {
                self.message = Some(format!("Lecture muette. {message}"));
                Instant::now()
            });
            self.anchor = Some((clock, start));
        } else if self.output.pending() {
            return;
        }
        if let Some(message) = self.output.error() {
            self.message = Some(format!("Lecture muette. {message}"));
            self.output.stop();
        }
        let next = start.saturating_add((clock.elapsed().as_secs_f64() * f64::from(FPS)) as u32);
        *frame = next.min(last);
        if next > last {
            self.stop();
        } else if next >= self.end {
            self.start(board, root, *frame, last);
        }
    }
}
impl Drop for Audition {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_mix_includes_the_held_line_but_not_the_exclusive_end() {
        let mut board = Board::default();
        board.doc.cut.push(Camera {
            id: 1,
            name: "Duo".into(),
            view: View::default(),
            locked: false,
            revision: 1,
        });
        let shot = &mut board.doc.cut.shots[0];
        shot.frames = 3100;
        for at in [168, 240, 3049] {
            shot.cues.push(Cue {
                track: 0,
                label: "Voix".into(),
                locked: true,
                file: String::new(),
                at,
            });
        }
        board.doc.pos.head = 184;
        let trial = board.audition_window(Path::new("."), 169, 3100);
        assert_eq!(trial.score.frames, 3049);
        assert_eq!(
            trial.score.cues.iter().map(|c| c.0).collect::<Vec<_>>(),
            [168, 240]
        );
        assert_eq!(trial.head, 169);
        assert_eq!(board.doc.pos.head, 184);
        board.muted[0] = true;
        assert!(
            board
                .audition_window(Path::new("."), 169, 3100)
                .score
                .cues
                .is_empty()
        );
    }
}
