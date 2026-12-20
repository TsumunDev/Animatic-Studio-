"""Compare the highest upward water surface at block centers on the Rivage 64² probe."""
import json
import math
import os
import statistics
import subprocess
import sys
from collections import Counter

import bpy
from mathutils.bvhtree import BVHTree


def samples(path, miex_origin=None):
    bpy.ops.wm.open_mainfile(filepath=path, load_ui=False, use_scripts=False)
    scene = bpy.context.scene
    if miex_origin is None:
        assert list(scene["geonexis_bounds_chunks"]) == [135, -34, 138, -31]
        ox, oy, oz = scene["geonexis_world_origin_xyz"]
    else:
        # The imported MiEx mesh places the X/Z origin at a block center.
        ox, oy, oz = miex_origin
        ox += 0.5
        oz += 0.5
    vertices, faces = [], []
    for obj in scene.objects:
        if obj.type != "MESH":
            continue
        mesh = obj.data
        slots = {i for i, mat in enumerate(mesh.materials) if mat and
                 (mat.name.startswith("MAT_minecraft_block_water_") if miex_origin else
                  mat.get("geonexis_texture_id", "").startswith("minecraft:block/water_"))}
        if not slots:
            continue
        for face in mesh.polygons:
            if face.material_index not in slots:
                continue
            coords = [obj.matrix_world @ mesh.vertices[j].co for j in face.vertices]
            if (coords[1]-coords[0]).cross(coords[2]-coords[0]).z <= 1e-6:
                continue
            faces.append(tuple(range(len(vertices), len(vertices)+len(coords))))
            vertices.extend(coords)
    assert faces, "No upward water faces"
    tree = BVHTree.FromPolygons(vertices, faces)
    heights = {}
    for x in range(2160, 2224):
        for z in range(-544, -480):
            point, _, _, _ = tree.ray_cast((x+0.5-ox, oz-z-0.5, 321-oy), (0, 0, -1), 386)
            if point is not None:
                heights[x, z] = point.z+oy
    return heights


gx, mx, *offset = sys.argv[sys.argv.index("--")+1:]
a, b = samples(gx), samples(mx, tuple(map(int, offset)))
common = a.keys() & b.keys()
assert common, "No shared wet columns"
errors = sorted(abs(a[key]-b[key]) for key in common)
print("GX_SHORE", json.dumps(dict(geonexis=len(a), miex=len(b), common=len(common),
                                  gx_only=len(a)-len(common), mx_only=len(b)-len(common),
                                  median_abs_y=statistics.median(errors), max_abs_y=max(errors),
                                  within_sixteenth=sum(e <= 1/16 for e in errors))))
print("GX_SHORE_EXAMPLES", sorted((round(abs(a[k]-b[k]), 4), k, round(a[k], 4), round(b[k], 4))
                                  for k in common)[-4:])

# Inspect the original block and the block over it for a one-sided hit.
# The plain blocks stream includes hidden blocks and uses relative X/Z.
if os.getenv("GEONEXIS_BIN") and os.getenv("GX_WORLD"):
    targets = {(x-2160, z+544): math.floor((a if (x,z) in a else b)[x,z] - 1e-4)
               for x,z in a.keys() ^ b.keys()}
    blocks = {}
    command = [os.environ["GEONEXIS_BIN"], "blocks", os.environ["GX_WORLD"],
               "135", "-34", "138", "-31", "--y-range=-64,319"]
    with subprocess.Popen(command, stdout=subprocess.PIPE) as proc:
        for line in proc.stdout:
            row = json.loads(line)
            if row["type"] != "block":
                continue
            key = row["x"], row["z"]
            if key in targets and row["y"] in (targets[key], targets[key]+1):
                blocks[key, row["y"]] = row["id"]
        assert proc.wait() == 0
    print("GX_SHORE_COLUMN_PAIRS", Counter((blocks.get((k,y), "air"), blocks.get((k,y+1), "air"))
                                          for k, y in targets.items()))
