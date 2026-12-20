"""Compare two identically batched compact scenes without realising the entire world."""
import hashlib
import json
import sys

import bpy
import numpy as np


def signature(path):
    bpy.ops.wm.open_mainfile(filepath=path, load_ui=False, use_scripts=False)
    scene = bpy.context.scene
    result = {}
    points = faces = 0
    for obj in bpy.data.objects:
        if obj.type != "MESH":
            continue
        mesh = obj.data
        digest = hashlib.sha256()
        def add(*values):
            digest.update(json.dumps(values, ensure_ascii=False).encode())
        def buffer(data, name, size, dtype=np.int32):
            a = np.empty(len(data)*size, dtype=dtype)
            data.foreach_get(name, a)
            add(name, size, len(data))
            digest.update(a)
        add([tuple(row) for row in obj.matrix_world], obj.hide_render,
            sorted(c.name for c in obj.users_collection))
        buffer(mesh.vertices, "co", 3, np.float32)
        index = mesh.attributes.get("gx_model")
        if index:
            points += len(mesh.vertices)
            buffer(index.data, "value", 1)
        if mesh.polygons:
            faces += len(mesh.polygons)
            buffer(mesh.loops, "vertex_index", 1)
            buffer(mesh.polygons, "loop_start", 1)
            buffer(mesh.polygons, "material_index", 1)
            buffer(mesh.uv_layers.active.data, "uv", 2, np.float32)
            add([m.name for m in mesh.materials])
        result[obj.name] = digest.hexdigest()
    for image in bpy.data.images:
        if image.packed_file:
            result["image/" + image.name] = hashlib.sha256(image.packed_file.data).hexdigest()
    for mat in bpy.data.materials:
        if mat.node_tree:
            result["material/" + mat.name] = sorted(
                node.image.name for node in mat.node_tree.nodes if node.type == 'TEX_IMAGE' and node.image)
    assert faces and points and scene["geonexis_compact"]
    print("GX_BUFFERS", json.dumps(dict(entries=len(result), polygons=faces, points=points,
          quads=scene["geonexis_quads"], fingerprint=hashlib.sha256(
          json.dumps(result, sort_keys=True).encode()).hexdigest())), flush=True)
    return result


left, right = sys.argv[sys.argv.index("--")+1:]
a, b = signature(left), signature(right)
assert a == b, sorted(k for k in set(a) | set(b) if a.get(k) != b.get(k))[:10]
