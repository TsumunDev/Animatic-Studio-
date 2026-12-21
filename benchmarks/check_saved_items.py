"""Opt-in local probe. Print aggregate counts only. Never copy a save."""
import argparse
from collections import Counter
import hashlib
import json
import math
import os
from pathlib import Path
import subprocess
import tempfile

TYPES = "item_frame,glow_item_frame,painting,armor_stand,item,block_display,item_display,text_display"
FLAGS = ["-b", "--factory-startup", "--disable-autoexec", "--offline-mode", "--python-exit-code", "1"]


def run(*cmd):
    result = subprocess.run(list(map(str, cmd)), capture_output=True, timeout=120)
    if result.returncode:
        raise RuntimeError("Probe failed in " + Path(cmd[0]).name + " (local paths omitted)")
    return result.stdout


def digest(path):
    with path.open("rb") as data:
        return hashlib.file_digest(data, "sha256").digest()


def sample(dimension, limit, types=TYPES):
    rows = []
    selected = sorted((dimension/"entities").glob("r.*.mca"),
                      key=lambda p: (-p.stat().st_size, p.name))[:limit]
    for path in selected:
        if path.stat().st_size <= 8192:
            continue
        _, x, z, _ = path.name.split(".")
        x, z = 512 * int(x), 512 * int(z)
        before = digest(path)
        payload = run(os.environ["GEONEXIS_BIN"], "entities", dimension, x, -2048, z,
                      x+511, 2047, z+511, types, "--models")
        assert before == digest(path)
        rows.extend(json.loads(payload))
    print("GX_SAVED", dict(Counter(r["id"] for r in rows)))
    return rows


def reopen(dimension, rows):
    item = next((r for r in rows if r["id"] == "minecraft:item" and r["items"].get("item")), None)
    if item is None:
        raise ValueError("No dropped item in this sample")
    x, y, z = map(math.floor, item["pos"])
    chunk = [x//16, z//16]
    files = [dimension/sub/f"r.{x//512}.{z//512}.mca" for sub in ("region", "entities")]
    before = list(map(digest, files))
    with tempfile.TemporaryDirectory() as work:
        scene = Path(work)/"Item.blend"
        blender = os.environ["BLENDER_BIN"]
        bridge = Path(os.environ["GX_PIPELINE"]).with_name("blender_compact.py")
        log = run(blender, *FLAGS, "--python", bridge, "--", dimension, scene, *chunk, *chunk,
                  "--origin", x, y, z, "--assets", os.environ["GX_ASSETS"],
                  "--geonexis", os.environ["GEONEXIS_BIN"], "--entity-types", "item",
                  "--entity-models", "--motion", "item", "--timeline", 1, 97, 24)
        report = next(json.loads(l.split(b" ", 1)[1]) for l in log.splitlines()
                      if l.startswith(b"GEONEXIS_COMPACT "))
        assert report["moving_entities"] == report["entity_models"] > 0
        # The assertion code is fixed. No world data becomes executable input.
        run(blender, *FLAGS, scene, "--python-expr", """
import bpy
scene = bpy.context.scene
group = (scene.collection.children.get("Animatic Studio Entities") or scene.collection.children["Geonexis Entities"])
items = [obj for obj in group.objects if obj.get("gx_motion") == "spin"]
assert len(items) == scene["geonexis_entity_models"]
assert any(obj.type == "MESH" and obj.get("gx_entity_item_id") for obj in group.objects)
assert all(obj.animation_data.action for obj in items)
assert not bpy.data.texts
""")
        print("GX_SAVED_REOPENED", report["entity_models"], "items", report["entity_fallbacks"], "fallbacks")
    assert before == list(map(digest, files))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("dimension", type=Path)
    cli.add_argument("--limit", type=int, choices=range(1, 11), default=10)
    cli.add_argument("--reopen", action="store_true")
    args = cli.parse_args()
    records = sample(args.dimension, args.limit)
    if args.reopen:
        reopen(args.dimension, records)
