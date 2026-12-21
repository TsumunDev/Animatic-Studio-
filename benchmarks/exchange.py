"""Worker for the native review menu. Receive only the requested native 3D frames."""
from contextlib import ExitStack
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile
import wave

if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parent))

from check_review import check_manifest, conform, read, require, verify
from check_plate import check
from check_sound import prepare


def packet(stream):
    prefix = stream.read(4)
    require(len(prefix) == 4, "Interrupted capture")
    length, = struct.unpack("<I", prefix)
    require(33 <= length <= 2 << 20, "Frame size")
    data = stream.read(length)
    require(len(data) == length and data.startswith(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")
            and all(1 <= side <= 640 for side in struct.unpack_from(">II", data, 16)), "Frame data")
    return data


def tool(name):
    if name in ("ffmpeg", "ffprobe"):
        path = shutil.which(name)
        require(path is not None, "Missing " + name)
        return Path(path).resolve(strict=True)
    path = Path(os.environ["ProgramFiles"]) / "ArtCraft" / name / (name.lower() + "-cli.exe")
    require(path.is_file(), "Missing " + name)
    return path


STEMS = ("Voix", "Effets", "Ambiance", "Mix")


def receive_audio(stream, tmp, frames):
    with ExitStack() as stack:
        tracks = []
        for name in STEMS:
            track = stack.enter_context(wave.open(str(tmp / (name + ".wav")), "wb"))
            track.setparams((2, 2, 48000, frames * 2000, "NONE", "PCM"))
            tracks.append(track)
        for _ in range(frames):
            for track in tracks:
                pcm = stream.read(8000)
                require(len(pcm) == 8000, "Interrupted audio")
                track.writeframesraw(pcm)


def encode(stream, shots, tmp, destination, film, scratch=False):
    encoder = tool("ffmpeg")
    probe = tool("ffprobe")
    if film:
        tool("FilmCraft")
    total = sum(s["frames"] for s in shots)
    if scratch:
        require(0 < total <= 14400, "Invalid audio duration")
        receive_audio(stream, tmp, total)
    # Keep one delivery aspect. Fit portrait and wide shots without stretching.
    aspect = shots[0]["camera"]["view"]["aspect"]
    w, h = (360, 640) if aspect < 1 else (640, 360)
    scale = (f"scale={w}:{h}:force_original_aspect_ratio=decrease:force_divisible_by=2,"
             f"pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,setsar=1,format=yuv420p")
    clips = []
    used = 0
    for i, shot in enumerate(shots):
        clip = tmp / f"clip{i}.mp4"
        cmd = [encoder, "-v", "error", "-n", "-f", "image2pipe", "-framerate", "24", "-c:v",
               "png", "-i", "pipe:0", "-an", "-vf", scale, "-c:v", "libx264", "-threads", "4",
               "-preset", "veryfast", "-crf", "16", "-bf", "0", "-movflags", "+faststart", str(clip)]
        with subprocess.Popen(cmd, stdin=subprocess.PIPE, stderr=subprocess.DEVNULL) as proc:
            try:
                for _ in range(shot["frames"]):
                    proc.stdin.write(packet(stream))
                proc.stdin.close()
                require(proc.wait(timeout=45) == 0, "Encoder")
            finally:
                if proc.poll() is None:
                    proc.kill()
        used += clip.stat().st_size
        require(used <= 512 << 20, "Preview limit")
        clips.append(clip)
    require(stream.read(1) == b"", "Unexpected extra frame")
    destination.mkdir(exist_ok=False)
    (tmp / "clips.txt").write_text("".join(f"file '{p.name}'\n" for p in clips), encoding="ascii")
    movie = destination / "Animatique.mp4"
    streams = ["-c", "copy"]
    if scratch:
        streams = ["-i", "Mix.wav", "-map", "0:v:0", "-map", "1:a:0", "-c:v", "copy",
                   "-c:a", "aac", "-b:a", "192k", "-movie_timescale", "48000"]
    subprocess.run([encoder, "-v", "error", "-n", "-f", "concat", "-safe", "1",
                    "-i", "clips.txt", *streams, "-movflags", "+faststart", str(movie)],
                   cwd=tmp, timeout=60, check=True)
    if scratch:
        audio = json.loads(subprocess.check_output([probe, "-v", "error", "-select_streams", "a:0",
            "-show_entries", "stream=sample_rate,channels,start_pts,duration_ts,time_base",
            "-of", "json", str(movie)], timeout=30))["streams"][0]
        require(audio["time_base"] == "1/48000" and int(audio["sample_rate"]) == 48000
                and audio["channels"] == 2 and audio["start_pts"] == 0
                and audio["duration_ts"] == total * 2000, "Invalid scratch clock")
        for name in STEMS:
            path = destination / (name + ".wav")
            with (tmp / path.name).open("rb") as source, path.open("xb") as target:
                shutil.copyfileobj(source, target)
            with wave.open(str(path), "rb") as track:
                require(track.getparams()[:4] == (2, 2, 48000, total * 2000), "Invalid stem")
    info = subprocess.check_output([probe, "-v", "error", "-select_streams", "v:0", "-show_entries",
                                    "stream=nb_frames,avg_frame_rate,duration_ts,time_base", "-of", "json",
                                    str(movie)], timeout=30)
    v = json.loads(info)["streams"][0]
    require(int(v["nb_frames"]) == total and v["avg_frame_rate"] == "24/1", "Master cadence")
    if film:
        conform(tool("FilmCraft"), destination.parent, destination / "FilmCraft", clips,
                probe=probe, handles=[0]*len(shots), stage=True)
        verify(destination / "FilmCraft")


def exchange(mode, review, name, key, shot_id, stream):
    require(mode in ("film", "movie", "effects", "sound", "scratch", "stems"), "Mode")
    require(name.startswith(mode + "-") and name[len(mode)+1:].isdigit(), "Output name")
    review = review.resolve(strict=True)
    original = read(review / "plans.json", 16 << 20)
    require(hashlib.sha256(original).hexdigest() == key, "Changed review")
    shots, _ = check_manifest(review, [])
    dest = review / name
    with tempfile.TemporaryDirectory(prefix="gx-preview-") as directory:
        tmp = Path(directory).resolve()
        if mode in ("film", "movie", "scratch"):
            encode(stream, shots, tmp, dest, mode == "film", mode == "scratch")
        elif mode == "stems":
            cli = tool("SoundCraft")
            frames = sum(s["frames"] for s in shots)
            require(0 < frames <= 14400, "Invalid audio duration")
            receive_audio(stream, tmp, frames)
            require(stream.read(1) == b"", "Unexpected extra audio")
            prepare(cli, review, dest, stems=tmp)
        elif mode == "effects":
            tool("EffectCraft")
            tool("ffmpeg")
            shot, = (s for s in shots if s["id"] == shot_id)
            require(shot["frames"] <= 600, "Plate too long")
            total = 0
            for i in range(shot["blender_first"], shot["blender_last"]+1):
                data = packet(stream)
                total += len(data)
                require(total <= 512 << 20, "Plate size limit")
                (tmp / f"image-{i:04}.png").write_bytes(data)
            require(stream.read(1) == b"", "Unexpected extra frame")
            check(tool("EffectCraft"), tool("ffmpeg"), review, shot_id, tmp, dest)
        else:
            prepare(tool("SoundCraft"), review, dest)
    require(read(review / "plans.json", 16 << 20) == original, "Review changed during export")
    with (dest / "livraison.json").open("x", encoding="utf-8") as file:
        json.dump({"review_sha256": key, "mode": mode, "shot": shot_id,
                   "source": {"stems": "audio", "sound": "timing", "scratch": "stage+audio"}.get(mode, "stage")}, file)


if __name__ == "__main__":
    mode, folder, name, key, selected = sys.argv[1:]
    exchange(mode, Path(folder), name, key, int(selected), sys.stdin.buffer)
