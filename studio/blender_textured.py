"""Create a bounded, textured Blender scene from Animatic Studio blocks NDJSON and local packs."""

import argparse
from array import array
from collections import Counter
import json
import math
from pathlib import Path
import struct
import sys
import tempfile

import bpy
from mathutils import Matrix, Vector

# Blender's embedded Python does not consistently add the script's directory.
sys.path.insert(0, str(Path(__file__).resolve().parent))
from assets import AssetPack

DIRECTIONS = {name: 1 << idx for idx, name in enumerate(
    ("west", "east", "down", "up", "north", "south"))}
MAX_LINE_BYTES = 64 * 1024
MAX_BLOCKS = 300_000
MAX_QUADS = 1_000_000
MAX_BATCH_QUADS = 16_384
MAX_IMAGES = 2_048
MAX_MATERIALS = 4_096
MAX_PACKED_BYTES = 256 * 1024 * 1024
MAX_PIXELS = 32 * 1024 * 1024
MAX_IMAGE_PIXELS = 4 * 1024 * 1024
MAX_IMAGE_BYTES = 16 * 1024 * 1024
PNG_HEADER = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR"


def coordinate(value, low=-30_000_000, high=30_000_000):
    if type(value) is not int or not low <= value <= high:
        raise ValueError(f"Coordonnée Animatic Studio invalide : {value!r}")
    return value


def records(filepath):
    with filepath.open("rb") as f:
        while line := f.readline(MAX_LINE_BYTES + 1):
            if len(line) > MAX_LINE_BYTES:
                raise ValueError("Enregistrement NDJSON trop long.")
            record = json.loads(line)
            if not isinstance(record, dict):
                raise ValueError("Enregistrement NDJSON inattendu.")
            yield record


def animation_uv(meta, width, height):
    """UV scale/offset to sample the first listed frame, or the whole static PNG."""
    if not isinstance(meta, dict) or not isinstance(meta.get("animation"), dict):
        return None
    size = meta["animation"]
    fw = size.get("width")
    fh = size.get("height")
    if fw is None and fh is None:
        fw = fh = min(width, height)
    elif fw is None:
        fw = width
    elif fh is None:
        fh = height
    if (type(fw) is not int or type(fh) is not int or not (1 <= fw <= width and 1 <= fh <= height)
            or width % fw or height % fh):
        return None
    frames = size.get("frames")
    first = frames[0] if isinstance(frames, list) and frames else 0
    idx = first.get("index") if isinstance(first, dict) else first
    nx, ny = width // fw, height // fh
    if type(idx) is not int or not 0 <= idx < nx * ny:
        idx = 0
    return (fw / width, fh / height, (idx % nx) * fw / width, 1 - (idx // nx + 1) * fh / height)


def tint_for(face, block):
    if not face.tint:
        return None
    if "water" in block:
        return (0.32, 0.53, 0.90)
    if "leaves" in block or "vine" in block:
        return (0.30, 0.55, 0.18)
    return (0.32, 0.64, 0.22)


class Materials:
    def __init__(self, assets, scratch):
        self.assets = assets
        self.scratch = scratch
        self.entries = {}
        self.images = {}
        self.pixels = self.packed_bytes = self.animated_images = self.loaded_images = 0
        self.missing_textures = set()
        self.missing_material = None

    def image(self, texture):
        if texture in self.images:
            return self.images[texture]
        if len(self.images) >= MAX_IMAGES:
            raise ValueError(f"Limite Studio : {MAX_IMAGES} textures référencées.")
        ranks = []
        data = self.assets.texture_bytes(texture, ranks=ranks, conflicts=True)
        result = None
        if data and len(data) >= 33 and len(data) <= MAX_IMAGE_BYTES and data.startswith(PNG_HEADER):
            w, h = struct.unpack_from(">II", data, 16)
            pixels = w * h
            if 0 < pixels <= MAX_IMAGE_PIXELS and max(w, h) <= 8192:
                if self.pixels + pixels > MAX_PIXELS or self.packed_bytes + len(data) > MAX_PACKED_BYTES:
                    raise ValueError("Budget d'images Studio dépassé. Choisis une sélection plus petite.")
                temp = self.scratch / f"texture-{len(self.images)}.png"
                temp.write_bytes(data)
                image = None
                try:
                    image = bpy.data.images.load(str(temp), check_existing=False)
                    if tuple(image.size) != (w, h) or not image.has_data:
                        raise ValueError("Le PNG n'a pas été décodé.")
                    image.alpha_mode = "STRAIGHT"
                    image.pack()
                    if image.packed_file is None:
                        raise ValueError("Impossible d'intégrer le PNG.")
                except (RuntimeError, ValueError):
                    if image is not None:
                        bpy.data.images.remove(image)
                else:
                    image.name = "Geo | " + texture
                    image.filepath = "//Animatic-Studio-packed/" + temp.name
                    image["geonexis_texture_id"] = texture
                    image["geonexis_pack_rank"] = ranks[0]
                    if len(ranks) > 1:
                        image["geonexis_shadowed_packs"] = ranks[1:]
                    transform = animation_uv(self.assets.texture_metadata(texture, ranks[0]), w, h)
                    if transform is not None:
                        self.animated_images += 1
                    result = image, transform
                    self.pixels += pixels
                    self.packed_bytes += len(data)
                    self.loaded_images += 1
                finally:
                    temp.unlink()
        self.images[texture] = result
        if result is None:
            self.missing_textures.add(texture)
        return result

    def get(self, face, block):
        source = self.image(face.texture) if face.texture else None
        if source is None:
            if self.missing_material is None:
                mat = bpy.data.materials.new("Geo | Texture manquante")
                mat.diffuse_color = (1.0, 0.02, 0.62, 1.0)
                mat.use_nodes = True
                mat.node_tree.nodes.get("Principled BSDF").inputs["Base Color"].default_value = mat.diffuse_color
                mat["geonexis_fallback"] = True
                self.missing_material = mat
            return self.missing_material, None, True, False
        image, transform = source
        tint = tint_for(face, block)
        key = (face.texture, tint)
        mat = self.entries.get(key)
        if mat is None:
            if len(self.entries) >= MAX_MATERIALS:
                raise ValueError(f"Limite Studio : {MAX_MATERIALS} matériaux texturés.")
            label = "Geo | " + face.texture + (" [teinte]" if tint else "")
            mat = bpy.data.materials.new(label)
            mat.use_nodes = True
            mat.use_backface_culling = False
            mat["geonexis_texture_id"] = face.texture
            # Same generated shader, same texture and same colour are interchangeable.
            mat["geonexis_shader_v1"] = json.dumps(key, separators=(",", ":"))
            if hasattr(mat, "surface_render_method"):
                mat.surface_render_method = "DITHERED"
            elif hasattr(mat, "blend_method"):
                mat.blend_method = "HASHED"
            nt = mat.node_tree
            shader = nt.nodes.get("Principled BSDF")
            shader.inputs["Roughness"].default_value = 1.0
            shader.inputs["Specular IOR Level"].default_value = 0.0
            tex = nt.nodes.new("ShaderNodeTexImage")
            tex.label = face.texture
            tex.image = image
            tex.interpolation = "Closest"
            tex.extension = "CLIP"
            tex.location = (-500, 140)
            nt.nodes.active = tex
            color = tex.outputs["Color"]
            if tint:
                mix = nt.nodes.new("ShaderNodeMixRGB")
                mix.label = "Teinte indicative, sans calcul de biome"
                mix.blend_type = "MULTIPLY"
                mix.inputs[0].default_value = 1.0
                mix.inputs[2].default_value = (*tint, 1.0)
                mix.location = (-220, 100)
                nt.links.new(color, mix.inputs[1])
                color = mix.outputs[0]
                mat.diffuse_color = (*tint, 1.0)
            nt.links.new(color, shader.inputs["Base Color"])
            nt.links.new(tex.outputs["Alpha"], shader.inputs["Alpha"])
            self.entries[key] = mat
        return mat, transform, False, bool(tint)


class Batch:
    def __init__(self):
        self.mesh_count = 0
        self.vertex_count = 0
        self.min_xyz = [math.inf] * 3
        self.max_xyz = [-math.inf] * 3
        self.reset()

    def reset(self):
        self.chunk = None
        self.index = {}
        self.verts = []
        self.faces = []
        self.uv = array("f")
        self.material_index = array("i")
        self.slots = {}
        self.materials = []

    def add(self, verts, uv, mat, chunk):
        if self.chunk != chunk or len(self.faces) == MAX_BATCH_QUADS:
            self.flush()
            self.chunk = chunk
        idx = []
        for v in verts:
            i = self.index.get(v)
            if i is None:
                i = len(self.verts)
                self.index[v] = i
                self.verts.append(v)
                for k, x in enumerate(v):
                    self.min_xyz[k] = min(self.min_xyz[k], x)
                    self.max_xyz[k] = max(self.max_xyz[k], x)
            idx.append(i)
        slot = self.slots.get(mat.name)
        if slot is None:
            slot = len(self.materials)
            self.slots[mat.name] = slot
            self.materials.append(mat)
        self.faces.append(tuple(idx))
        self.uv.extend(x for uv_pair in uv for x in uv_pair)
        self.material_index.append(slot)

    def flush(self):
        if not self.faces:
            return
        self.mesh_count += 1
        self.vertex_count += len(self.verts)
        single = len(self.chunk) == 6
        if single:
            x, z, y, block, lx, lz = self.chunk
            name = f"Geo | {x} {y} {z} | {block}"
        else:
            x, z = self.chunk
            name = f"Geo | Chunk {x}, {z} | {self.mesh_count:04}"
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(self.verts, [], self.faces)
        for mat in self.materials:
            mesh.materials.append(mat)
        mesh.polygons.foreach_set("material_index", self.material_index)
        layer = mesh.uv_layers.new(name="UVMap")
        if hasattr(layer, "uv"):
            layer.uv.foreach_set("vector", self.uv)
        else:
            layer.data.foreach_set("uv", self.uv)
        obj = bpy.data.objects.new(name, mesh)
        if single:
            pivot = Vector((lx + 0.5, -lz - 0.5, y + 0.5))
            mesh.transform(Matrix.Translation(-pivot))
            obj.location = pivot
            obj["geonexis_block_id"] = block
            obj["geonexis_xyz"] = [x, y, z]
        bpy.context.collection.objects.link(obj)
        if bpy.context.view_layer.objects.active is None:
            bpy.context.view_layer.objects.active = obj
            obj.select_set(True)
        self.reset()

    def frame(self, quads):
        diagonal = Vector(self.max_xyz) - Vector(self.min_xyz)
        center = (Vector(self.min_xyz) + Vector(self.max_xyz)) * 0.5
        distance = max(6.0, diagonal.length * 1.55)
        rotation = Vector((0.95, -1.20, 0.90)).to_track_quat("Z", "Y")
        for screen in bpy.data.screens:
            for area in screen.areas:
                if area.type != "VIEW_3D":
                    continue
                view = area.spaces.active
                view.clip_end = max(view.clip_end, distance * 10)
                view.region_3d.view_distance = distance
                view.region_3d.view_location = center
                view.region_3d.view_rotation = rotation
                view.region_3d.view_perspective = "ORTHO"
                view.overlay.show_floor = False
                view.overlay.show_axis_x = view.overlay.show_axis_y = False
                # Avoid launching expensive material preview automatically for very large crops.
                if quads <= 150_000:
                    view.shading.type = "MATERIAL"
                else:
                    view.shading.type = "SOLID"
                    view.shading.color_type = "TEXTURE"


def layered_geometry(face, layers):
    """Separate exactly superposed, same-sided quads (e.g. vanilla grass overlay)."""
    verts = [(dx, -dz, dy) for dx, dy, dz in face.verts]
    if len(set(verts)) != 4:
        return None, False
    a, b, c, _ = verts
    u, v = (tuple(p[i] - a[i] for i in range(3)) for p in (b, c))
    n = (u[1]*v[2] - u[2]*v[1], u[2]*v[0] - u[0]*v[2], u[0]*v[1] - u[1]*v[0])
    length = math.hypot(*n)
    if length <= 1e-10:
        return None, False
    n = tuple(x/length for x in n)
    key = (tuple(sorted(tuple(round(x, 6) for x in v) for v in verts)), tuple(round(x, 6) for x in n))
    layer = layers.get(key, 0)
    layers[key] = layer + 1
    if not layer:
        return verts, False
    off = min(layer / 1024, 0.008)
    return [tuple(p[i] + off*n[i] for i in range(3)) for p in verts], True


def consume(export, assets, scratch):
    stream = records(export)
    header = next(stream, {})
    if header.get("type") != "header":
        raise ValueError("En-tête Animatic Studio NDJSON absent.")
    anchor = header.get("origin_xz")
    if not isinstance(anchor, list) or len(anchor) != 2:
        raise ValueError("Ancre X/Z Animatic Studio absente.")
    ax, az = map(coordinate, anchor)
    batch = Batch()
    mats = Materials(assets, scratch)
    counts = dict(individual_objects=0, blocks=0, quads=0, culled_faces=0, missing_faces=0, tinted_faces=0,
                  degenerate_faces=0, raised_overlays=0)
    missing_blocks = Counter()
    ended = False
    for b in stream:
        kind = b.get("type")
        if kind == "end":
            if type(b.get("blocks")) is not int or b["blocks"] != counts["blocks"] or next(stream, None) is not None:
                raise ValueError("Fin ou nombre de blocs incohérent dans le flux Animatic Studio.")
            ended = True
            break
        if kind != "block":
            raise ValueError(f"Type inconnu dans le flux Animatic Studio : {kind!r}.")
        counts["blocks"] += 1
        if counts["blocks"] > MAX_BLOCKS:
            raise ValueError(f"Limite Studio : {MAX_BLOCKS:,} blocs. Réduis la sélection.")
        x, y, z = (coordinate(b[k]) for k in ("x", "y", "z"))
        wx, wz = coordinate(ax+x), coordinate(az+z)
        chunk = wx // 16, wz // 16
        mask = coordinate(b.get("faces"), 0, 63)
        block = b.get("id")
        props = b.get("p", {})
        if not isinstance(block, str) or not isinstance(props, dict):
            raise ValueError("Identifiant ou propriétés de bloc invalides.")
        single = b.get("individual", False)
        if type(single) is not bool:
            raise ValueError("Marqueur individuel invalide.")
        if single:
            chunk = wx, wz, y, block, x, z
            if counts["individual_objects"] >= 8192:
                raise ValueError("Plus de 8 192 objets individuels par fichier. Cible des identifiants ou réduis le secteur.")
        before = counts["quads"]
        layers = {}
        for face in assets.model_faces(block, props, (wx, y, wz), b.get("builtin")):
            direction_bit = DIRECTIONS.get(face.cull)
            if direction_bit is not None and not mask & direction_bit:
                counts["culled_faces"] += 1
                continue
            verts, raised = layered_geometry(face, layers)
            if verts is None:
                counts["degenerate_faces"] += 1
                continue
            verts = [(x+dx, -z+dy, y+dz) for dx, dy, dz in verts]
            counts["raised_overlays"] += raised
            if counts["quads"] >= MAX_QUADS:
                print("GEONEXIS_LIMIT textured_quads", flush=True)
                raise ValueError(f"Limite Studio : {MAX_QUADS:,} quads. Utilise les secteurs.")
            mat, transform, missing, tinted = mats.get(face, block)
            uv = face.uv
            if transform is not None:
                sx, sy, ox, oy = transform
                uv = [(ox + sx*u, oy + sy*v) for u, v in uv]
            batch.add(verts, uv, mat, chunk)
            counts["quads"] += 1
            if missing:
                counts["missing_faces"] += 1
                missing_blocks[block] += 1
            counts["tinted_faces"] += tinted
        if single and counts["quads"] > before:
            counts["individual_objects"] += 1
    if not ended or not counts["quads"]:
        raise ValueError("Flux Animatic Studio tronqué ou sans géométrie visible.")
    batch.flush()
    batch.frame(counts["quads"])
    issues = sorted(str(issue) for issue in getattr(assets, "issues", ()))
    counts.update({
        "meshes": batch.mesh_count, "vertices": batch.vertex_count,
        "blender_version": bpy.app.version_string, "origin_xz": [ax, az],
        "materials": len(mats.entries) + int(mats.missing_material is not None),
        "textures": mats.loaded_images, "animated_textures_first_frame": mats.animated_images,
        "missing_textures": len(mats.missing_textures),
        "missing_texture_ids": sorted(mats.missing_textures)[:50],
        "missing_faces_by_block": dict(sorted(missing_blocks.items(), key=lambda p: (-p[1], p[0]))[:30]),
        "missing_block_types": len(missing_blocks),
        "asset_issue_count": len(issues), "asset_issues": [i[:240] for i in issues[:100]],
    })
    return counts


def main(args):
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("blocks", type=Path)
    p.add_argument("blend", type=Path)
    p.add_argument("assets", type=Path)
    p.add_argument("overlays", type=Path, nargs="*")
    p.add_argument("--scene-preset", choices=("raw", "preview", "isometric"), default="raw")
    a = p.parse_args(args)
    if a.blend.suffix.lower() != ".blend" or a.blend.exists() or a.blend.is_symlink():
        raise ValueError("Le fichier Blender temporaire doit être un nouveau .blend.")
    bpy.ops.wm.read_factory_settings(use_empty=True)
    with tempfile.TemporaryDirectory(prefix="images-", dir=a.blend.parent) as temp:
        with AssetPack([a.assets, *a.overlays]) as assets:
            report = consume(a.blocks, assets, Path(temp))
    scene = bpy.context.scene
    scene.name = "Animatic Studio | Texturé"
    scene["geonexis_world_origin_xz"] = report["origin_xz"]
    scene["geonexis_axes"] = "Blender XYZ = (Minecraft X - anchor X, -(Minecraft Z - anchor Z), Minecraft Y)"
    scene["geonexis_representation"] = "Local Java block models and packed textures; fixed tint, no live game renderer."
    # Neutral display transform for the original texture palette.
    scene.view_settings.view_transform = "Standard"
    if a.scene_preset != "raw":
        from blender_scene_preset import apply_scene_preset
        apply_scene_preset(bpy, a.scene_preset)
    report["scene_preset"] = a.scene_preset
    status = bpy.ops.wm.save_as_mainfile(filepath=str(a.blend), check_existing=False,
                                         compress=False, relative_remap=False)
    if "FINISHED" not in status:
        raise RuntimeError(f"L'enregistrement n'a pas abouti : {status}")
    print("GEONEXIS_TEXTURED " + json.dumps(report, ensure_ascii=True), flush=True)


if __name__ == "__main__":
    main(sys.argv[sys.argv.index("--") + 1:])
