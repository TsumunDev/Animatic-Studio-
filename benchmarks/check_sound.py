"""Create an isolated SoundCraft spotting session from a Animatic Studio review."""
import argparse
from collections import Counter
import json
from pathlib import Path
import subprocess

from check_review import check_manifest, read, require

TRACKS = ("Voix", "Effets", "Ambiance")


def label(text):
    require(isinstance(text, str) and len(text) <= 480, "Invalid marker name")
    return " ".join(text.split())[:72]


def markers(review):
    # Check the EDL and JSON together before consuming any timing data.
    shots, _ = check_manifest(review, [])
    doc = json.loads(read(review / "plans.json", 16 << 20))
    require(doc["shots"] == shots and doc.get("audio_timeline") == {
        "sample_rate": 48000, "samples_per_frame": 2000, "samples": doc["frames"] * 2000},
        "Recreate a 48 kHz review")
    require(doc["frames"] == shots[-1]["out_exclusive"] <= 14400, "Invalid sequence length")
    end = doc["frames"] * 2000
    for shot in shots:
        require(type(shot["id"]) is int and 0 < shot["id"] < 2**64, "Invalid shot")
        code = f"P{shot['id']:02}"
        yield (code + " " + label(shot["action"])).strip(), shot["sample_in"], shot["sample_out_exclusive"], 1
        for cue in shot["cues"]:
            track, pos = cue["track"], cue["sample"]
            require(track in TRACKS and type(pos) is int and 0 <= pos < end,
                    "Resolve out-of-edit sound cues before creating a session")
            mode = "fixe" if cue["locked"] else "relatif"
            yield f"{code} · {track} · {mode} · {label(cue['label'])}".strip(), pos, pos, 2 + TRACKS.index(track)
    for mark in doc["markers"]:
        require(type(mark["at"]) is int and 0 <= mark["at"] < doc["frames"], "Invalid scene marker")
        pos = mark["at"] * 2000
        yield label(mark["name"]) or "Repère", pos, pos, 5


def prepare(cli, review, output, stems=None):
    entries = list(markers(review))
    require(0 < len(entries) <= 999, "Use a shorter cue list")
    tracks = [{"kind": "audio", "name": name, "timebase": "samples",
               "format": "mono" if name == "Voix" and stems is None else "stereo"} for name in TRACKS]
    commands = [("session.new", {"name": "Animatic Studio", "sample_rate": 48000, "template": "blank"}),
                ("setup.session", {"frame_rate": "24", "timecode_start": 0}),
                ("track.new", {"rows": tracks})]
    for name, start, end, ruler in entries:
        params = dict(name=name, ruler=ruler)
        if end == start:
            params.update(kind="marker", at=start)
        else:
            params.update(kind="selection", start=start, end=end)
        commands.append(("markers.add", params))
    if stems is not None:
        for track in TRACKS:
            source = (stems / (track + ".wav")).resolve(strict=True)
            commands.append(("file.import_audio", {"path": str(source), "track": track,
                                                   "at": 0, "new_tracks": False}))
    # A new directory owns all outputs. Project-supplied WAV paths never reach the host.
    output.mkdir(exist_ok=False)
    script = (output if stems is None else stems) / "reperes.txt"
    session = output / "Reperes.scraft"
    with script.open("x", encoding="utf-8") as stream:
        for command, args in commands:
            stream.write(command + " " + json.dumps(args, ensure_ascii=True) + "\n")

    def run(*args):
        return subprocess.run([cli, *args], check=True, timeout=60, cwd=output,
                              stdout=subprocess.PIPE).stdout

    run("script", script, "--save", session)
    current = json.loads(run("run", "--in", session, "--inspect", "--compact"))
    require(current["sample_rate"] == 48000 and current["frame_rate"] == "24"
            and [track["name"] for track in current["tracks"]] == list(TRACKS), "Wrong session setup")
    observed = Counter((item["name"], item["start"], item["end"]) for item in current["markers"])
    require(observed == Counter((name, start, end) for name, start, end, _ in entries),
            "Review the reopened cue positions")
    if stems is not None:
        samples = json.loads(read(review / "plans.json", 16 << 20))["audio_timeline"]["samples"]
        sources = {item["id"]: item for item in current["sources"]}
        require(len(sources) == 3, "Missing scratch files")
        for track in current["tracks"]:
            clip, = track["clips"]
            source = sources[clip["source"]]
            require(clip["start"] == clip["offset"] == 0 and clip["end"] == samples
                    and source["loaded"] and source["frames"] == samples
                    and source["channels"] == 2 and source["name"] == track["name"]
                    and Path(source["path"]) == Path("Audio Files") / (track["name"] + ".wav"),
                    "Check the reopened audio position and source")
    print(f"Verified {len(entries)} locations, 3 tracks at 24 fps and 48 kHz")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("cli", "review", "output"):
        parser.add_argument(key, type=Path)
    options = parser.parse_args()
    prepare(options.cli.resolve(strict=True), options.review.resolve(strict=True), options.output.absolute())
