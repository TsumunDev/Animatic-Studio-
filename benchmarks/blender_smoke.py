"""Blender background import proof. Run after --python-exit-code 1 (see README)."""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys
import time

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parent))
from inspect_obj import inspect

args = sys.argv[sys.argv.index("--") + 1:]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("obj", type=Path)
parser.add_argument("--report", type=Path, help="new report file, refuses overwrite")
opts = parser.parse_args(args)
obj = opts.obj.resolve(strict=True)
ref = inspect(obj)
if not ref["quads"]:
    raise ValueError("use a non-empty export to validate a Blender import")
bpy.ops.wm.read_factory_settings(use_empty=True)
t = time.perf_counter()
res = bpy.ops.wm.obj_import(filepath=str(obj), forward_axis="NEGATIVE_Z", up_axis="Y",
                           global_scale=1.0, use_split_objects=True, use_split_groups=False)
elapsed = time.perf_counter() - t
if "FINISHED" not in res:
    raise ValueError(f"Blender import: {res}")
meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]
count = sum(len(o.data.polygons) for o in meshes)
verts = sum(len(o.data.vertices) for o in meshes)
if len(meshes) != 1 or count != ref["quads"]:
    raise ValueError(f"unexpected objects/faces: {len(meshes)}/{count}, expected 1/{ref['quads']}")
mins = [float("inf")] * 3
maxs = [float("-inf")] * 3
axes = Counter()
for o in meshes:
    normal_matrix = o.matrix_world.to_3x3().inverted().transposed()
    for v in o.data.vertices:
        p = o.matrix_world @ v.co
        for k in range(3):
            mins[k], maxs[k] = min(mins[k], p[k]), max(maxs[k], p[k])
    for f in o.data.polygons:
        if len(f.vertices) != 4 or f.area <= 0 or f.use_smooth:
            raise ValueError(f"unexpected face topology/shading: {f.index}")
        n = (normal_matrix @ f.normal).normalized()
        k = max(range(3), key=lambda k: abs(n[k]))
        if abs(abs(n[k]) - 1) > 1e-5:
            raise ValueError(f"non axial normal {n}")
        axes[(k, 1 if n[k] > 0 else -1)] += f.area
# With forward=-Z, up=Y, Blender world coordinates are (x, -z, y).
lo, hi = ref["bounds_xyz"]
expected_bounds = [[lo[0], -hi[2], lo[1]], [hi[0], -lo[2], hi[1]]]
for actual, target in zip([mins, maxs], expected_bounds):
    if any(abs(a - b) > 1e-3 for a, b in zip(actual, target)):
        raise ValueError(f"axis/bounds mismatch: {[mins,maxs]} vs {expected_bounds}")
expected_axes = Counter()
for key, area in ref["area_by_material_axis_sign"].items():
    _, k, s = map(int, key.split(":"))
    expected_axes[((0, 2, 1)[k], -s if k == 2 else s)] += area
if axes.keys() != expected_axes.keys() or any(
        abs(axes[k] - expected_axes[k]) > max(1e-3, 1e-6 * expected_axes[k]) for k in axes):
    raise ValueError(f"normal/area mismatch: {axes}, expected {expected_axes}")
report = {"blender": bpy.app.version_string, "input_obj_sha256": ref["obj_sha256"],
          "mesh_objects": len(meshes), "vertices": verts, "quads": count, "area": sum(axes.values()),
          "bounds_blender_xyz": [mins, maxs], "normals_and_scale_verified": True,
          "import_seconds": elapsed, "scope": "headless geometry import, not visual/material QA"}
print("GEONEXIS_BLENDER " + json.dumps(report))
if opts.report:
    with opts.report.open("x", encoding="utf-8") as f:
        json.dump(report, f, indent=2)
        f.write("\n")
