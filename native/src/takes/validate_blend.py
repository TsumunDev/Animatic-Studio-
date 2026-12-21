"""Reopen the compact take in a disposable Blender process without running its scripts."""

import hashlib
import json
import os
from pathlib import Path
import sys

import bpy


path, watch = map(Path, sys.argv[sys.argv.index("--") + 1:])


def check_active():
    if not watch.is_dir():
        raise RuntimeError("Export annulé.")


def stamp(info):
    return info.st_dev, info.st_ino, info.st_size, info.st_mtime_ns


check_active()
before = stamp(path.stat())
status = bpy.ops.wm.open_mainfile(filepath=str(path), load_ui=False, use_scripts=False)
check_active()
scene = bpy.context.scene
if ("FINISHED" not in status or scene is None or scene.get("geonexis_compact") != 1
        or bpy.data.libraries or not bpy.data.meshes):
    raise RuntimeError("La prise ne contient pas une scène Animatic Studio compacte autonome.")
if any(image.source in {"FILE", "MOVIE", "SEQUENCE", "TILED"} and not image.packed_file
       for image in bpy.data.images):
    raise RuntimeError("La prise référence une image externe.")

digest = hashlib.sha256()
with path.open("rb") as file:
    if stamp(os.fstat(file.fileno())) != before:
        raise RuntimeError("Le .blend a changé pendant la réouverture.")
    for block in iter(lambda: file.read(1 << 20), b""):
        check_active()
        digest.update(block)
    if stamp(os.fstat(file.fileno())) != before or stamp(path.stat()) != before:
        raise RuntimeError("Le .blend a changé pendant la vérification.")

report = {
    name: scene["geonexis_" + name]
    for name in ("quads", "stored", "instances", "prototypes", "tiles")
}
report.update(
    focus=bool(scene["geonexis_focus"]),
    dense=bool(scene["geonexis_dense"]),
    ray_partition=bool(scene["geonexis_ray_partition"]),
    meshes=len(bpy.data.meshes),
    bytes=before[2],
    sha256=digest.hexdigest(),
    bounds=list(scene["geonexis_bounds_chunks"]),
    block_bounds=list(scene["geonexis_bounds_blocks_xz"]) if "geonexis_bounds_blocks_xz" in scene else None,
    y_bounds=list(scene["geonexis_y_range"]) if "geonexis_y_range" in scene else None,
    origin=list(scene["geonexis_world_origin_xyz"]),
    side=scene["geonexis_sector_chunks"],
    scene_preset=scene.get("geonexis_scene_preset", "raw"),
)
print("GX_TAKE_VALIDATED " + json.dumps(dict(scene=report, rules=scene.get("geonexis_rules"))), flush=True)
