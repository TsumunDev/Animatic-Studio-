use std::{
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread,
};

const MAX_WAV_BYTES: usize = 640 * 1024;
const MAX_SECONDS: usize = 3;
const QUEUE_SIZE: usize = 8;

// The pipe carries only canonical PCM WAV data. Zero stops the current cue.
const PLAYER_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$reader = [IO.BinaryReader]::new([Console]::OpenStandardInput())
$player = [System.Media.SoundPlayer]::new()
$stream = $null
try {
    while ($true) {
        try { $length = $reader.ReadInt32() } catch [IO.EndOfStreamException] { break }
        if ($length -lt 0 -or $length -gt 655360) { break }
        $player.Stop()
        $player.Stream = $null
        if ($null -ne $stream) { $stream.Dispose(); $stream = $null }
        if ($length -eq 0) { continue }
        $bytes = $reader.ReadBytes($length)
        if ($bytes.Length -ne $length) { break }
        $stream = [IO.MemoryStream]::new($bytes, $false)
        $player.Stream = $stream
        $player.Play()
    }
} finally {
    $player.Stop()
    $player.Dispose()
    if ($null -ne $stream) { $stream.Dispose() }
    $reader.Dispose()
}
"#;

#[derive(Default)]
pub(super) struct Audio {
    worker: Option<Worker>,
}

impl Audio {
    pub(super) fn prepare(&mut self) -> Result<(), String> {
        if self.worker.is_none() {
            self.worker = Some(Worker::start(powershell()?)?);
        }
        self.error().map_or(Ok(()), Err)
    }

    pub(super) fn error(&self) -> Option<String> {
        self.worker.as_ref().and_then(Worker::error)
    }

    pub(super) fn trigger(&mut self, project: &Path, track: u8, file: &str) -> Result<(), String> {
        if track > 2 || (!file.is_empty() && !valid_name(file)) {
            return Err("Repère sonore invalide.".into());
        }
        self.prepare()?;
        let worker = self.worker.as_ref().ok_or_else(unavailable)?;
        worker
            .send
            .try_send(Message::Play(Cue {
                project: project.to_path_buf(),
                track,
                file: file.into(),
                generation: worker.generation.load(Ordering::Acquire),
            }))
            .map_err(|error| match error {
                mpsc::TrySendError::Full(_) => "Trop de repères sonores rapprochés.".into(),
                mpsc::TrySendError::Disconnected(_) => worker.error().unwrap_or_else(unavailable),
            })
    }

    pub(super) fn stop(&mut self) {
        if let Some(worker) = &self.worker {
            worker.generation.fetch_add(1, Ordering::AcqRel);
            // If the queue is full, any pending message wakes the worker.
            let _ = worker.send.try_send(Message::Wake);
            if worker.error().is_some() {
                self.worker = None;
            }
        }
    }
}

struct Cue {
    project: PathBuf,
    track: u8,
    file: String,
    generation: u64,
}

enum Message {
    Play(Cue),
    Wake,
}

#[derive(Default)]
struct Process {
    child: Option<Child>,
    closed: bool,
    failed: bool,
}

struct Worker {
    send: SyncSender<Message>,
    generation: Arc<AtomicU64>,
    process: Arc<Mutex<Process>>,
}

impl Worker {
    fn start(executable: PathBuf) -> Result<Self, String> {
        let (send, receive) = mpsc::sync_channel(QUEUE_SIZE);
        let generation = Arc::new(AtomicU64::default());
        let process = Arc::new(Mutex::new(Process::default()));
        let worker_generation = Arc::clone(&generation);
        let worker_process = Arc::clone(&process);
        thread::Builder::new()
            .name("geonexis-cue-audio".into())
            .spawn(move || {
                let result = run(&executable, receive, &worker_generation, &worker_process);
                if let Ok(mut process) = worker_process.lock() {
                    process.failed = result.is_err();
                    if let Some(mut child) = process.child.take() {
                        let _ = child.kill();
                    }
                }
            })
            .map_err(|_| unavailable())?;
        Ok(Self {
            send,
            generation,
            process,
        })
    }

    fn error(&self) -> Option<String> {
        let Ok(mut process) = self.process.lock() else {
            return Some(unavailable());
        };
        let exited = process
            .child
            .as_mut()
            .is_some_and(|child| !matches!(child.try_wait(), Ok(None)));
        (process.failed || exited).then(unavailable)
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
        if let Ok(mut process) = self.process.lock() {
            process.closed = true;
            if let Some(mut child) = process.child.take() {
                let _ = child.kill();
            }
        }
    }
}

fn unavailable() -> String {
    "Le lecteur des sons témoins est indisponible.".into()
}

#[cfg(windows)]
fn powershell() -> Result<PathBuf, String> {
    let system = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .ok_or_else(unavailable)?;
    if !local_path(&system) {
        return Err(unavailable());
    }
    Ok(system.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
}

#[cfg(not(windows))]
fn powershell() -> Result<PathBuf, String> {
    Err(unavailable())
}

fn run(
    executable: &Path,
    receive: Receiver<Message>,
    generation: &AtomicU64,
    process: &Mutex<Process>,
) -> io::Result<()> {
    let mut child = crate::backend::quiet_command(executable)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            PLAYER_SCRIPT,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let stdin = child.stdin.take();
    {
        let mut state = process.lock().map_err(|_| io::ErrorKind::Other)?;
        if state.closed {
            let _ = child.kill();
            return Ok(());
        }
        state.child = Some(child);
    }
    let mut pipe = stdin.ok_or(io::ErrorKind::BrokenPipe)?;
    let mut previous_generation = 0;
    for message in receive {
        let current = generation.load(Ordering::Acquire);
        if current != previous_generation {
            write_cue(&mut pipe, &[])?;
            previous_generation = current;
        }
        if let Message::Play(cue) = message
            && cue.generation == current
        {
            let wave = if cue.file.is_empty() {
                click(cue.track)
            } else {
                load_clip(&cue.project, &cue.file).unwrap_or_else(|| click(cue.track))
            };
            if generation.load(Ordering::Acquire) == current {
                write_cue(&mut pipe, &wave)?;
            }
        }
    }
    Ok(())
}

fn write_cue(pipe: &mut ChildStdin, wave: &[u8]) -> io::Result<()> {
    pipe.write_all(&(wave.len() as u32).to_le_bytes())?;
    pipe.write_all(wave)
}

fn valid_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    if !(5..=100).contains(&bytes.len())
        || !bytes[0].is_ascii_alphanumeric()
        || !bytes[bytes.len() - 4..].eq_ignore_ascii_case(b".wav")
        || !bytes
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || b"_-. ".contains(c))
    {
        return false;
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !matches!(
            stem.as_bytes(),
            [b'C', b'O', b'M', b'0'..=b'9'] | [b'L', b'P', b'T', b'0'..=b'9']
        )
}

#[cfg(windows)]
fn local_path(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    path.is_absolute()
        && matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
}

#[cfg(not(windows))]
fn local_path(path: &Path) -> bool {
    path.is_absolute()
}

fn reparse(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    metadata.is_symlink()
}

fn load_clip(project: &Path, name: &str) -> Option<Vec<u8>> {
    if !local_path(project) || !valid_name(name) {
        return None;
    }
    let project = project.canonicalize().ok()?;
    if !local_path(&project) {
        return None;
    }
    let audio = project.join("audio");
    let metadata = audio.symlink_metadata().ok()?;
    if !metadata.is_dir() || reparse(&metadata) {
        return None;
    }
    let path = audio.join(name);
    let metadata = path.symlink_metadata().ok()?;
    if !metadata.is_file() || reparse(&metadata) || metadata.len() > MAX_WAV_BYTES as u64 {
        return None;
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = options.open(path).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || reparse(&metadata) {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_WAV_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    normalize_wave(&bytes)
}

fn le16(bytes: &[u8]) -> u16 {
    u16::from_le_bytes([bytes[0], bytes[1]])
}

fn le32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

fn normalize_wave(bytes: &[u8]) -> Option<Vec<u8>> {
    if !(12..=MAX_WAV_BYTES).contains(&bytes.len())
        || &bytes[..4] != b"RIFF"
        || &bytes[8..12] != b"WAVE"
        || le32(&bytes[4..8]) as usize != bytes.len() - 8
    {
        return None;
    }
    let mut format = None;
    let mut samples = None;
    let mut rest = &bytes[12..];
    while !rest.is_empty() {
        let header = rest.get(..8)?;
        let size = le32(&header[4..]) as usize;
        let end = 8usize.checked_add(size)?;
        let chunk = rest.get(8..end)?;
        rest = rest.get(end.checked_add(size % 2)?..)?;
        match &header[..4] {
            b"fmt " if format.is_none() && chunk.len() >= 16 => format = Some(chunk),
            b"data" if samples.is_none() => samples = Some(chunk),
            b"fmt " | b"data" => return None,
            _ => {}
        }
    }
    let format = format?;
    let samples = samples?;
    let channels = le16(&format[2..]);
    let rate = le32(&format[4..]);
    let bits = le16(&format[14..]);
    if le16(format) != 1
        || !(1..=2).contains(&channels)
        || !(8_000..=48_000).contains(&rate)
        || !matches!(bits, 8 | 16)
    {
        return None;
    }
    let frame = channels * (bits / 8);
    let bytes_per_second = rate * u32::from(frame);
    if le32(&format[8..]) != bytes_per_second
        || le16(&format[12..]) != frame
        || samples.is_empty()
        || !samples.len().is_multiple_of(usize::from(frame))
        || samples.len() > bytes_per_second as usize * MAX_SECONDS
    {
        return None;
    }
    Some(wav(channels, rate, bits, samples))
}

fn wav(channels: u16, rate: u32, bits: u16, data: &[u8]) -> Vec<u8> {
    let frame = channels * (bits / 8);
    let pad = data.len() % 2;
    let mut wave = Vec::with_capacity(44 + data.len() + pad);
    wave.extend_from_slice(b"RIFF");
    wave.extend_from_slice(&((36 + data.len() + pad) as u32).to_le_bytes());
    wave.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0");
    wave.extend_from_slice(&channels.to_le_bytes());
    wave.extend_from_slice(&rate.to_le_bytes());
    wave.extend_from_slice(&(rate * u32::from(frame)).to_le_bytes());
    wave.extend_from_slice(&frame.to_le_bytes());
    wave.extend_from_slice(&bits.to_le_bytes());
    wave.extend_from_slice(b"data");
    wave.extend_from_slice(&(data.len() as u32).to_le_bytes());
    wave.extend_from_slice(data);
    if pad != 0 {
        wave.push(0);
    }
    wave
}

fn click(track: u8) -> Vec<u8> {
    const RATE: u32 = 24_000;
    const FRAMES: usize = 2_400;
    let frequency = [660.0, 990.0, 330.0][usize::from(track)];
    let mut samples = Vec::with_capacity(FRAMES * 2);
    for index in 0..FRAMES {
        let t = index as f32 / RATE as f32;
        let fade_in = (index as f32 / 96.0).min(1.0);
        let fade_out = 1.0 - index as f32 / FRAMES as f32;
        let sample = (std::f32::consts::TAU * frequency * t).sin() * fade_in * fade_out * 4_000.0;
        samples.extend_from_slice(&(sample as i16).to_le_bytes());
    }
    wav(1, RATE, 16, &samples)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scratch_audio_accepts_only_flat_wav_names() {
        assert!(valid_name("Door 01.WAV"));
        for name in [
            "",
            ".wav",
            "../a.wav",
            r"a\b.wav",
            "AUX.wav",
            "COM1.x.wav",
            "x.wav:alt.wav",
            "x.mp3",
        ] {
            assert!(!valid_name(name), "{name}");
        }
    }

    #[test]
    fn pcm_round_trip_and_malformed_sources() {
        for wave in [
            click(0),
            click(1),
            click(2),
            wav(1, 8000, 8, &[1, 2, 3]),
            wav(2, 48000, 16, &[0; 16]),
        ] {
            assert_eq!(normalize_wave(&wave), Some(wave.clone()));
            assert!(normalize_wave(&wave[..wave.len() - 1]).is_none());
        }
        let mut bad = click(0);
        bad[40..44].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(normalize_wave(&bad).is_none());
        assert!(normalize_wave(&wav(1, 8000, 8, &vec![0; 24001])).is_none());
        assert!(normalize_wave(&wav(2, 8000, 16, &[0; 3])).is_none());
    }
}
