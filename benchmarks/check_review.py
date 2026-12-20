"""Conform a trusted local Geonexis still review in a new headless FilmCraft project."""
import argparse
import hashlib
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
            0 < len(shots) == len(images) <= 160, "Expected one PNG per 24 fps shot")
    cursor = 0
    edl = "TITLE: GEONEXIS\nFCM: NON-DROP FRAME\n\n"
    for i, shot in enumerate(shots, 1):
        reel = f"GX{i:06}"
        trim, length = shot["trim"], shot["frames"]
        require(type(trim) is int and type(length) is int and 0 <= trim <= 864000
                and 0 < length <= 864000, "Invalid source range")
        end = cursor + length
        require(shot["reel"] == reel and shot["in"] == cursor and
                shot["out_exclusive"] == end and shot["blender_first"] == cursor + 1
                and shot["blender_last"] == end, f"Inconsistent cut at {reel}")
        edl += (f"{i:03}  {reel} V     C        {tc(trim)} {tc(trim + length)} "
                f"{tc(cursor)} {tc(end)}\n\n")
        cursor = end
    require(cursor == manifest["frames"] and
            read(review / "montage.edl", 65536) == edl.encode("ascii"),
            "The video EDL and manifest differ")
    return shots, edl


def conform(cli, review, output, images):
    shots, edl = check_manifest(review, images)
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
        blob = read(image, 1 << 20)
        require(blob.startswith(b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR")
                and len(blob) > 24 and all(0 < d <= 1024 for d in struct.unpack_from(">II", blob, 16)),
                "Expected a small storyboard PNG")
        dest = output / (shot["reel"] + ".png")
        dest.write_bytes(blob)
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
    hashes = {p.name: hashlib.sha256(read(p, 64 << 20)).hexdigest()
              for p in [project, source, *paths]}
    with (output / "empreintes.json").open("x", encoding="utf-8") as file:
        json.dump(hashes, file, indent=2)
    print(f"Checked {len(clips)} clips, {seq['durationFrames']} frames at 24 fps")


def verify(output):
    hashes = json.loads(read(output / "empreintes.json", 65536))
    require(isinstance(hashes, dict) and 3 <= len(hashes) <= 162, "Invalid file list")
    names = ["Revue.fcproj", "montage.edl"]
    names.extend(f"GX{i:06}.png" for i in range(1, len(hashes) - 1))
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
    create.add_argument("images", type=Path, nargs="+")
    args = parser.parse_args()
    if args.action == "verify":
        verify(args.output.resolve(strict=True))
    else:
        conform(args.cli.resolve(strict=True), args.review.resolve(strict=True),
                args.output.absolute(), [p.absolute() for p in args.images])
