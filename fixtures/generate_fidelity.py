#!/usr/bin/env python3
"""Build a one-chunk synthetic world and two original model/texture packs."""
import argparse
import json
import struct
import zipfile
import zlib
from pathlib import Path

from generate_demo import nlist, nstring, tag

NS = "geonexis_test"
FACES = ("down", "up", "north", "south", "west", "east")
# Spacing prevents faces from different blocks from sharing a vertex.
CASES = (
    (1, "slab", {"type": "bottom"}),
    (3, "slab", {"type": "top"}),
    (5, "stairs", {"facing": "north", "half": "bottom", "shape": "straight"}),
    (7, "stairs", {"facing": "south", "half": "bottom", "shape": "straight"}),
    (9, "fence", {"east": "true", "west": "false"}),
    (11, "fence", {"east": "false", "west": "false"}),
    (13, "minecraft:glass", {}),
)
BASE_RGBA = (
    (231, 66, 104, 0), (55, 153, 217, 96),
    (70, 212, 150, 169), (246, 198, 71, 255),
)
OVERLAY_RGBA = (
    (91, 174, 241, 0), (203, 106, 253, 96),
    (213, 230, 64, 169), (17, 213, 184, 255),
)


def png(pixels):
    """Four top-down, 8-bit RGBA pixels; filter 0 on each row."""
    def part(kind, data):
        return (struct.pack(">I", len(data)) + kind + data
                + struct.pack(">I", zlib.crc32(kind + data)))
    raw = b"".join(b"\0" + bytes(v for px in row for v in px)
                   for row in (pixels[:2], pixels[2:]))
    return (b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", 2, 2, 8, 6, 0, 0, 0))
            + part(b"IDAT", zlib.compress(raw)) + part(b"IEND", b""))


def box(start, end, *, top_uv=False, tint=False):
    faces = {f: {"texture": "#main"} for f in FACES}
    if top_uv:
        faces["up"] |= {"uv": [2, 3, 14, 9], "rotation": 90}
    if tint:
        faces["up"]["tintindex"] = 0
    return {"from": start, "to": end, "faces": faces}


def pack_files(overlay=False):
    files = {}

    def put(path, data):
        files[path] = (json.dumps(data, sort_keys=True, indent=2) + "\n").encode()

    def state(name, data, namespace=NS):
        put(f"assets/{namespace}/blockstates/{name}.json", data)

    def model(name, data):
        put(f"assets/{NS}/models/block/{name}.json", data)

    def apply(name, y=0):
        result = {"model": f"{NS}:block/{name}"}
        return result | {"y": y} if y else result

    # Format value only labels this handcrafted fixture. No game release is required.
    put("pack.mcmeta", {"pack": {"pack_format": 34, "description": "Original Geonexis test assets"}})
    if overlay:
        # Replace just one file; success requires inheriting all models and shaders from base.
        files[f"assets/{NS}/textures/block/ghost.png"] = png(OVERLAY_RGBA)
        return files

    for name in ("slab", "stairs", "post", "arm"):
        # Unique palettes and asymmetric colors make accidental texture swaps/UV flips visible.
        color = {"slab": (70, 132, 249), "stairs": (252, 92, 83),
                 "post": (222, 169, 96), "arm": (75, 181, 165)}[name]
        files[f"assets/{NS}/textures/block/{name}.png"] = png(
            (color + (255,), (255, 255, 255, 255), (73, 72, 152, 255), (20, 20, 24, 255)))
    files[f"assets/{NS}/textures/block/ghost.png"] = png(BASE_RGBA)

    def material(name):
        return {"textures": {"main": f"{NS}:block/{name}"}}

    model("slab_bottom", material("slab") | {"elements": [box([0, 0, 0], [16, 8, 16], top_uv=True)]})
    model("slab_top", {"parent": f"{NS}:block/slab_bottom",
                       "elements": [box([0, 8, 0], [16, 16, 16], top_uv=True)]})
    state("slab", {"variants": {"type=bottom": apply("slab_bottom"), "type=top": apply("slab_top")}})
    model("stair", material("stairs") | {"elements": [
        box([0, 0, 0], [16, 8, 16]), box([0, 8, 0], [16, 16, 8])]})
    state("stairs", {"variants": {
        "facing=north,half=bottom,shape=straight": apply("stair"),
        "facing=south,half=bottom,shape=straight": apply("stair", 180)}})
    model("post", material("post") | {"elements": [box([6, 0, 6], [10, 16, 10])]})
    model("arm", material("arm") | {"elements": [box([10, 5, 7], [16, 9, 9])]})
    state("fence", {"multipart": [
        {"apply": apply("post")},
        {"when": {"east": "true"}, "apply": apply("arm")},
        {"when": {"west": "true"}, "apply": apply("arm", 180)}]})
    model("ghost", material("ghost") | {"elements": [box([0, 0, 0], [16, 16, 16], tint=True)]})
    state("glass", {"variants": {"": apply("ghost")}}, namespace="minecraft")
    return files


def region_data(lowercase=False):
    name_key = "id" if lowercase else "Name"
    prop_key = "properties" if lowercase else "Properties"
    values = [0] * 4096
    items = [tag(8, name_key, nstring("minecraft:air")) + b"\0"]
    for index, (x, name, properties) in enumerate(CASES, 1):
        values[2 * 256 + 2 * 16 + x] = index
        name = name if ":" in name else f"{NS}:{name}"
        entry = tag(8, name_key, nstring(name))
        if properties:
            entry += tag(10, prop_key,
                         b"".join(tag(8, k, nstring(v)) for k, v in sorted(properties.items())) + b"\0")
        items.append(entry + b"\0")
    words = [sum(v << (4 * j) for j, v in enumerate(values[i:i+16]))
             for i in range(0, len(values), 16)]
    data = struct.pack(">i", len(words)) + b"".join(struct.pack(">Q", v) for v in words)
    states = tag(9, "palette", nlist(10, items)) + tag(12, "data", data)
    section = tag(1, "Y", b"\0") + tag(10, "block_states", states + b"\0") + b"\0"
    chunk = b"".join(tag(3, key, struct.pack(">i", count))
                     for key, count in (("xPos", 0), ("zPos", 0), ("DataVersion", 3953)))
    compressed = zlib.compress(tag(10, "", chunk + tag(9, "sections", nlist(10, [section])) + b"\0"))
    record = struct.pack(">IB", len(compressed) + 1, 2) + compressed
    # Slot (0,0): one data sector at offset two, with zero timestamps.
    if len(record) > 4096:
        raise ValueError("fixture no longer fits a single region sector")
    return b"\0\0\x02\x01" + bytes(8192 - 4) + record.ljust(4096, b"\0")


def generate(root):
    root.mkdir()
    for world, lowercase in (("world", False), ("world_lowercase", True)):
        folder = root / world / "region"
        folder.mkdir(parents=True)
        (folder / "r.0.0.mca").write_bytes(region_data(lowercase))
    for name, overlay in (("base", False), ("overlay", True)):
        files = pack_files(overlay)
        for key, contents in files.items():
            dest = root / name / key
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(contents)
        # Deterministic ZIP in addition to the loose-directory variant for manual tests.
        with zipfile.ZipFile(root / f"{name}.zip", "x", zipfile.ZIP_DEFLATED) as archive:
            for key, contents in sorted(files.items()):
                entry = zipfile.ZipInfo(key, date_time=(2020, 1, 1, 0, 0, 0))
                archive.writestr(entry, contents, compress_type=zipfile.ZIP_DEFLATED)
    return root


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("new_fixture_directory", type=Path)
    args = parser.parse_args()
    print(generate(args.new_fixture_directory))


if __name__ == "__main__":
    main()
