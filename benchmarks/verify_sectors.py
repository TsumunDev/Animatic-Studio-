"""Blender -b --factory-startup --disable-autoexec --offline-mode scene.blend
--python-exit-code 1 --python benchmarks/verify_sectors.py -- lot [--tile X Z ...]

Dedicated background process only. Keep the assembled fingerprints, then
replace the in-memory scene with one source at a time. Never save a file.
"""
import argparse
from array import array
from collections import Counter, defaultdict
from hashlib import sha256
import json
from pathlib import Path
import sys

import bpy
from mathutils import Matrix


def require(condition, message):
    if not condition:
        raise ValueError(message)


def packed(image):
    require(image and image.packed_file and not image.library, "Missing local packed texture")
    return (image.get("geonexis_texture_id"), image.colorspace_settings.name,
            image.alpha_mode, sha256(image.packed_file.data).hexdigest())


def material(mat, textured):
    require(mat and not mat.library, "External or empty material")
    tree = mat.node_tree
    nodes, links, textures = [], [], []
    if tree:
        for node in tree.nodes:
            values = []
            for socket in node.inputs:
                v = getattr(socket, "default_value", None)
                if isinstance(v, (int, float, str)) or v is None:
                    values.append(v)
                else:
                    values.append(tuple(v))
            nodes.append((node.name, node.type, getattr(node, "blend_type", None), values))
            if node.type == "TEX_IMAGE":
                textures.append((node.name, node.interpolation, node.extension, packed(node.image)))
        links = sorted((l.from_node.name, l.from_socket.identifier,
                        l.to_node.name, l.to_socket.identifier) for l in tree.links)
    if textured and not mat.get("geonexis_fallback"):
        require(textures, f"No image on {mat.name}")
    return sha256(repr((mat.get("geonexis_texture_id"), mat.get("geonexis_fallback"),
                        tuple(mat.diffuse_color), mat.use_backface_culling,
                        mat.surface_render_method, nodes, links, textures)).encode()).digest()


def column(items, prop, width=1, code="i"):
    values = array(code, [0]) * (width * len(items))
    items.foreach_get(prop, values)
    return sha256(values).digest()


def fingerprint(obj, offset, cache, textured):
    mesh = obj.data
    require(not obj.library and not mesh.library and not obj.modifiers, obj.name)
    require(not textured or mesh.uv_layers, f"No UV on {obj.name}")
    materials = []
    for slot in obj.material_slots:
        mat = slot.material
        if mat not in cache:
            cache[mat] = material(mat, textured)
        materials.append(cache[mat])
    return (tuple(map(tuple, Matrix.Translation(offset) @ obj.matrix_world)),
            len(mesh.vertices), len(mesh.polygons), len(mesh.loops),
            column(mesh.vertices, "co", 3, "f"), column(mesh.loops, "vertex_index"),
            column(mesh.polygons, "loop_start"), column(mesh.polygons, "material_index"),
            tuple((layer.name, column(layer.uv, "vector", 2, "f")) for layer in mesh.uv_layers),
            mesh.uv_layers.active_index, tuple(materials))


def main():
    require(bpy.app.background and bpy.data.filepath, "Open the assembly in a fresh background process")
    parser = argparse.ArgumentParser()
    parser.add_argument("lot", type=Path)
    parser.add_argument("--tile", nargs=2, type=int, action="append")
    parser.add_argument("--origin", nargs=3, type=int)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    root = args.lot.resolve(strict=True)
    info = json.loads((root / "manifest.json").read_bytes())
    x, z = info["world_origin_xz"]
    ox, oy, oz = args.origin or (x, 0, z)
    scene = bpy.context.scene
    require(list(scene["geonexis_world_origin_xyz"]) == [ox, oy, oz], "Incorrect origin")
    require(list(scene["geonexis_world_origin_xz"]) == [ox, oz], "Incorrect horizontal origin")
    require(list(scene.get("geonexis_y_range", [])) == (info["y_range"] or []), "Incorrect crop")
    rows = [t for t in info["tiles"] if t["status"] == "written"
            and (not args.tile or t["grid"] in args.tile)]
    tiles = {Path(t["scene"]).name: t for t in rows}
    require(rows and len(rows) == len(tiles), "Missing or duplicate tile")
    if args.tile:
        require(all(any(t["grid"] == g for t in rows) for g in args.tile), "Unknown grid cell")
    require(not bpy.data.libraries, "External Blender library")
    report = Counter(files=len(rows), images=sum(bool(i.packed_file) for i in bpy.data.images))
    actual = defaultdict(Counter)
    cache = {}
    for obj in scene.objects:
        if obj.type != "MESH":
            continue
        key = obj["geonexis_source"]
        t = tiles[key]
        parent = "Animatic Studio Foreground" if t.get("foreground", True) else "Animatic Studio Background"
        gx, gz = t["grid"]
        group = scene.collection.children[parent].children[f"Tile {gx}, {gz}"]
        require(tuple(obj.users_collection) == (group,), f"Wrong group for {obj.name}")
        fp = fingerprint(obj, (0, 0, 0), cache, info["textured"])
        actual[key][fp] += 1
        report.update(meshes=1, vertices=fp[1], faces=fp[2], corners=fp[3])
    report["materials"] = len(cache)
    cache.clear()
    require(actual.keys() == tiles.keys(), "Source coverage mismatch")
    for key, t in tiles.items():
        src = (root / t["scene"]).resolve(strict=True)
        require(src.parent == root / "tiles" and src.suffix == ".blend", key)
        require(src.stat().st_size == t["bytes"], f"Incomplete source {key}")
        tx, tz = t["origin_xz"]
        require([tx-x, z-tz, 0] == t["offset_blender_xyz"], key)
        bpy.ops.wm.open_mainfile(filepath=str(src), load_ui=False, use_scripts=False)
        expected = Counter(fingerprint(o, (tx-ox, oz-tz, -oy), cache, info["textured"])
                           for o in bpy.context.scene.objects if o.type == "MESH")
        cache.clear()
        require(expected == actual.pop(key), f"Mesh, placement, material or texture mismatch in {key}")
        require(expected.total() == t["meshes"] and
                sum(fp[1] for fp in expected.elements()) == t["vertices"] and
                sum(fp[2] for fp in expected.elements()) == t["quads"], f"Wrong totals for {key}")
    print("GEONEXIS_VERIFIED", json.dumps(dict(report, blender=bpy.app.version_string,
                                               origin=[ox, oy, oz])), flush=True)


if __name__ == "__main__":
    main()
