"""Check a short, explicit Blender PNG range in an isolated EffectCraft composition."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess

from check_review import check_manifest, read, require


def png(path):
    data = read(path, 8 << 20)
    require(data.startswith(b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR") and len(data) >= 33,
            "Expected a PNG image")
    w, h, depth, kind = struct.unpack_from(">IIBB", data, 16)
    require(0 < w <= 1920 and 0 < h <= 1920 and depth == 8 and kind in (2, 6),
            "Expected a small 8-bit RGB or RGBA preview")
    return data, (w, h, kind)


def check(cli, ffmpeg, review, shot_id, frames, output):
    shots, _ = check_manifest(review, [])
    record = read(review / "plans.json", 16 << 20)
    manifest = json.loads(record)
    matches = [s for s in shots if s["id"] == shot_id]
    require(manifest["shots"] == shots and len(matches) == 1 and 0 < shot_id < 2**64,
            "Select one shot in the current review")
    shot = matches[0]
    count = shot["frames"]
    require(1 <= count <= 600, "Limit the preview to 600 frames")
    output.mkdir(exist_ok=False)
    media = output / "frames"
    media.mkdir()
    paths, hashes = [], []
    total = 0
    for offset in range(count):
        name = f"image-{shot['blender_first']+offset:04}.png"
        data, size = png(frames / name)
        if not paths:
            fmt = size
        total += len(data)
        require(size == fmt and total <= 512 << 20, "Inconsistent or oversized plate")
        dest = media / name
        with dest.open("xb") as file:
            file.write(data)
        hashes.append(hashlib.sha256(data).hexdigest())
        paths.append(str(dest))
    project = output / f"P{shot_id:02}.ecproj"

    def run(*args, commands=None):
        data = json.dumps(commands).encode() if commands is not None else None
        return json.loads(subprocess.run([cli, *args, "--json"], input=data, timeout=90, check=True,
                                         cwd=output, stdout=subprocess.PIPE).stdout)

    # The host can hold a previous frame when only the two endpoints are supplied.
    result = run("--empty", "--save-as", project, "run", "--commands", "-", commands=[
        {"id": "file.import", "params": {"paths": paths, "sequence": count > 1, "frameRate": 24}},
        {"id": "file.newCompFromSelection", "params": {"duration": count / 24}},
    ])["result"]
    imported = result[0]["result"]
    require(not imported["errors"] and not imported["warnings"] and len(imported["items"]) == 1,
            "EffectCraft reported an incomplete sequence")
    comp = run("--project", project, "info")["activeComp"]
    require([comp["id"]] == result[1]["result"]["comps"] and comp["frameRate"] == 24
            and (comp["width"], comp["height"]) == fmt[:2] and len(comp["layers"]) == 1
            and abs(comp["duration"] * 24 - count) < 1e-6, "Unexpected composition")

    def pixels(path):
        return subprocess.check_output([ffmpeg, "-v", "error", "-protocol_whitelist", "file",
                                        "-f", "image2", "-pattern_type", "none", "-i", path,
                                        "-frames:v", "1", "-pix_fmt", "rgba", "-f", "rawvideo", "-"],
                                       timeout=20)

    for index in sorted({0, count - 1}):
        returned = output / f"retour-{index:04}.png"
        info = run("--project", project, "render-frame", "--frame", str(index),
                   "--out", returned, "--transparent")
        require(abs(info["time"] * 24 - index) < 1e-6 and png(returned)[1][:2] == fmt[:2],
                "Incorrect return frame")
        before, after = pixels(paths[index]), pixels(returned)
        require(len(before) == fmt[0] * fmt[1] * 4 and before == after, "RGBA round trip differs")
    stamp = {"scope": manifest["scope"], "revision": manifest["revision"], "shot": shot_id,
             "edit_sha256": manifest["edit_sha256"], "camera": shot["camera"], "end": shot["to_camera"],
             "first": shot["blender_first"], "last": shot["blender_last"], "fps": 24, "sha256": hashes}
    with (output / "plate.json").open("x", encoding="utf-8") as file:
        json.dump(stamp, file, indent=2)
    print(f"Checked P{shot_id:02}, {count} images at 24 fps and matching RGBA endpoints")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("cli", "ffmpeg", "review", "frames", "output"):
        parser.add_argument(key, type=Path)
    parser.add_argument("--shot", type=int, required=True)
    opt = parser.parse_args()
    check(opt.cli.resolve(strict=True), opt.ffmpeg.resolve(strict=True), opt.review.resolve(strict=True),
          opt.shot, opt.frames.resolve(strict=True), opt.output.absolute())
