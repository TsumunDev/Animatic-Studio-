"""Assemble selected Animatic Studio tiles into a NEW .blend. Run with Blender."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import sys
import tempfile

import bpy
from mathutils import Vector

BRIDGE = Path(__file__).resolve().parent
LIMIT_TILES = 128
LIMIT_QUADS = 12000000
LIMIT_SOURCE_BYTES = 1536 * 1024**2


def main(args):
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--shared-materials", action="store_true", help="Fresh, generated shaders only")
    p.add_argument("--all", action="store_true", help="all tiles (bounded)")
    p.add_argument("--tile", action="append", nargs=2, type=int, default=[], metavar=("TX", "TZ"))
    p.add_argument("--scene-preset", choices=("raw", "preview", "isometric"),
                   help="override the package scene preset (originally raw)")
    p.add_argument("--package", type=Path, default=BRIDGE)
    p.add_argument("--origin", nargs=3, type=int, metavar=("X","Y","Z"))
    a = p.parse_args(args)
    package = a.package.resolve(strict=True)
    if a.all == bool(a.tile):
        p.error("choose either --all or one or more --tile TX TZ")
    dst = a.out.expanduser()
    if dst.suffix.lower() != ".blend":
        p.error("output must end in .blend")
    dst = dst.parent.resolve(strict=True) / dst.name
    if dst.is_relative_to(package / "tiles") or os.path.lexists(dst):
        p.error("output exists or is inside the source tiles directory")
    if any((folder / "level.dat").exists() or folder.name.lower() in ("region", "entities", "poi")
           for folder in dst.parents):
        p.error("destination dans une sauvegarde")
    manifest = package / "manifest.json"
    if manifest.resolve().parent != package or manifest.stat().st_size > 32*1024**2:
        p.error("invalid manifest")
    info = json.loads(manifest.read_bytes())
    if info.get("format") not in ("geonexis-tiled-blend/1", "geonexis-tiled-blend/2"):
        raise ValueError("unknown tile manifest")
    scene_preset = a.scene_preset or info.get("scene_preset", "raw")
    if scene_preset not in ("raw", "preview", "isometric"):
        raise ValueError("invalid scene preset in manifest")
    if (type(info.get("textured")) is not bool or not isinstance(info["tiles"], list)
            or len(info["tiles"]) > 16384 or (package / "tiles").resolve(strict=True) != package / "tiles"):
        p.error("invalid tile list or directory")
    by_grid = {}
    for tile in info["tiles"]:
        if tile["status"] == "written":
            if (len(tile["grid"]) != 2 or any(type(n) is not int or not 0 <= n < 16384 for n in tile["grid"])
                    or any(type(tile[k]) is not int or tile[k] <= 0 for k in ("bytes", "quads", "vertices", "meshes"))):
                p.error("invalid grid coordinates or counters")
            by_grid.setdefault(tuple(tile["grid"]), []).append(tile)
        elif tile["status"] not in ("empty_geometry", "no_stored_chunks"):
            p.error("unknown tile status")
    ids = list(by_grid) if a.all else list(dict.fromkeys(map(tuple, a.tile)))
    if not ids or any(index not in by_grid for index in ids):
        raise ValueError("empty or invalid tile selection; see manifest.json")
    tiles = [tile for index in ids for tile in by_grid[index]]
    if (len(tiles) > LIMIT_TILES or sum(t["quads"] for t in tiles) > LIMIT_QUADS
            or sum(t["bytes"] for t in tiles) > LIMIT_SOURCE_BYTES):
        raise ValueError("too many quads, tiles, or source bytes; select fewer with --tile")
    anchor_x, anchor_z = info["world_origin_xz"]
    ox, oy, oz = a.origin or (anchor_x, 0, anchor_z)
    if any(type(n) is not int or abs(n) > 30_000_000 for n in (anchor_x, anchor_z, ox, oy, oz)):
        p.error("invalid world origin")
    seen = set()
    sources = []
    for tile in tiles:
        x,z = tile["origin_xz"]
        if ([x,z] != [16*n for n in tile["bounds_inclusive_chunks"][:2]]
                or tile["offset_blender_xyz"] != [x-anchor_x,anchor_z-z,0]
                or any(type(n) is not int or abs(n) > 30_000_000 for n in (x,z))):
            p.error("invalid sector coordinates or counters")
        rel = Path(tile["scene"])
        if rel.parent != Path("tiles") or ":" in rel.name or rel.suffix.lower() != ".blend":
            p.error("invalid sector path")
        src = (package / rel).resolve(strict=True)
        if (src.parent != package / "tiles" or src.suffix.lower() != ".blend"
                or src in seen or src.stat().st_size != tile["bytes"]):
            p.error("invalid, duplicate or incomplete sector")
        seen.add(src)
        sources.append(src)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.name = "Animatic Studio | Tiled terrain"
    scene["geonexis_world_origin_xz"] = [ox, oz]
    scene["geonexis_world_origin_xyz"] = [ox, oy, oz]
    images = {}
    materials = {}
    if info.get("rules"):
        scene["geonexis_rules"] = info["rules"]
    scene["geonexis_length_unit"] = "One Minecraft block"
    if "bounds_inclusive_blocks_xz" in info:
        scene["geonexis_bounds_inclusive_blocks_xz"] = info["bounds_inclusive_blocks_xz"]
    if info["y_range"] is not None:
        scene["geonexis_y_range"] = info["y_range"]
    groups = {}
    for foreground, name in ((True, "Animatic Studio Foreground"), (False, "Animatic Studio Background")):
        groups[foreground] = bpy.data.collections.new(name)
        scene.collection.children.link(groups[foreground])
    low = [float("inf")] * 3
    high = [float("-inf")] * 3
    logical_groups = {}
    for tile, src in zip(tiles, sources):
        tx, tz = tile["grid"]
        foreground = tile.get("foreground", True)  # v1 packages before Edit FG
        if type(foreground) is not bool:
            raise ValueError(f"tile {(tx, tz)}: foreground must be boolean")
        with bpy.data.libraries.load(str(src), link=False) as (available, loaded):
            loaded.objects = list(available.objects)
        objects = [obj for obj in loaded.objects if obj is not None and obj.type == "MESH"]
        if sum(len(obj.data.polygons) for obj in objects) != tile["quads"]:
            raise ValueError(f"{src.name}: polygon count differs from the manifest")
        if (len(objects) != tile["meshes"] or sum(len(o.data.vertices) for o in objects) != tile["vertices"]
                or any(o.library or o.data.library for o in objects)):
            raise ValueError(f"{src.name}: inconsistent or linked geometry")
        if info["textured"]:
            resolved = {}
            fingerprints = {}
            for obj in objects:
                if not obj.data.uv_layers:
                    raise ValueError(f"{src.name}: no UV")
                for slot, mat in enumerate(obj.data.materials):
                    if mat in resolved:
                        obj.data.materials[slot] = resolved[mat]
                        continue
                    if mat.get("geonexis_fallback"):
                        continue
                    nodes = [n for n in mat.node_tree.nodes if n.type == 'TEX_IMAGE']
                    if not nodes:
                        raise ValueError(f"{src.name}: no image")
                    for node in nodes:
                        im = node.image
                        if not im or not im.packed_file:
                            raise ValueError(f"{src.name}: missing packed image")
                        if im not in fingerprints:
                            fingerprints[im] = (im.get("geonexis_texture_id"), im.colorspace_settings.name,
                                                im.alpha_mode, hashlib.sha256(im.packed_file.data).digest())
                        node.image = images.setdefault(fingerprints[im], im)
                    signature = mat.get("geonexis_shader_v1")
                    shared = mat
                    if a.shared_materials and len(nodes) == 1 and isinstance(signature, str):
                        shared = materials.setdefault((signature, nodes[0].image), mat)
                    resolved[mat] = shared
                    if shared != mat:
                        obj.data.materials[slot] = shared
        grid = (tx, tz)
        if grid not in logical_groups:
            group = bpy.data.collections.new(f"Tile {tx}, {tz}")
            groups[foreground].children.link(group)
            logical_groups[grid] = (group, foreground)
        group, group_foreground = logical_groups[grid]
        if group_foreground != foreground:
            raise ValueError(f"tile {(tx, tz)}: inconsistent foreground among its parts")
        for obj in objects:
            group.objects.link(obj)
            x,z = tile["origin_xz"]
            obj.location += Vector((x-ox,oz-z,-oy))
            obj["geonexis_source"] = src.name
    bpy.context.view_layer.update()
    bpy.data.orphans_purge(do_recursive=True)
    for im in list(bpy.data.images):
        if im.users == 0 and im.packed_file:
            bpy.data.images.remove(im)
    for obj in scene.objects:
        for local in obj.bound_box:
            glob = obj.matrix_world @ Vector(local)
            for k, c in enumerate(glob):
                low[k], high[k] = min(low[k], c), max(high[k], c)
    # Append keeps temporary Library records until save. Only linked IDs matter.
    if any(item.library for pool in (bpy.data.objects, bpy.data.meshes, bpy.data.materials,
                                     bpy.data.images, bpy.data.node_groups) for item in pool):
        raise ValueError("external libraries are not supported")
    if info["textured"]:
        scene.view_settings.view_transform = "Standard"
    extent = (Vector(high) - Vector(low)).length
    center = (Vector(high) + Vector(low)) * 0.5
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == "VIEW_3D":
                view = area.spaces.active
                view.region_3d.view_distance = max(6, extent * 1.10)
                view.region_3d.view_location = center
                view.region_3d.view_rotation = Vector((0.95, -1.20, 0.90)).to_track_quat("Z", "Y")
                view.region_3d.view_perspective = "ORTHO"
                view.clip_end = max(view.clip_end, extent * 12)
                if info["textured"]:
                    view.shading.type = "SOLID"
                    view.shading.color_type = "TEXTURE"
                    view.overlay.show_overlays = False
    if scene_preset != "raw":
        sys.path.insert(0, str(BRIDGE))
        from blender_scene_preset import apply_scene_preset
        apply_scene_preset(bpy, scene_preset)
    with tempfile.TemporaryDirectory(prefix=".geonexis-assemble-", dir=dst.parent) as tmp:
        staged = Path(tmp) / "assembled.blend"
        status = bpy.ops.wm.save_as_mainfile(filepath=str(staged), check_existing=False,
                                            copy=True, compress=True, relative_remap=False)
        if "FINISHED" not in status:
            raise RuntimeError("Blender did not save the combined scene")
        with bpy.data.libraries.load(str(staged), link=False) as (available, _):
            if scene.name not in available.scenes or len(available.objects) < sum(t["meshes"] for t in tiles):
                raise RuntimeError("Blender cannot read the assembled scene")
        if os.name == "nt":
            os.rename(staged, dst)
        else:
            os.link(staged, dst)
    print("GEONEXIS_ASSEMBLED " + json.dumps({"blend": str(dst), "tiles": len(tiles),
          "quads": sum(t["quads"] for t in tiles), "origin_xz": [ox, oz],
          "meshes": sum(t["meshes"] for t in tiles), "vertices": sum(t["vertices"] for t in tiles),
          "open_requested": False, "open_launched": False, "blender_version": bpy.app.version_string,
          "textures": len(images), "mode": "textured" if info["textured"] else "proxy",
          "asset_issues": sorted({issue[:240] for t in tiles if isinstance(t.get("asset_issues"), list)
                                  for issue in t["asset_issues"][:128] if isinstance(issue, str)})[:128],
          "vanilla_cull": all(t.get("vanilla_cull") is True for t in tiles),
          "missing_faces": sum(t.get("missing_faces") or 0 for t in tiles),
          "missing_textures": sum(t.get("missing_textures") or 0 for t in tiles),
          "scene_preset": scene_preset}), flush=True)


if __name__ == "__main__":
    main(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
