"""Blender QA. Expand rectangles and compare material, packed image, XYZ, winding and UV per corner."""
from collections import defaultdict
import hashlib
import tempfile
from pathlib import Path
import sys
import bpy
import numpy as np


def data(rows, field, width, dtype=np.float32):
    flat = np.empty(len(rows)*width, dtype=dtype)
    rows.foreach_get(field, flat)
    return flat.reshape(-1, width)


def sample(path, reference=False):
    max_delta = 0.0
    bpy.ops.wm.open_mainfile(filepath=path, load_ui=False, use_scripts=False)
    scene = bpy.context.scene
    paged = scene.get("geonexis_focus") and scene["geonexis_quads"] > 8_000_000
    if scene.get("geonexis_focus"):
        # Large scenes are evaluated on a sliding window of tiles, never
        # materialized as one enormous reference array.
        if paged:
            for tile in bpy.data.collections:
                if tile.name.startswith("Tile "):
                    tile.hide_viewport = True
        background = (bpy.data.collections.get("Animatic Studio Background") or bpy.data.collections["Geonexis Background"])
        background.hide_viewport = False
        for group in background.children:
            group.hide_viewport = False
        bpy.context.view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    fingerprints = {img.name: hashlib.sha256(img.packed_file.data).digest()
                    for img in bpy.data.images if img.packed_file}
    # Compare different sector widths on the same physical grid, without
    # assigning overhanging geometry by its centroid. Keep all duplicates.
    side = int(scene.get("geonexis_sector_chunks", 2))
    stride = 1
    if grouped:
        assert side in (1, 2, 4, 8)
        stride = 8 // side
    groups = defaultdict(list)
    sectors = {}
    total = 0
    for collection in bpy.data.collections:
        if not collection.name.startswith("Tile "):
            continue
        tx, tz = map(int, collection.name[5:].split(", "))
        groups[(tx // stride, tz // stride)].append(collection)
    pages = list(groups.items())
    live = []
    for index, (tile, collections) in enumerate(pages):
        if paged and index % 8 == 0:
            for c in live:
                c.hide_viewport = True
            live = [c for _, page in pages[index:index+8] for c in page]
            for c in live:
                c.hide_viewport = False
            bpy.context.view_layer.update()
            graph = bpy.context.evaluated_depsgraph_get()
            print("QA_PAGE", index, len(pages), flush=True)
        result = defaultdict(list)
        for obj in (o for c in collections for o in c.objects):
            if obj.type != "MESH":
                continue
            assert obj.visible_get()
            mesh = obj.evaluated_get(graph).data
            points = data(mesh.vertices, "co", 3).astype(np.float64)
            points += np.array(obj.matrix_world.translation)
            positions = points[data(mesh.loops, "vertex_index", 1, np.int32).reshape(-1, 4)]
            uv = data(mesh.uv_layers.active.uv, "vector", 2).reshape(-1, 4, 2)
            ids = data(mesh.polygons, "material_index", 1, np.int32).ravel()
            # Group once instead of rescanning every quad for each material.
            order = ids.argsort(kind="stable")
            slots, starts = np.unique(ids[order], return_index=True)
            for slot, pick in zip(slots, np.split(order, starts[1:])):
                mat = mesh.materials[slot]
                nodes = [n for n in mat.node_tree.nodes if n.type == 'TEX_IMAGE']
                key = (mat.get("geonexis_shader_v1"), tuple(fingerprints[n.image.name] for n in nodes))
                xyz, tex = positions[pick], uv[pick]
                spans = np.ones((len(tex), 2), dtype=int)
                if nodes and all(n.extension == 'REPEAT' for n in nodes):
                    # A strip can be tiled on U while V spans one animation frame.
                    lengths = np.abs(tex[:, [1, 3]] - tex[:, :1]).sum(axis=2)
                    assert np.all((lengths <= 1) | (lengths == np.floor(lengths)))
                    spans = np.maximum(1, lengths.astype(int))
                    assert np.all((spans >= 1) & (spans <= 4096))
                packed_spans = spans[:, 0]*8192 + spans[:, 1]
                for code in np.unique(packed_spans):
                    w, h = divmod(int(code), 8192)
                    group = packed_spans == code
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
                            corners = np.concatenate([pos, t], axis=2)
                            if grouped:
                                result[key].append(corners.reshape(-1,20))
                                continue
                            packed = np.rint(corners*10000).astype('<i4')
                            # Sort fixed-width records per shader. Repeated rows remain
                            # repeated, without millions of temporary Python tuples.
                            result[key].append(packed.reshape(-1,20).view("V80").ravel())
        count = 0
        digest = hashlib.sha256()
        for mat in sorted(result, key=repr):
            rows = np.concatenate(result[mat])
            if grouped:
                # A different Blender object origin changes the last bits of
                # float32 positions. Pair all records, then measure the raw
                # difference. The rounded sort key alone never accepts a face.
                # Coplanar decals may have identical coarse keys but distinct
                # sub-pixel offsets. Break ties with the actual corners.
                keys = np.rint(rows * 256).astype("<i4").view("V80").ravel()
                order = keys.argsort()
                keys = keys[order]
                ties = np.flatnonzero(keys[:-1] == keys[1:])
                if ties.size:
                    for run in np.split(ties, np.flatnonzero(np.diff(ties)!=1)+1):
                        part = order[run[0]:run[-1]+2]
                        part[:] = part[np.lexsort(rows[part].T[::-1])]
                rows = rows[order]
                file = Path(directory)/f"{tile[0]}-{tile[1]}-{count}.npy"
                if reference:
                    np.save(file, rows, allow_pickle=False)
                else:
                    other = np.load(file, allow_pickle=False)
                    assert rows.shape == other.shape
                    delta = np.abs(other-rows).reshape(-1,4,5)
                    assert not delta[:,:,3:].any(), (tile, mat, "UV")
                    max_delta = max(max_delta, float(delta[:,:,:3].max()))
                    assert max_delta <= 0.000008, (tile, mat, max_delta)
            else:
                rows.sort()
            count += len(rows)
            digest.update(hashlib.sha256(repr(mat).encode()).digest())
            digest.update(len(rows).to_bytes(8, "little"))
            if not grouped:
                digest.update(rows)
        total += count
        sectors[tile] = (count, digest.digest())
    assert total == scene["geonexis_unmerged"] and total
    print("QA_SECTORS", path, len(sectors), total, flush=True)
    if grouped and not reference:
        print("QA_MAX_POSITION_DELTA", max_delta, flush=True)
    return sectors, tuple(scene['geonexis_world_origin_xyz']), tuple(scene['geonexis_bounds_chunks'])


ref, *scenes = sys.argv[sys.argv.index("--")+1:]
grouped = ref == "--group-8"
if grouped:
    ref, *scenes = scenes
assert scenes
with tempfile.TemporaryDirectory(prefix="gx-surface-") as directory:
    a, origin, bounds = sample(ref, reference=True)
    for scene in scenes:
        b, origin2, bounds2 = sample(scene)
        diff = sorted(k for k in set(a) | set(b) if a.get(k) != b.get(k))
        print("QA_SURFACE", origin, bounds, "sectors", len(a), "different", len(diff), diff[:8], flush=True)
        assert origin == origin2 and bounds == bounds2 and not diff
