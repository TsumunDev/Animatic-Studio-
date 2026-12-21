"""One background Blender for the entire Rust mesh stream. Blender 5.x."""
import argparse
import errno
import re
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import bpy
import numpy as np
from mathutils import Vector

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import pipeline
from assets import AssetPack
from blender_scene_preset import apply_scene_preset
from compact_palette import Palette
from compact_recovery import io_path, recovery_context, require_free_space


def check_active(watch):
    if watch is not None and not watch.is_dir():
        raise RuntimeError("Export annulé.")


def array(stream, count, dtype="<f4"):
    raw = stream.read(count * 4)
    if len(raw) != count * 4:
        raise ValueError("Maillage Rust tronqué.")
    return np.frombuffer(raw, dtype=dtype)


def instancer(collection):
    tree = bpy.data.node_groups.new("Animatic Studio | Instances de blocs", "GeometryNodeTree")
    for direction in ("INPUT", "OUTPUT"):
        tree.interface.new_socket(name="Geometry", in_out=direction, socket_type="NodeSocketGeometry")
    def add(kind, x, y):
        node = tree.nodes.new(kind)
        node.location = (x, y)
        return node
    source = add("NodeGroupInput", -460, 180)
    models = add("GeometryNodeCollectionInfo", -460, 10)
    models.inputs["Collection"].default_value = collection
    models.inputs["Separate Children"].default_value = True
    models.inputs["Reset Children"].default_value = True
    index = add("GeometryNodeInputNamedAttribute", -460, -200)
    index.data_type = "INT"
    index.inputs["Name"].default_value = "gx_model"
    instances = add("GeometryNodeInstanceOnPoints", -160, 150)
    instances.inputs["Pick Instance"].default_value = True
    # Keep only points and shared prototypes on disk. A mesh per evaluated
    # sector avoids one draw submission for each of the millions of instances.
    # The index has served its purpose. Propagating it to every realized vertex
    # retains millions of redundant integers in the dependency graph.
    remove = add("GeometryNodeRemoveAttribute", 70, 150)
    remove.inputs["Name"].default_value = "gx_model"
    realize = add("GeometryNodeRealizeInstances", 300, 150)
    realize.label = "Regrouper les instances du secteur"
    output = add("NodeGroupOutput", 540, 150)
    link = tree.links.new
    link(source.outputs[0], instances.inputs["Points"])
    link(models.outputs[0], instances.inputs["Instance"])
    link(index.outputs[0], instances.inputs["Instance Index"])
    link(instances.outputs[0], remove.inputs[0])
    link(remove.outputs[0], realize.inputs[0])
    link(realize.outputs[0], output.inputs[0])
    return tree


def position(p, origin):
    return (p[0]-origin[0], origin[2]-p[2], p[1]-origin[1])


class Builder:
    def __init__(self, palette, origin, foreground):
        self.palette, self.origin, self.foreground = palette, origin, foreground
        self.scene = bpy.context.scene
        self.groups = [bpy.data.collections.new("Animatic Studio " + layer) for layer in ("Background", "Foreground")]
        for group in self.groups:
            self.scene.collection.children.link(group)
        self.library = bpy.data.collections.new("Animatic Studio | Modèles locaux")
        self.points = []
        self.tiles = []
        self.meshes = self.vertices = self.stored = self.instances = self.realized = 0
        self.counts = []
        self.extents = []
        self.low = np.full(3, np.inf)
        self.high = -self.low
        self.focus_low, self.focus_high = self.low.copy(), self.high.copy()

    def extent(self, xyz, loc, layer):
        lo, hi = xyz.min(axis=0) + loc, xyz.max(axis=0) + loc
        # Bounds include protruding models and the actual spans of GN prototypes.
        # Store them in Blender coordinates, including the world origin shift.
        self.bounds = (lo.tolist(),hi.tolist())
        if "gx_min" in layer:
            layer["gx_min"] = np.minimum(layer["gx_min"], lo).tolist()
            layer["gx_max"] = np.maximum(layer["gx_max"], hi).tolist()
        else:
            layer["gx_min"], layer["gx_max"] = lo.tolist(), hi.tolist()
        self.low = np.minimum(self.low, lo)
        self.high = np.maximum(self.high, hi)
        if self.foreground and layer.name in self.groups[1].children:
            self.focus_low = np.minimum(self.focus_low, lo)
            self.focus_high = np.maximum(self.focus_high, hi)

    def mesh(self, stream, tag, args, layer):
        x, y, z, code, nv, nf = args
        if not (1 <= nf <= 600000 and 3 <= nv <= nf*4):
            raise ValueError("Taille de maillage inattendue.")
        xyz = array(stream, 3*nv).reshape((-1, 3))
        loops = array(stream, nf*4, "<i4")
        uv = array(stream, nf*8)
        slots = array(stream, nf, "<i4")
        if (loops.min() < 0 or loops.max() >= nv or slots.min() < 0 or slots.max() >= len(self.palette.materials)
                or not np.isfinite(uv).all() or not np.isfinite(xyz).all()):
            raise ValueError("Indices ou coordonnées hors limites.")
        colors = None
        if tag in ("C","D"):
            raw = stream.read(nf*16)
            if len(raw)!=nf*16:
                raise ValueError("Teintes tronquées.")
            colors = np.frombuffer(raw, dtype=np.uint8).astype(np.float32)/255
            if tag=="D":
                tag="B"
        loc = position((x, y, z), self.origin)
        name = f"Terrain {x} {z} · {self.meshes}"
        if tag == "T":
            if code != len(self.counts):
                raise ValueError("Prototype hors séquence.")
            self.counts.append(nf)
            self.extents.append((xyz.min(axis=0), xyz.max(axis=0)))
            name = f"GX modèle {code:05}"
            layer = self.library
            loc = (0, 0, 0)
        else:
            self.extent(xyz, loc, layer)
            self.realized += nf
            if tag == "B":
                pivot = np.array([0.5, -0.5, 0.5], np.float32)
                name = f"{self.palette.ids[code]} · {x} {y} {z}"
                xyz = xyz-pivot
                loc = np.asarray(loc)+pivot
        mesh = bpy.data.meshes.new(name)
        mesh.vertices.add(nv)
        mesh.vertices.foreach_set("co", xyz.ravel())
        mesh.loops.add(len(loops))
        mesh.loops.foreach_set("vertex_index", loops)
        mesh.polygons.add(nf)
        mesh.polygons.foreach_set("loop_start", np.arange(0, 4*nf, 4, dtype=np.int32))
        used, local = np.unique(slots, return_inverse=True)
        for i in used:
            mesh.materials.append(self.palette.materials[i])
            self.palette.used.add(int(i))
        mesh.polygons.foreach_set("material_index", local.astype(np.int32).ravel())
        layer_uv = mesh.uv_layers.new(name="UVMap", do_init=False)
        layer_uv.uv.foreach_set("vector", uv)
        if colors is not None:
            attr = mesh.color_attributes.new(name="gx_biome", type="BYTE_COLOR", domain="CORNER")
            attr.data.foreach_set("color_srgb", colors)
        mesh.update(calc_edges=True)
        # Blender 5.3 creates smooth polygons by default. Averaging normals
        # across touching, opposite leaf faces can turn entire quads black.
        mesh.shade_flat()
        obj = bpy.data.objects.new(name, mesh)
        obj.location = loc
        if tag == "B":
            obj["geonexis_xyz"] = [x, y, z]
            obj["geonexis_block_id"] = self.palette.ids[code]
        layer.objects.link(obj)
        if tag != "T":
            obj["gx_min"],obj["gx_max"] = self.bounds
        self.stored += nf
        self.meshes += 1
        self.vertices += nv

    def point_cloud(self, stream, args, layer):
        x, y, z, count = args
        if not 0 < count <= 400000:
            raise ValueError("Lot d’instances invalide.")
        data = array(stream, 4*count, "<i4").reshape((-1, 4))
        idx = data[:, 3].copy()
        if idx.min() < 0 or idx.max() >= len(self.counts):
            raise ValueError("Modèle absent de la bibliothèque.")
        xyz = data[:, :3].astype(np.float32)
        mesh = bpy.data.meshes.new(f"Répétitions {x} {z}")
        mesh.vertices.add(count)
        mesh.vertices.foreach_set("co", xyz.ravel())
        attr = mesh.attributes.new("gx_model", "INT", "POINT")
        attr.data.foreach_set("value", idx)
        mesh.update()
        obj = bpy.data.objects.new(mesh.name, mesh)
        loc = position((x, y, z), self.origin)
        obj.location = loc
        layer.objects.link(obj)
        self.points.append(obj)
        self.instances += count
        self.realized += int(np.array(self.counts, np.int64)[idx].sum())
        # Bound peak scratch space independently of the size of the GN lot.
        extents = np.asarray(self.extents)
        lo, hi = np.full(3, np.inf), np.full(3, -np.inf)
        for start in range(0, count, 32768):
            chunk = slice(start, start + 32768)
            spans = extents[idx[chunk]]
            lo = np.minimum(lo, (xyz[chunk] + spans[:, 0]).min(axis=0))
            hi = np.maximum(hi, (xyz[chunk] + spans[:, 1]).max(axis=0))
        self.extent(np.stack((lo, hi)), loc, layer)
        obj["gx_min"],obj["gx_max"] = self.bounds

    def read(self, stream, watch, options):
        zones = {}
        x0, z0, x1, z1 = options.bounds
        # Keep region switches near 256 blocks even with 128-block draw batches.
        zone_side = min(8, 16 // options.side)
        span = zone_side * options.side * 16
        layer = active_zone = None
        tile_start = 0
        tiles = grid_bytes = sections = done = 0
        while True:
            check_active(watch)
            record = stream.readline(257)
            if not record.endswith(b"\n"):
                raise ValueError("Flux de scène interrompu.")
            tag, *nums = record.decode("ascii").split()
            args = list(map(int, nums))
            if tag in ("S", "E") and active_zone is not None:
                active_zone["geonexis_quads"] = active_zone.get("geonexis_quads", 0) + self.realized - tile_start
            if tag == "G":
                tiles, sections, grid_bytes = args
            elif tag == "S":
                if watch:
                    print(f"GX_STEP {done} {tiles}", flush=True)
                done += 1
                tx, tz = args
                self.tiles.append((tx, tz))
                tile_start = self.realized
                active_zone = None
                layer = bpy.data.collections.new(f"Tile {tx}, {tz}")
                front = not self.foreground or (tx, tz) in self.foreground
                parent = self.groups[int(front)]
                if options.focus and not front:
                    # Independent viewport switches. Never disable a zone for rendering.
                    key = (tx // zone_side, tz // zone_side)
                    if key not in zones:
                        x, z = x0 * 16 + key[0]*span, z0 * 16 + key[1]*span
                        xmax = min(x+span, (x1+1)*16) - 1
                        zmax = min(z+span, (z1+1)*16) - 1
                        zone = bpy.data.collections.new(f"Zone X {x}…{xmax} Z {z}…{zmax}")
                        zone.hide_viewport = True
                        parent.children.link(zone)
                        zones[key] = zone
                    active_zone = parent = zones[key]
                parent.children.link(layer)
            elif tag in ("M", "B", "T", "C", "D") and layer:
                self.mesh(stream, tag, args, layer)
            elif tag == "P" and layer:
                self.point_cloud(stream, args, layer)
            elif tag == "E":
                before, saved, stored, instances, prototypes, missing, individual = args
                if (before-saved, stored, instances, prototypes) != (self.realized, self.stored, self.instances, len(self.counts)):
                    raise ValueError("Discordance des compteurs de faces ou d’instances.")
                if done != tiles:
                    raise ValueError("Nombre de secteurs incohérent.")
                if watch:
                    print(f"GX_STEP {tiles} {tiles}", flush=True)
                return dict(tiles=tiles, zones=len(zones), sections=sections, grid_bytes=grid_bytes, quads=self.realized, unmerged=before, merged=saved, stored=stored,
                            instances=instances, prototypes=prototypes, missing_faces=missing,
                            individual_objects=individual, meshes=self.meshes, vertices=self.vertices)
            else:
                raise ValueError("Enregistrement de scène inconnu.")

    def finish(self, preset, focus):
        if self.points:
            tree = instancer(self.library)
            for obj in self.points:
                obj.modifiers.new("Blocs répétés", "NODES").node_group = tree
        scene = self.scene
        scene["geonexis_world_origin_xyz"] = self.origin
        scene["geonexis_world_origin_xz"] = self.origin[::2]
        scene["geonexis_compact"] = 1
        scene["geonexis_flat"] = True
        scene.view_settings.view_transform = "Standard"
        lo, hi = Vector(self.low), Vector(self.high)
        apply_scene_preset(bpy, preset, (lo, hi))
        clip = (hi-lo).length * 12
        if focus:
            lo, hi = Vector(self.focus_low), Vector(self.focus_high)
        for screen in bpy.data.screens:
            for area in screen.areas:
                if focus and area.type == "OUTLINER":
                    area.spaces.active.show_restrict_column_viewport = True
                if area.type == "VIEW_3D":
                    view = area.spaces.active
                    view.shading.type = "SOLID"
                    view.shading.color_type = "TEXTURE"
                    view.overlay.show_overlays = False
                    view.region_3d.view_distance = max(4., (hi-lo).length * 1.10)
                    view.region_3d.view_location = (lo+hi)*0.5
                    view.region_3d.view_rotation = Vector((0.95,-1.20,0.90)).to_track_quat("Z","Y")
                    view.region_3d.view_perspective = "ORTHO"
                    view.clip_end = max(view.clip_end, clip)
        bpy.context.view_layer.update()
        bpy.data.orphans_purge(do_recursive=True)


def build(a, folder, anchors):
    cmd = [a.engine, "compact", a.world, *a.bounds, a.side]
    if a.rules:
        cmd.extend(pipeline.rule_flags(a.rules))
    if a.y_range:
        cmd.append("--y-range="+a.y_range)
    cmd.extend(pipeline.crop_flags(a.xz_range))
    if a.appearance:
        cmd.extend(["--appearance",a.appearance])
    if a.work:
        # The engine also checks the actual grid and the resolved model palette.
        cmd.extend(["--work", a.work, recovery_context(a, lambda: check_active(a.watch))])
    if a.ray_partition:
        cmd.append("--ray-partition")
    if a.dense:
        cmd.append("--dense")
    elif a.expanded:
        cmd.append('--expanded')
    elif a.no_instances:
        cmd.append('--no-instances')
    start = time.perf_counter()
    with AssetPack([a.assets, *a.pack]) as pack, tempfile.TemporaryFile(dir=folder) as err:
        palette = Palette(pack, folder, not a.no_fusion, a.no_fusion_texture)
        flags = subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0
        from blender_navigation import available_ram
        free = available_ram()
        env = os.environ.copy()
        env["GEONEXIS_SCRATCH"] = str(folder)
        env.pop("GEONEXIS_FREE_MIB", None)
        if free is not None:
            env["GEONEXIS_FREE_MIB"] = str(free // 1024**2)
        with subprocess.Popen(list(map(str, cmd)), env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              stderr=err, creationflags=flags) as proc:
            try:
                check_active(a.watch)
                palette.exchange(proc, lambda: check_active(a.watch))
                check_active(a.watch)
                ready = time.perf_counter()
                builder = Builder(palette, a.origin, set(map(tuple, a.foreground)))
                result = builder.read(proc.stdout, a.watch, a)
                if proc.stdout.read(1) or proc.wait():
                    raise ValueError("Flux de scène incomplet.")
            except BaseException as exc:
                if proc.poll() is None:
                    proc.kill()
                proc.wait()
                err.seek(0)
                detail = err.read(4096).decode("utf-8", "replace")
                if detail and (a.watch is None or a.watch.is_dir()):
                    if "GX_STORAGE_FULL" in detail.splitlines():
                        raise OSError(errno.ENOSPC, "Disque de travail plein.") from exc
                    raise RuntimeError(detail) from exc
                raise
        done = time.perf_counter()
        err.seek(0)
        for line in err.read(4096).splitlines():
            if line.startswith(b"GX_RESUME ") and a.work:
                _, key, reused = line.decode("ascii").split()
                if not re.fullmatch("gx2-[0-9a-f]{64}-[0-9a-f]{16}", key):
                    raise ValueError("Identité de reprise incorrecte.")
                a.journal = (key, builder.tiles)
                result["resumed"] = int(reused)
            if line.startswith(b"GX_READERS "):
                result["readers"] = int(line.split()[1])
            if line.startswith(b"GX_TIMES "):
                _, read_ms, stream_ms = line.split()
                result.update(read_ms=int(read_ms), stream_ms=int(stream_ms))
        mats = palette.mats
        images = {node.image for i in palette.used for node in palette.materials[i].node_tree.nodes if node.type == "TEX_IMAGE"}
        conflicts = sorted((image for image in images if image and "geonexis_shadowed_packs" in image),
                           key=lambda image: image["geonexis_texture_id"])
        builder.scene["geonexis_texture_conflicts"] = len(conflicts)
        result["texture_conflicts"] = len(conflicts)
        result["texture_examples"] = [
            dict(texture=image["geonexis_texture_id"], winner=image["geonexis_pack_rank"],
                 shadowed=list(image["geonexis_shadowed_packs"])) for image in conflicts[:16]]
        result.update(textures=len(images), materials=len(palette.used), missing_textures=len(mats.missing_textures),
                      asset_issues=sorted(pack.issues)[:100], palette_s=ready-start, geometry_s=done-ready)
        if a.focus:
            if not any(len(c.objects) for c in builder.groups[1].children):
                raise ValueError("Aucun secteur visible au premier plan. Modifie le marquage FG.")
        if palette.options:
            import compact_effects
            compact_effects.apply(palette,builder.scene)
            builder.scene["geonexis_appearance"] = json.dumps(palette.options, sort_keys=True)
            result["appearance"]=palette.options
            if palette.options["fluids"]:
                result["asset_issues"]=[s for s in result["asset_issues"] if s not in ("unsupported_fluid_height_flow","unsupported_waterlogged_fluid_overlay")]
        if a.motion and palette.options.get("animate") and a.timeline != [
                palette.options[k] for k in ("first", "last", "fps")]:
            raise ValueError("La plage et la cadence doivent être communes aux textures et aux mouvements.")
        if anchors is not None:
            prior_issues = set(pack.issues)
            from compact_entities import add_anchors
            add_anchors(a, builder.scene, anchors, position, check_active, pack, folder, result)
            if a.entity_models and anchors:
                bpy.context.view_layer.update()
                for obj in bpy.data.collections["Animatic Studio Entities"].objects:
                    if obj.type == "MESH":
                        for co in obj.bound_box:
                            point = obj.matrix_world @ Vector(co)
                            builder.low = np.minimum(builder.low, point)
                            builder.high = np.maximum(builder.high, point)
                result["asset_issues"] = sorted(set(result["asset_issues"]) | (pack.issues - prior_issues))[:100]
        builder.finish(a.scene_preset, a.focus)
        if anchors and not a.entity_models:
            for screen in bpy.data.screens:
                for area in screen.areas:
                    if area.type == "VIEW_3D":
                        area.spaces.active.overlay.show_overlays = True
        if a.motion:
            import entity_motion
            entity_motion.finish(a, builder.scene, result, check_active)
    return result


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("world", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("bounds", type=int, nargs=4)
    parser.add_argument("--engine", "--geonexis", dest="engine", required=True, type=Path)
    parser.add_argument("--assets", required=True, type=Path)
    parser.add_argument("--pack", type=Path, action="append", default=[])
    parser.add_argument("--scene-preset", choices=("raw","preview","isometric"), default="raw")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--dense", action="store_true")
    parser.add_argument("--appearance")
    parser.add_argument("--ray-partition", action="store_true")
    parser.add_argument("--no-fusion", action="store_true")
    parser.add_argument("--no-fusion-texture", action="append", default=[])
    parser.add_argument("--focus", action="store_true")
    parser.add_argument("--entity-types")
    parser.add_argument("--entity-models", action="store_true")
    parser.add_argument("--motion")
    parser.add_argument("--timeline", type=int, nargs=3, metavar=("START","END","FPS"))
    parser.add_argument("--watch", type=Path)
    parser.add_argument("--work", type=Path)
    mode.add_argument("--no-instances", action="store_true")
    mode.add_argument("--expanded", action="store_true", help="QA sans fusion ni instanciation")
    parser.add_argument("--rules")
    parser.add_argument("--side", type=int, default=2)
    parser.add_argument("--origin", nargs=3, type=int)
    parser.add_argument("--foreground", nargs=2, type=int, action="append", default=[])
    parser.add_argument("--y-range")
    parser.add_argument("--xz-range", nargs=4, type=int, help="X Z min et max inclus en blocs")
    a = parser.parse_args(sys.argv[sys.argv.index("--")+1:])
    import entity_motion
    entity_motion.validate(a)
    check_active(a.watch)
    if len(a.no_fusion_texture)>64 or any(len(t)>192 or not re.fullmatch(r"[a-z0-9._-]+:[a-z0-9._/-]+",t)
                                         or any(s in ("", ".", "..") for s in t.split(":")[1].split("/"))
                                         for t in a.no_fusion_texture):
        raise ValueError("Liste de textures invalide.")
    if not 1 <= a.side <= 8:
        raise ValueError("Taille de secteur invalide.")
    if a.focus and not a.foreground:
        raise ValueError("Marque au moins une case avec Éditer FG.")
    a.world, a.out = pipeline.checked_paths(a.world, a.out)
    pipeline.checked_bounds(a.bounds)
    if a.xz_range is not None:
        x0, z0, x1, z1 = a.xz_range
        if x0 > x1 or z0 > z1 or any(not -30_000_000 <= v < 30_000_000 for v in a.xz_range):
            raise pipeline.PipelineError("Bornes X/Z en blocs inversées ou hors des limites de Minecraft Java.")
        if [v // 16 for v in a.xz_range] != a.bounds:
            raise pipeline.PipelineError("Le cadre X/Z en blocs doit correspondre exactement aux chunks sélectionnés.")
    if any((p/"level.dat").exists() or p.name.lower() in ("region","poi","entities") for p in a.out.parents):
        raise ValueError("Choisis un dossier hors de la sauvegarde.")
    if any(a.out.is_relative_to(path.resolve()) for path in [a.assets, *a.pack]):
        raise ValueError("Sortie dans un dossier de ressources.")
    a.origin = a.origin or [a.bounds[0]*16, 0, a.bounds[1]*16]
    if any(abs(v)>30_000_000 for v in a.origin):
        raise ValueError("Origine hors des limites.")
    if a.work:
        a.work = a.work.resolve(strict=True)
        if (not a.work.is_dir() or a.work.is_relative_to(pipeline.protected_world_root(a.world))
                or any(a.work.is_relative_to(p.resolve()) for p in [a.assets, *a.pack])
                or any((p/"level.dat").exists() or p.name.lower() in ("region","poi","entities")
                       for p in [a.work, *a.work.parents])):
            raise ValueError("Travail hors du monde et des ressources uniquement.")
    bpy.ops.wm.read_factory_settings(use_empty=True)
    parent = io_path(a.out.parent)
    require_free_space(parent)
    if a.work:
        require_free_space(io_path(a.work))
    with tempfile.TemporaryDirectory(prefix=".gx-", dir=parent) as temp:
        path = Path(temp)/"scene.blend"
        with tempfile.TemporaryDirectory(prefix=".gx-assets-", dir=io_path(a.work) if a.work else temp) as scratch:
            anchors = None
            if a.entity_types is not None:
                from compact_entities import read_anchors
                anchors = read_anchors(a, scratch, check_active)
            result = build(a, Path(scratch), anchors)
        scene = bpy.context.scene
        scene["geonexis_bounds_chunks"] = a.bounds
        if a.xz_range is not None:
            scene["geonexis_bounds_blocks_xz"] = a.xz_range
            result["bounds_blocks_xz"] = a.xz_range
        scene["geonexis_focus"] = a.focus
        scene["geonexis_ray_partition"] = a.ray_partition
        scene["geonexis_dense"] = a.dense
        scene["geonexis_tiles"] = result["tiles"]
        scene["geonexis_zones"] = result["zones"]
        scene["geonexis_sector_chunks"] = a.side
        # Portable desktop options only. Never include world or pack paths.
        motion = dict(visible=a.entity_models, salute="armor_stand" in a.motion,
                      spin="item" in a.motion, plants="plants" in a.motion,
                      idle="idle" in a.motion, walk="walk" in a.motion)
        if a.timeline:
            motion.update(zip(("first","last","fps"), a.timeline))
        replay = dict(format="blend", visual="textured", compact=True, tile_side=a.side,
                      foreground=a.foreground, focus=a.focus, instances=not (a.no_instances or a.expanded),
                      dense=a.dense, face_fusion=not (a.no_fusion or a.expanded),
                      no_fusion=a.no_fusion_texture, ray_partition=a.ray_partition,
                      entity_types=a.entity_types.split(",") if a.entity_types else [],
                      motion=motion, scene_preset=a.scene_preset, crop_y=bool(a.y_range),
                      y_bounds=[int(n) for n in a.y_range.split(",")] if a.y_range else None,
                      bounds=a.bounds, block_bounds=a.xz_range)
        replay_text = json.dumps(replay, sort_keys=True, separators=(",",":"))
        if len(replay_text) <= 8192:
            scene["geonexis_replay"] = replay_text
        scene["geonexis_zone_side"] = min(8, 16 // a.side)
        if a.rules:
            scene["geonexis_rules"] = a.rules
        if a.y_range:
            scene["geonexis_y_range"] = [int(x) for x in a.y_range.split(",")]
        for key in ("stored", "quads", "instances", "merged", "unmerged", "prototypes"):
            scene["geonexis_"+key] = result[key]
        start = time.perf_counter()
        check_active(a.watch)
        require_free_space(parent)
        status = bpy.ops.wm.save_as_mainfile(filepath=str(path), copy=True, compress=True,
                                              check_existing=False, relative_remap=False)
        if "FINISHED" not in status:
            raise RuntimeError("Échec de l’enregistrement.")
        with bpy.data.libraries.load(str(path), link=False) as (available, _):
            if scene.name not in available.scenes or len(available.meshes) < result["meshes"]:
                raise RuntimeError("Vérification de la scène impossible.")
        check_active(a.watch)
        pipeline.publish(path, io_path(a.out))
        if a.work and hasattr(a, "journal"):
            # Never recursively remove a user-selected directory or a stale job.
            key, tiles = a.journal
            root = io_path(a.work/key)
            owner = root/"owner"
            try:
                if root.resolve(strict=True) != root or owner.resolve(strict=True) != owner:
                    raise OSError("Reprise déplacée")
                with owner.open("rb") as file:
                    if file.read(100) != key.encode("ascii"):
                        raise OSError("Reprise étrangère")
                    for tx,tz in tiles:
                        (root/f"{tx}_{tz}.mesh").unlink(missing_ok=True)
                owner.unlink()
                root.rmdir()
            except OSError:
                result["checkpoint_retained"] = True
        result.update(save_s=time.perf_counter()-start, blend=str(a.out), origin_xz=a.origin[::2],
                      open_requested=False,open_launched=False, mode="textured",
                      blender_version=bpy.app.version_string,scene_preset=a.scene_preset)
        print("GEONEXIS_COMPACT "+json.dumps(result,ensure_ascii=True), flush=True)


if __name__ == "__main__":
    try:
        main()
    except (OSError, pipeline.PipelineError) as exc:
        # pipeline.publish wraps the filesystem error with the destination.
        cause = exc if isinstance(exc, OSError) else exc.__cause__
        if isinstance(cause, OSError) and cause.errno == errno.ENOSPC:
            print("GX_STORAGE_FULL", flush=True)
        raise
