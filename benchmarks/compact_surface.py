"""Blender QA. Expand rectangles and compare material, packed image, XYZ, winding and UV per corner."""
from collections import Counter
import hashlib
import sys
import bpy
import numpy as np


def data(rows, field, width, dtype=np.float32):
    flat = np.empty(len(rows)*width, dtype=dtype)
    rows.foreach_get(field, flat)
    return flat.reshape(-1, width)


def sample(path):
    bpy.ops.wm.open_mainfile(filepath=path, load_ui=False, use_scripts=False)
    scene = bpy.context.scene
    if scene.get("geonexis_focus"):
        # Full expansion here is only for small fixtures.
        if scene["geonexis_quads"] > 8_000_000:
            raise ValueError("Compare a smaller window, or run compact_validate.py in batches.")
        background = bpy.data.collections["Geonexis Background"]
        background.hide_viewport = False
        for group in background.children:
            group.hide_viewport = False
        bpy.context.view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    fingerprints = {img.name: hashlib.sha256(img.packed_file.data).digest()
                    for img in bpy.data.images if img.packed_file}
    # Bound QA memory to one sector, irrespective of total map size.
    sectors = {}
    total = 0
    for collection in bpy.data.collections:
        if not collection.name.startswith("Tile "):
            continue
        result = Counter()
        for obj in collection.objects:
            if obj.type != "MESH":
                continue
            mesh = obj.evaluated_get(graph).data
            points = data(mesh.vertices, "co", 3).astype(np.float64)
            points += np.array(obj.matrix_world.translation)
            positions = points[data(mesh.loops, "vertex_index", 1, np.int32).reshape(-1, 4)]
            uv = data(mesh.uv_layers.active.uv, "vector", 2).reshape(-1, 4, 2)
            ids = data(mesh.polygons, "material_index", 1, np.int32).ravel()
            for slot in np.unique(ids):
                mat = mesh.materials[slot]
                nodes = [n for n in mat.node_tree.nodes if n.type == 'TEX_IMAGE']
                key = (mat.get("geonexis_shader_v1"), tuple(fingerprints[n.image.name] for n in nodes))
                xyz, tex = positions[ids == slot], uv[ids == slot]
                spans = np.ones((len(tex), 2), dtype=int)
                if nodes and all(n.extension == 'REPEAT' for n in nodes):
                    spans = np.abs(tex[:, [1, 3]] - tex[:, :1]).sum(axis=2).astype(int)
                    assert np.all((spans >= 1) & (spans <= 4096))
                for w, h in np.unique(spans, axis=0):
                    group = (spans == [w, h]).all(axis=1)
                    v, t = xyz[group], tex[group].astype(np.float64)
                    if (w, h) != (1, 1):
                        assert np.allclose(v[:, 2], v[:, 1]+v[:, 3]-v[:, 0])
                        assert np.allclose(t[:, 2], t[:, 1]+t[:, 3]-t[:, 0])
                        def unit(c):
                            du = (c[:, 1]-c[:, 0])/w
                            dv = (c[:, 3]-c[:, 0])/h
                            return c[:, :1]+np.stack([du*0, du, du+dv, dv], axis=1), du, dv
                        v, dx, dy = unit(v)
                        t, _, _ = unit(t)
                    for x in range(w):
                        for y in range(h):
                            pos = v if not (x or y) else v + (dx*x+dy*y)[:, None, :]
                            packed = np.rint(np.concatenate([pos, t], axis=2)*10000).astype('<i4')
                            result.update((key, row.tobytes()) for row in packed)
        total += result.total()
        digest = hashlib.sha256()
        for (mat, corners), n in sorted(result.items(), key=lambda item: (item[0][0][0] or "", item[0][0][1], item[0][1])):
            digest.update(repr(mat).encode())
            digest.update(corners)
            digest.update(n.to_bytes(8, "little"))
        sectors[collection.name] = (result.total(), digest.digest())
    assert total == scene["geonexis_unmerged"] and total
    print("QA_SECTORS", path, len(sectors), total, flush=True)
    return sectors, tuple(scene['geonexis_world_origin_xyz']), tuple(scene['geonexis_bounds_chunks'])


ref, scene = sys.argv[sys.argv.index("--")+1:]
a, origin, bounds = sample(ref)
b, origin2, bounds2 = sample(scene)
diff = sorted(k for k in set(a) | set(b) if a.get(k) != b.get(k))
print("QA_SURFACE", origin, bounds, "sectors", len(a), "different", len(diff), diff[:8])
assert origin == origin2 and bounds == bounds2 and not diff
