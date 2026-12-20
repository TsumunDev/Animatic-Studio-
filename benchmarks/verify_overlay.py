"""Blender background QA. Compare the geometry, UVs and packed pixels of grassrise."""
from collections import Counter
import hashlib
import json
import sys
import bpy
import numpy as np


def inspect(path):
    bpy.ops.wm.open_mainfile(filepath=path, load_ui=False, use_scripts=False)
    images = {(image.get("geonexis_texture_id"), hashlib.sha256(image.packed_file.data).hexdigest())
              for image in bpy.data.images if image.packed_file}
    scene = bpy.context.scene
    result = Counter()
    graph = bpy.context.evaluated_depsgraph_get()
    for obj in scene.objects:
        if obj.type != "MESH":
            continue
        mesh = obj.evaluated_get(graph).data
        slots = {i: m["geonexis_texture_id"] for i, m in enumerate(mesh.materials)
                 if m.get("geonexis_texture_id", "").startswith("grassrise:")}
        if not slots:
            continue
        indices = np.empty(len(mesh.polygons), dtype=np.int32)
        mesh.polygons.foreach_get("material_index", indices)
        for i in np.flatnonzero(np.isin(indices, list(slots))):
            face = mesh.polygons[int(i)]
            corners = []
            for loop in face.loop_indices:
                p = obj.matrix_world @ mesh.vertices[mesh.loops[loop].vertex_index].co
                uv = mesh.uv_layers.active.data[loop].uv
                corners.append(tuple(round(n, 4) for n in (*p, *uv)))
            result[slots[face.material_index], tuple(corners)] += 1
    return tuple(scene["geonexis_world_origin_xz"]), images, result


left, right = map(inspect, sys.argv[sys.argv.index("--") + 1:sys.argv.index("--") + 3])
assert left[0] == right[0]
if "--grass-only" in sys.argv:
    def grass(images):
        return {entry for entry in images if (entry[0] or "").startswith("grassrise:")}
    assert grass(left[1]) == grass(right[1]) and grass(right[1])
else:
    assert left[1] == right[1] and right[1]
assert left[2] and left[2] == right[2], (left[2].total(), right[2].total(), (left[2]-right[2]).total())
print("GX_OVERLAY", json.dumps(dict(origin=left[0], images=len(left[1]), faces=left[2].total())))
