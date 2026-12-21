use super::{FileKey, label, process, source};
use crate::{backend::quiet_command, stage::ResourceAudio};
use eframe::egui;
use serde::Deserialize;
use std::{
    io::Read,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

const SIZE: [usize; 2] = [640, 360];
const FPS: f64 = 24.;
const SECTION: f64 = 45.;
const WAIT: Duration = Duration::from_secs(12);

#[derive(Clone)]
pub(super) struct Movie {
    key: FileKey,
    ffmpeg: PathBuf,
    seconds: f64,
    sound: bool,
}

const INPUT: &[&str] = &[
    "-protocol_whitelist",
    "file,pipe",
    "-format_whitelist",
    "mov",
    "-f",
    "mov",
    "-enable_drefs",
    "0",
    "-use_absolute_path",
    "0",
];

impl Movie {
    pub(super) fn open(key: FileKey) -> Result<Self, String> {
        let ffmpeg =
            process::program("ffmpeg").ok_or("FFmpeg est nécessaire pour lire la vidéo.")?;
        let ffprobe =
            process::program("ffprobe").ok_or("ffprobe est nécessaire pour lire la vidéo.")?;
        let mut cmd = quiet_command(&ffprobe);
        cmd.args(["-v", "error", "-max_alloc", "67108864"])
            .args(INPUT)
            .args([
                "-show_entries",
                "format=duration:stream=codec_type",
                "-of",
                "json",
                "-i",
            ])
            .arg(key.full());
        #[derive(Deserialize)]
        struct Stream {
            codec_type: Option<String>,
        }
        #[derive(Deserialize)]
        struct Format {
            duration: Option<String>,
        }
        #[derive(Deserialize)]
        struct Probe {
            streams: Vec<Stream>,
            format: Format,
        }
        let bytes = process::capture(cmd, 32 * 1024, WAIT)?;
        let probe: Probe =
            serde_json::from_slice(&bytes).map_err(|_| "Métadonnées vidéo illisibles.")?;
        let seconds = probe
            .format
            .duration
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|s| s.is_finite() && *s > 0. && *s <= 7. * 24. * 3600.)
            .ok_or("Durée vidéo indisponible.")?;
        if !probe
            .streams
            .iter()
            .any(|s| s.codec_type.as_deref() == Some("video"))
        {
            return Err("Aucune piste vidéo dans ce fichier.".into());
        }
        let sound = probe
            .streams
            .iter()
            .any(|s| s.codec_type.as_deref() == Some("audio"));
        Ok(Self {
            key,
            ffmpeg,
            seconds,
            sound,
        })
    }

    fn input(&self, at: f64) -> Result<Command, String> {
        source::check(&self.key)?;
        let mut cmd = quiet_command(&self.ffmpeg);
        cmd.args([
            "-v",
            "error",
            "-nostdin",
            "-max_alloc",
            "67108864",
            "-filter_threads",
            "1",
            "-threads",
            "2",
        ])
        .args(INPUT)
        .args(["-ss", &format!("{at:.6}"), "-i"])
        .arg(self.key.full());
        Ok(cmd)
    }

    fn sound(&self, at: f64, duration: f64) -> Result<Vec<u8>, String> {
        let mut cmd = self.input(at)?;
        cmd.args([
            "-map",
            "0:a:0",
            "-vn",
            "-sn",
            "-dn",
            "-t",
            &format!("{duration:.6}"),
            "-af",
            "aresample=async=1:first_pts=0",
            "-ar",
            "48000",
            "-ac",
            "2",
            "-f",
            "s16le",
            "pipe:1",
        ]);
        process::capture(cmd, SECTION as usize * 48_000 * 4 + 4096, WAIT)
    }
}

#[derive(Default)]
struct Process {
    cancelled: bool,
    child: Option<Child>,
}

struct Frames {
    process: Arc<Mutex<Process>>,
    receive: Receiver<Result<egui::ColorImage, String>>,
}

impl Frames {
    fn start(movie: Movie, origin: f64, length: f64, play: bool) -> Self {
        let process = Arc::new(Mutex::new(Process::default()));
        let handle = Arc::clone(&process);
        let (send, receive) = mpsc::sync_channel(3);
        thread::spawn(move || {
            let decode = || -> Result<(), String> {
                let mut cmd = movie.input(origin)?;
                cmd.args([
                    "-map", "0:v:0", "-an", "-sn", "-dn", "-vf",
                    "fps=24,scale=640:360:force_original_aspect_ratio=decrease:force_divisible_by=2,pad=640:360:(ow-iw)/2:(oh-ih)/2,setsar=1",
                    "-threads:v", "1", "-pix_fmt", "rgba", "-f", "rawvideo",
                ]);
                if play {
                    cmd.args(["-t", &format!("{length:.6}")]);
                } else {
                    cmd.args(["-frames:v", "1"]);
                }
                let pipe = {
                    let mut state = handle.lock().map_err(|_| "Lecteur interrompu.")?;
                    if state.cancelled {
                        return Ok(());
                    }
                    let mut child = cmd
                        .arg("pipe:1")
                        .stdout(Stdio::piped())
                        .stderr(Stdio::null())
                        .spawn()
                        .map_err(|_| "FFmpeg n’a pas pu démarrer.")?;
                    let pipe = child.stdout.take().expect("piped stdout");
                    state.child = Some(child);
                    pipe
                };
                let mut stream = std::io::BufReader::new(pipe);
                let mut bytes = vec![0; SIZE[0] * SIZE[1] * 4];
                let mut got_frame = false;
                while stream.read_exact(&mut bytes).is_ok() {
                    got_frame = true;
                    if send
                        .send(Ok(egui::ColorImage::from_rgba_unmultiplied(SIZE, &bytes)))
                        .is_err()
                    {
                        return Ok(());
                    }
                }
                got_frame
                    .then_some(())
                    .ok_or_else(|| "Aucune image lisible dans cette partie de la vidéo.".into())
            };
            let result = decode();
            let child = handle.lock().ok().and_then(|mut state| state.child.take());
            if let Some(mut child) = child {
                let _ = child.kill();
                let _ = child.wait();
            }
            if let Err(message) = result {
                let _ = send.send(Err(message));
            }
        });
        Self { process, receive }
    }
}

impl Drop for Frames {
    fn drop(&mut self) {
        if let Ok(mut state) = self.process.lock() {
            state.cancelled = true;
            if let Some(child) = &mut state.child {
                let _ = child.kill();
            }
        }
    }
}

struct Clip {
    frames: Frames,
    sound: Option<Receiver<Result<Vec<u8>, String>>>,
    sound_pending: bool,
    opened: Instant,
    last_frame: Instant,
    epoch: Option<Instant>,
    origin: f64,
    end: f64,
    play: bool,
    shown: u32,
}

#[derive(Default)]
pub(super) struct Player {
    opened: bool,
    clip: Option<Clip>,
    image: Option<egui::TextureHandle>,
    audio: ResourceAudio,
    cursor: f64,
    muted: bool,
    resume_seek: bool,
    message: Option<String>,
}

impl Player {
    fn play(&self) -> bool {
        self.clip.as_ref().is_some_and(|clip| clip.play)
    }

    fn stop(&mut self) {
        self.clip = None;
        self.audio.stop();
    }

    fn start(&mut self, movie: &Movie, play: bool) {
        self.stop();
        self.message = None;
        let origin = self.cursor.min((movie.seconds - 1. / FPS).max(0.));
        let end = (origin + SECTION).min(movie.seconds);
        let sound = (movie.sound && play && !self.muted).then(|| {
            let (send, receive) = mpsc::sync_channel(1);
            let movie = movie.clone();
            thread::spawn(move || {
                let _ = send.send(movie.sound(origin, end - origin));
            });
            receive
        });
        let start = Instant::now();
        self.clip = Some(Clip {
            frames: Frames::start(movie.clone(), origin, end - origin, play),
            sound,
            sound_pending: false,
            opened: start,
            last_frame: start,
            epoch: None,
            origin,
            end,
            play,
            shown: 0,
        });
    }

    fn tick(&mut self, movie: &Movie, ctx: &egui::Context) {
        let Some(clip) = &mut self.clip else { return };
        let now = Instant::now();
        if let Some(sound) = &clip.sound {
            match sound.try_recv() {
                Ok(Ok(bytes)) => {
                    let queued = self.audio.play_video_pcm(&bytes);
                    clip.sound_pending = queued.is_ok();
                    self.message = queued.err();
                    clip.sound = None;
                }
                Err(TryRecvError::Empty) if clip.opened.elapsed() <= WAIT => {}
                _ => {
                    self.message = Some("Piste audio indisponible.".into());
                    clip.sound = None;
                }
            }
        }
        if clip.sound_pending
            && let Some(result) = self.audio.video_audio_started()
        {
            clip.sound_pending = false;
            match result {
                Ok(at) => {
                    clip.epoch = Some(at);
                }
                Err(message) => {
                    self.message = Some(message);
                }
            }
        }
        let target = clip
            .epoch
            .map_or(1, |epoch| 1 + (epoch.elapsed().as_secs_f64() * FPS) as u32);
        let mut image = None;
        let mut ended = false;
        while clip.shown < target {
            match clip.frames.receive.try_recv() {
                Ok(Ok(frame)) => {
                    image = Some(frame);
                    clip.last_frame = now;
                    clip.shown += 1;
                }
                Ok(Err(message)) => {
                    self.message = Some(message);
                    ended = true;
                    break;
                }
                Err(TryRecvError::Disconnected) => {
                    ended = true;
                    break;
                }
                Err(TryRecvError::Empty) => break,
            }
        }
        if let Some(image) = image {
            if let Some(texture) = &mut self.image {
                texture.set(image, egui::TextureOptions::LINEAR);
            } else {
                self.image =
                    Some(ctx.load_texture("local-video", image, egui::TextureOptions::LINEAR));
            }
        }
        if !clip.play && clip.shown != 0 {
            self.stop();
            return;
        }
        if clip.play && clip.shown > 0 && clip.sound.is_none() && !clip.sound_pending {
            clip.epoch.get_or_insert(now);
        }
        if let Some(at) = clip.epoch {
            self.cursor = (clip.origin + at.elapsed().as_secs_f64()).min(clip.end);
        }
        if self.cursor >= clip.end && clip.play {
            let more = clip.end < movie.seconds;
            self.stop();
            if more {
                self.start(movie, true);
            }
        } else if ended && (clip.shown == 0 || !clip.play || self.message.is_some()) {
            self.stop();
        } else if clip.last_frame.elapsed() > WAIT && clip.shown < target && !ended {
            self.message = Some("Le lecteur vidéo ne répond plus.".into());
            self.stop();
        }
        if self.clip.is_some() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }

    pub(super) fn panel(&mut self, ui: &mut egui::Ui, movie: &Movie) {
        if !self.opened {
            self.opened = true;
            self.start(movie, false);
        }
        self.tick(movie, ui.ctx());
        ui.horizontal(|ui| {
            let playing = self.play();
            if ui
                .button(if playing {
                    "Pause"
                } else {
                    label(ui.ctx(), "Lire", "Play")
                })
                .clicked()
            {
                if playing {
                    self.stop();
                } else {
                    if self.cursor >= movie.seconds {
                        self.cursor = 0.;
                    }
                    self.start(movie, true);
                }
            }
            ui.label(format!("{:.1} / {:.1} s", self.cursor, movie.seconds));
            if movie.sound {
                let mut audio = !self.muted;
                if ui.checkbox(&mut audio, "Audio").changed() {
                    self.muted = !audio;
                    if playing {
                        self.start(movie, true);
                    }
                }
            }
        });
        let seek =
            ui.add(egui::Slider::new(&mut self.cursor, 0. ..=movie.seconds).show_value(false));
        #[cfg(test)]
        ui.data_mut(|d| d.insert_temp(egui::Id::unique("files-video-seek"), seek.rect));
        if seek.drag_started() {
            self.resume_seek = self.play();
            self.stop();
        }
        if seek.drag_stopped() || seek.changed() && !seek.dragged() && !seek.drag_started() {
            let play = self.resume_seek || self.play();
            self.resume_seek = false;
            self.start(movie, play);
        }
        if let Some(message) = &self.message {
            ui.colored_label(crate::WARN, message);
        }
        if let Some(image) = &self.image {
            let size = image.resolution_vec2();
            let ratio = (ui.available_width() / size.x)
                .min(ui.available_height() / size.y)
                .max(0.02);
            ui.add(egui::Image::new((image.id(), size * ratio)));
        } else if self.clip.is_some() {
            ui.spinner();
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
impl Player {
    pub(super) fn advancing(&self) -> bool {
        self.clip
            .as_ref()
            .is_some_and(|clip| clip.epoch.is_some() && clip.shown > 2)
    }
}
