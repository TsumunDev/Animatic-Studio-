"""Conform a trusted local Animatic Studio review in a new headless FilmCraft project."""
import argparse
import hashlib
from fractions import Fraction
import json
from pathlib import Path
import struct
import subprocess


def require(condition, message):
    if not condition:
        raise ValueError(message)


def read(path, limit):
    require(path.is_file() and not path.is_symlink() and path.resolve() == path,
            f"Expected an ordinary local file: {path.name}")
    with path.open("rb") as stream:
        data = stream.read(limit + 1)
    require(0 < len(data) <= limit, f"Unexpected size: {path.name}")
    return data


def tc(frame):
    return ":".join(f"{n:02}" for n in
                    (frame // 86400, frame // 1440 % 60, frame // 24 % 60, frame % 24))


def check_manifest(review, images):
    manifest = json.loads(read(review / "plans.json", 16 << 20))
    shots = manifest["shots"]
    require(manifest["version"] == 1 and manifest["fps"] == 24 and
            0 < len(shots) <= 160 and (not images or len(shots) == len(images)), "Expected one asset per 24 fps shot")
    audio = manifest.get("audio_timeline")
    if audio is not None:
        require(audio == {"sample_rate": 48000, "samples_per_frame": 2000,
                          "samples": manifest["frames"] * 2000}, "Invalid audio timeline")
    cursor = 0
    edl = "TITLE: ANIMATIC STUDIO\nFCM: NON-DROP FRAME\n\n"
    for i, shot in enumerate(shots, 1):
        reel = f"GX{i:06}"
        trim, length = shot["trim"], shot["frames"]
        require(type(trim) is int and type(length) is int and 0 <= trim <= 864000
                and 0 < length <= 864000, "Invalid source range")
        end = cursor + length
        require(shot["reel"] == reel and shot["in"] == cursor and
                shot["out_exclusive"] == end and shot["blender_first"] == cursor + 1
                and shot["blender_last"] == end, f"Inconsistent cut at {reel}")
        if audio is not None:
            require(type(shot["id"]) is int and 0 < shot["id"] < 2**64
                    and type(shot["sample_in"]) is int and shot["sample_in"] == cursor * 2000
                    and type(shot["sample_out_exclusive"]) is int and shot["sample_out_exclusive"] == end * 2000
                    and len(shot["cues"]) <= 12
                    and all(type(c["frame"]) is int and 0 <= c["frame"] < 28800
                            and type(c["sample"]) is int and c["sample"] == c["frame"] * 2000
                            and type(c["locked"]) is bool and
                            c["inside_shot"] == (cursor <= c["frame"] < end)
                            and c["inside_edit"] == (0 <= c["frame"] < manifest["frames"])
                            for c in shot["cues"]), "Inconsistent audio timing")
        edl += (f"{i:03}  {reel} V     C        {tc(trim)} {tc(trim + length)} "
                f"{tc(cursor)} {tc(end)}\n\n")
        cursor = end
    source_edl = read(review / "montage.edl", 65536)
    legacy_edl = edl.replace("TITLE: ANIMATIC STUDIO", "TITLE: GEONEXIS", 1)
    require(cursor == manifest["frames"] and cursor <= 14400 and
            source_edl in (edl.encode("ascii"), legacy_edl.encode("ascii")),
            "The video EDL and manifest differ")
    return shots, edl


def plate_path(review, shot):
    plate = shot.get("stage_still")
    require(isinstance(plate, dict), "Create a review with stage images or supply every still")
    frame, n, camera, revision = shot["in"], shot["id"], shot["camera"]["id"], shot["camera"]["revision"]
    require(all(type(v) is int and 0 <= v < 2**64 for v in (frame, n, camera, revision)),
            "Invalid stage frame identity")
    name = f"P{n:02}-f{frame}-cam{camera}-r{revision}.png"
    require(plate["file"] == name and plate["shot_id"] == n and plate["frame"] == frame and
            plate["camera_id"] == camera and plate["camera_revision"] == revision, "Mismatched stage image")
    return review / name


def proxy_edl(shots, handles):
    require(len(shots) == len(handles), "Select one proxy and lead-in per shot")
    edl = "TITLE: ANIMATIC STUDIO\nFCM: NON-DROP FRAME\n\n"
    for i, (shot, lead) in enumerate(zip(shots, handles), 1):
        require(type(lead) is int and 0 <= lead <= 14400, "Invalid proxy lead-in")
        start = shot["trim"] + lead
        end = start + shot["frames"]
        require(end <= 14400, "Proxy range exceeds ten minutes")
        edl += (f"{i:03}  {shot['reel']} V     C        {tc(start)} {tc(end)} "
                f"{tc(shot['in'])} {tc(shot['out_exclusive'])}\n\n")
    return edl


def verify_proxy(probe, path, required):
    # Probe only the bounded local copy. Decode timestamps to reject variable cadence.
    cmd = [probe, "-v", "error", "-protocol_whitelist", "file", "-f", "mov",
           "-read_intervals", "%+#14401", "-show_entries",
           "stream=codec_name,codec_type,width,height,time_base,nb_frames,start_pts,avg_frame_rate:"
           "frame=best_effort_timestamp", "-of", "json", str(path)]
    result = subprocess.run(cmd, check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=60)
    require(not result.stderr, "Proxy decode error")
    data = json.loads(result.stdout)
    streams = data["streams"]
    require(len(streams) == 1, "Use a video-only proxy")
    stream = streams[0]
    require(stream["codec_type"] == "video" and stream["codec_name"] == "h264"
            and 0 < stream["width"] <= 1920 and 0 < stream["height"] <= 1920
            and stream["start_pts"] == 0 and Fraction(stream["avg_frame_rate"]) == 24,
            "Expected a 24 fps H.264 video-only proxy starting at zero")
    frames = data["frames"]
    tick = Fraction(stream["time_base"])
    require(required <= len(frames) == int(stream["nb_frames"]) <= 14400
            and all(f["best_effort_timestamp"] * tick * 24 == i for i, f in enumerate(frames)),
            "Short, incomplete or irregular proxy")


def conform(cli, review, output, images, *, probe=None, handles=None, stage=False):
    shots, edl = check_manifest(review, images)
    moving = probe is not None
    if moving:
        require(images and len(images) == len(shots), "Select one moving proxy per shot")
        # A fresh GPU capture already starts at the shot in point. A linked PNG trim
        # only applies when explicitly conforming the original media.
        if stage:
            shots = [dict(shot, trim=0) for shot in shots]
        edl = proxy_edl(shots, handles)
    elif not images:
        images = [plate_path(review, s) for s in shots]
    output.mkdir(exist_ok=False)
    source = output / "montage.edl"
    source.write_bytes(edl.encode("ascii"))
    project = output / "Revue.fcproj"

    def run(*args, commands=None):
        data = None if commands is None else "".join(json.dumps(c) + "\n" for c in commands)
        return subprocess.run([cli, *args], input=data, text=True, encoding="utf-8",
                              cwd=output, check=True, timeout=90, stdout=subprocess.PIPE).stdout

    # Import only the reconstructed, fixed-format EDL. Never forward a project-supplied path.
    commands = [{"id": "file.import", "params": {"paths": [str(source)]}}]
    paths = []
    for i, (shot, image) in enumerate(zip(shots, images), 1):
        blob = read(image, (64 if moving else 2) << 20)
        if moving:
            require(image.suffix.lower() == ".mp4" and blob[4:8] == b"ftyp", "Expected a local MP4")
            dest = output / (shot["reel"] + ".mp4")
        else:
            require(blob.startswith(b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR")
                    and len(blob) > 24 and all(0 < d <= 1024 for d in struct.unpack_from(">II", blob, 16)),
                    "Expected a small storyboard PNG")
            if "stage_still" in shot:
                plate_path(review, shot)
                plate = shot["stage_still"]
                require(hashlib.sha256(blob).hexdigest() == plate["sha256"]
                        and list(struct.unpack_from(">II", blob, 16)) == plate["size"],
                        "Changed or misassigned stage image")
            dest = output / (shot["reel"] + ".png")
        with dest.open("xb") as file:
            file.write(blob)
        if moving:
            verify_proxy(probe, dest, handles[i-1] + shot["trim"] + shot["frames"])
        paths.append(dest)
        commands.append({"id": "media.relink", "params": {
            "item": i, "path": str(dest), "force": True, "relinkOthers": False}})
    commands.extend({"id": name} for name in
                    ("edit.selectAll", "clip.scaleToFrameSize", "edit.deselectAll"))
    results = [json.loads(row) for row in
               run("--save-as", project, "run", "-", commands=commands).splitlines()]
    require(len(results) == len(commands) and all(r["ok"] for r in results),
            "FilmCraft did not apply every command")
    for i, path in enumerate(paths, 1):
        require(results[i]["result"]["relinked"] == [{"item": i, "path": str(path)}],
                "Unexpected media assignment")
    require(not results[len(shots)]["result"]["remaining"], "Some shots are offline")
    seq = json.loads(run("--project", project, "inspect", "sequence"))
    clips = seq["video"][0]["items"]
    require(seq["settings"]["frame_rate"] == {"num": 24, "den": 1}
            and len(clips) == len(shots) and seq["durationFrames"] == shots[-1]["out_exclusive"],
            "Unexpected sequence")
    for i, (shot, clip) in enumerate(zip(shots, clips), 1):
        require(clip["item"] == i and clip["startFrame"] == shot["in"]
                and clip["endFrame"] == shot["out_exclusive"]
                and clip["durationFrames"] == shot["frames"], "FilmCraft cut drift")
        if moving:
            source_frame = shot["trim"] + handles[i-1]
            require(clip["sourceIn"] * shot["frames"] == source_frame * clip["duration"]
                    and clip["sourceOut"] == clip["sourceIn"] + clip["duration"]
                    and clip["speed"] == 1 and not clip["reverse"], "FilmCraft source trim drift")
    hashes = {p.name: hashlib.sha256(read(p, 64 << 20)).hexdigest()
              for p in [project, source, *paths]}
    with (output / "empreintes.json").open("x", encoding="utf-8") as file:
        json.dump(hashes, file, indent=2)
    print(f"Checked {len(clips)} clips, {seq['durationFrames']} frames at 24 fps")


def verify(output):
    hashes = json.loads(read(output / "empreintes.json", 65536))
    require(isinstance(hashes, dict) and 3 <= len(hashes) <= 162, "Invalid file list")
    names = ["Revue.fcproj", "montage.edl"]
    suffix = "mp4" if "GX000001.mp4" in hashes else "png"
    names.extend(f"GX{i:06}.{suffix}" for i in range(1, len(hashes) - 1))
    require(set(names) == set(hashes), "Unexpected file list")
    changed = [name for name in names
               if hashlib.sha256(read(output / name, 64 << 20)).hexdigest() != hashes[name]]
    require(not changed, "Preserve local edits to " + ", ".join(changed))
    print("Review unchanged since handoff")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    check = commands.add_parser("verify")
    check.add_argument("output", type=Path)
    create = commands.add_parser("create")
    for name in ("cli", "review", "output"):
        create.add_argument(name, type=Path)
    create.add_argument("images", type=Path, nargs="*")
    moving = commands.add_parser("moving")
    for name in ("cli", "review", "output", "probe"):
        moving.add_argument(name, type=Path)
    moving.add_argument("--clip", nargs=2, metavar=("PROXY", "LEAD_FRAMES"), action="append", required=True)
    args = parser.parse_args()
    if args.action == "verify":
        verify(args.output.resolve(strict=True))
    elif args.action == "moving":
        conform(args.cli.resolve(strict=True), args.review.resolve(strict=True), args.output.absolute(),
                [Path(path).absolute() for path, _ in args.clip], probe=args.probe.resolve(strict=True),
                handles=[int(lead) for _, lead in args.clip])
    else:
        conform(args.cli.resolve(strict=True), args.review.resolve(strict=True),
                args.output.absolute(), [p.absolute() for p in args.images])
