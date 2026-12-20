"""Editable entity geometry with shared mesh data and articulated pivots."""
from array import array
import math

import bpy

from blender_textured import layered_geometry
from entity_materials import EntityMaterials
from assets import AssetError
import entity_armor as armor


_UV = ((0, 0), (1, 0), (1, 1), (0, 1))
_MAX_OBJECTS = 32_768
_MAX_MESHES = 1_024
_MAX_UNIQUE_FACES = 262_144
_MAX_PLACED_FACES = 2_000_000


def pose_euler(angles):
    """Convert Minecraft model axes (+Y down, +Z back) to Blender XZY."""
    x, y, z = (math.radians(math.remainder(v, 360)) for v in angles)
    return x, z, -y


def _quad(width, height, y=0, reverse=False):
    points = ((-width / 2, y, -height / 2), (width / 2, y, -height / 2),
              (width / 2, y, height / 2), (-width / 2, y, height / 2))
    return (points[::-1], _UV[::-1]) if reverse else (points, _UV)


def _box(size, mat, center=(0, 0, 0)):
    x, y, z = (v / 2 for v in size)
    corners = ((-x, -y, -z), (x, -y, -z), (x, y, -z), (-x, y, -z),
               (-x, -y, z), (x, -y, z), (x, y, z), (-x, y, z))
    verts = tuple(tuple(a + b for a, b in zip(point, center)) for point in corners)
    for face in ((0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7),
                 (4, 5, 6, 7), (0, 3, 2, 1)):
        yield tuple(verts[i] for i in face), _UV, mat


def _sprite_edges(image, mat):
    """Extrude the pixel silhouette of small, static item textures."""
    width, height = image.size
    if not 0 < width * height <= 4096:
        return []
    rgba = array("f", [0.0]) * (4 * width * height)
    image.pixels.foreach_get(rgba)

    def opaque(x, y):
        return 0 <= x < width and 0 <= y < height and rgba[4 * (y*width+x)+3] >= 0.5

    faces = []
    for y in range(height):
        for x in range(width):
            if not opaque(x, y):
                continue
            lower_left, lower_right = (x, y), (x + 1, y)
            upper_right, upper_left = (x + 1, y + 1), (x, y + 1)
            sides = (((x, y - 1), lower_left, lower_right), ((x + 1, y), lower_right, upper_right),
                     ((x, y + 1), upper_right, upper_left), ((x - 1, y), upper_left, lower_left))
            for other, start, end in sides:
                if opaque(*other):
                    continue
                if len(faces) >= 512:
                    return []
                ax, az = start[0]/width - 0.5, start[1]/height - 0.5
                bx, bz = end[0]/width - 0.5, end[1]/height - 0.5
                uv = ((x + 0.5)/width, (y + 0.5)/height)
                faces.append((((ax, -0.025, az), (ax, 0.025, az), (bx, 0.025, bz), (bx, -0.025, bz)),
                              (uv,) * 4, mat))
    return faces


class Models:
    def __init__(self, pack, folder, collection):
        self.pack = pack
        self.materials = EntityMaterials(pack, folder)
        self.collection = collection
        self.meshes = {}
        self.item_meshes = {}
        self.masks = {}
        self.armatures = {}
        self.skin_groups = {}
        self.mesh_faces = self.placed_faces = self.objects = 0

    def _object(self, label, mesh, parent, location):
        faces = len(mesh.polygons) if mesh is not None else 0
        if self.objects >= _MAX_OBJECTS or self.placed_faces + faces > _MAX_PLACED_FACES:
            raise ValueError("Trop de géométrie d’entités. Réduis le cadre ou les types.")
        obj = bpy.data.objects.new(label, mesh)
        obj.parent = parent
        obj.location = location
        self.collection.objects.link(obj)
        self.objects += 1
        self.placed_faces += faces
        return obj

    def _mesh(self, key, label, faces):
        if key in self.meshes:
            return self.meshes[key]
        faces = list(faces)
        if not faces:
            return None
        if len(self.meshes) >= _MAX_MESHES or self.mesh_faces + len(faces) > _MAX_UNIQUE_FACES:
            raise ValueError("Trop de modèles d’entités différents. Réduis le cadre ou les types.")
        vertices, polygons, coords, mats = [], [], [], {}
        for verts, uv, mat in faces:
            polygons.append((tuple(range(len(vertices), len(vertices) + len(verts))), mats.setdefault(mat, len(mats))))
            vertices.extend(verts)
            coords.extend(value for pair in uv for value in pair)
        mesh = bpy.data.meshes.new("GX Entity | " + label)
        mesh.from_pydata(vertices, [], [face for face, _ in polygons])
        for mat in mats:
            mesh.materials.append(mat)
        for polygon, (_, index) in zip(mesh.polygons, polygons):
            polygon.material_index = index
        layer = mesh.uv_layers.new(name="UVMap")
        layer.uv.foreach_set("vector", coords)
        mesh.update()
        self.meshes[key] = mesh
        self.mesh_faces += len(faces)
        return mesh

    def _wood(self):
        mat, _, missing, _ = self.materials.sprite("minecraft:block/oak_planks", "minecraft:armor_stand")
        return self.materials.solid((0.42, 0.22, 0.087)) if missing else mat

    def _baked(self, faces, resource, offset=(0, 0, 0)):
        layers = {}
        for face in faces:
            points, _ = layered_geometry(face, layers)
            if points is None:
                continue
            mat, transform, _, _ = self.materials.textured.get(face, resource)
            uv = face.uv
            if transform:
                sx, sy, ox, oy = transform
                uv = tuple((ox + sx*u, oy + sy*v) for u, v in uv)
            yield tuple(tuple(a + b for a, b in zip(point, offset)) for point in points), uv, mat

    def _item_faces(self, item, offset):
        baked, textures = self.materials.item_faces(item)
        if baked:
            yield from self._baked(baked, item, offset)
            return
        for i, texture in enumerate(textures):
            mat, transform, _, _ = self.materials.sprite(texture, item)
            for reverse in (False, True):
                points, uv = _quad(1, 1, (0.025 + i * 0.001) * (1 if reverse else -1), reverse)
                if transform:
                    sx, sy, ox, oy = transform
                    uv = tuple((ox+sx*u, oy+sy*v) for u, v in uv)
                yield points, uv, mat
            if len(textures) == 1 and transform is None:
                image, _ = self.materials.textured.image(texture)
                yield from _sprite_edges(image, mat)

    def _item(self, root, parent, item, location, scale, label, angle=0):
        if item is None or item == "minecraft:air":
            return
        if item not in self.item_meshes:
            if len(self.item_meshes) >= _MAX_MESHES:
                raise ValueError("Trop d’objets distincts dans la sélection.")
            self.item_meshes[item] = self._mesh(("item", item), item, self._item_faces(item, (-0.5, 0.5, -0.5)))
        mesh = self.item_meshes[item]
        if mesh is not None and any(mat.get("geonexis_fallback") for mat in mesh.materials):
            root["gx_entity_fallback"] = True
        if mesh is None:
            proxy = self.materials.solid((0.77, 0.30, 0.06), 0.2)
            mesh = self._mesh(("missing_item",), "Missing item", _box((0.55, 0.14, 0.67), proxy))
            root["gx_entity_fallback"] = True
        obj = self._object(label, mesh, parent, location)
        obj.rotation_euler.y = angle
        obj.scale = (scale,) * 3
        obj["gx_entity_item_id"] = item
        return obj

    def _stand_armor(self, root, pivots, items, dyes, trims):
        for slot, (suffix, parts) in armor.SLOTS.items():
            item = items.get(slot)
            if not item or item == "minecraft:air":
                continue
            saved_dye = dyes.get(slot)
            resolved = self.materials.armor(item, suffix, saved_dye)
            if resolved is None:
                # Arbitrary head equipment is still represented by its item.
                part, center, _, _ = parts[0]
                location = armor.blocks(center)
                self._item(root, pivots[part], item, location, 0.42, "GX " + slot)
                continue
            layers, solid = resolved
            surfaces = []
            for texture, dye in layers:
                mat, transform, missing, _ = self.materials.sprite(texture, item, dye)
                if missing or transform:
                    root["gx_entity_fallback"] = True
                    continue
                if texture not in self.masks:
                    image, _ = self.materials.textured.image(texture)
                    self.masks[texture] = armor.coverage(image)
                surfaces.append((mat, self.masks[texture]))
            trim = tuple(trims.get(slot, ()))
            accent = self.materials.trim(item, suffix, *trim) if trim else None
            if trim and not accent:
                root["gx_entity_fallback"] = True
            for part, center, size, net in parts:
                key = ("armor", item, part, saved_dye, trim)
                if key not in self.meshes:
                    faces = []
                    for i, (mat, mask) in enumerate(surfaces):
                        faces.extend(armor.shell(size, net, part.startswith("left_"), mat, mask, i))
                    if accent and surfaces:
                        mat, groups = accent
                        for shade, pixels in enumerate(groups):
                            if not pixels:
                                continue
                            uv = tuple(((shade+0.25+u/2)/8, 0.25+v/2) for u,v in _UV)
                            for points, _, _ in armor.shell(size, net, part.startswith("left_"),
                                                            mat, pixels, len(surfaces)):
                                faces.append((points, uv, mat))
                    if not surfaces:
                        faces.extend(_box(armor.blocks(size), solid))
                    if self._mesh(key, item, faces) is None:
                        continue
                obj = self._object("GX " + suffix + " " + part, self.meshes[key], pivots[part],
                                   armor.blocks(center))
                obj["gx_entity_item_id"] = item
                if accent:
                    obj["gx_trim_pattern"], obj["gx_trim_material"] = trim
                if saved_dye is not None:
                    obj["gx_equipment_rgb"] = saved_dye

    def _stand(self, row, root):
        flags = row.get("flags", {})
        items = row["items"]
        scale = 0.5 if flags.get("small") else 1.0
        support = self._object("GX stand scale", None, root, (0, 0, 0))
        support.scale = (scale,) * 3
        pivots = {}
        timber, _, missing, _ = self.materials.sprite("minecraft:entity/armorstand/armorstand", row["id"])
        if missing:
            timber = self._wood()
            root["gx_entity_fallback"] = True
        for part, pivot in armor.PIVOTS.items():
            joint = self._object("GX pivot | " + part, None, support, armor.blocks(pivot))
            joint.empty_display_size = 0.05
            joint.rotation_mode = "XZY"
            joint.rotation_euler = pose_euler(row["pose"].get(part, (0, 0, 0)))
            pivots[part] = joint
            if flags.get("invisible") or flags.get("marker") or (part.endswith("_arm") and not flags.get("show_arms")):
                continue
            mesh = self._mesh(("stand", part), part, armor.timber(part, timber))
            self._object("GX stand | " + part, mesh, joint, (0, 0, 0))
        if not (flags.get("no_base_plate") or flags.get("invisible") or flags.get("marker")):
            mesh = self._mesh(("stand base",), "Stand base", armor.timber("base", timber))
            self._object("GX stand base", mesh, support, (0, 0, 0))
        self._stand_armor(root, pivots, items, row.get("dyes", {}), row.get("trims", {}))
        for slot, arm, label in (("mainhand", "right_arm", "GX main hand"),
                                 ("offhand", "left_arm", "GX off hand")):
            item = items.get(slot)
            # Hold diagonal tool sprites by the lower-left grip instead of the blade.
            tool = item and item.endswith(("_sword", "_pickaxe", "_axe", "_shovel", "_hoe"))
            location = (-0.03125 if arm == "right_arm" else 0.03125, -0.12, -0.78 if tool else -0.58)
            self._item(root, pivots[arm], item, location, 0.55, label, math.pi*0.75 if tool else 0)
        return pivots

    def _frame(self, row, root, glow):
        if not row.get("flags", {}).get("invisible"):
            key = ("frame", glow)
            if key not in self.meshes:
                variant = "glow_item_frame" if glow else "item_frame"
                try:
                    baked = self.pack._bake("minecraft:block/" + variant, 0, 0, False)
                    faces = list(self._baked(baked, row["id"], (-0.5, 0.96875, -0.5)))
                except AssetError:
                    faces = []
                fallback = not faces or any(mat.get("geonexis_fallback") for _, _, mat in faces)
                if fallback:
                    faces = list(_box((0.75, 0.0625, 0.75), self._wood()))
                elif glow:
                    faces = [(points, uv, self.materials.lit(mat)) for points, uv, mat in faces]
                mesh = self._mesh(key, "Frame", faces)
                mesh["gx_entity_fallback"] = fallback
            if self.meshes[key]["gx_entity_fallback"]:
                root["gx_entity_fallback"] = True
            self._object("GX frame", self.meshes[key], root, (0, 0, 0))
        obj = self._item(root, root, row["items"].get("item"), (0, -0.052, 0), 0.55,
                         "GX framed item", (row["frame_turns"] or 0) * math.tau / 8)
        if obj and glow:
            for slot in obj.material_slots:
                mat = slot.material
                slot.link = "OBJECT"
                slot.material = self.materials.lit(mat)

    def _painting(self, row, root):
        visual = row["visual"]
        key = ("painting", visual)
        if key not in self.meshes:
            texture, w, h = self.materials.painting(visual)
            faces = list(_box((w, 0.083, h), self._wood(), (0, 0.046, 0)))
            if texture is not None:
                mat, _, _, _ = self.materials.sprite(texture, row["id"])
                faces.append((*_quad(w, h, 0.0026), mat))
            else:
                canvas = self.materials.solid((0.11, 0.23, 0.35))
                accent = self.materials.solid((0.84, 0.45, 0.055))
                faces.append((*_quad(w * 0.86, h * 0.86, -0.003), canvas))
                faces.append((*_quad(w * 0.41, h * 0.68, -0.004), accent))
            mesh = self._mesh(key, visual or "Canvas", faces)
            mesh["gx_entity_fallback"] = texture is None
        mesh = self.meshes[key]
        if mesh["gx_entity_fallback"]:
            root["gx_entity_fallback"] = True
        self._object("GX painting", mesh, root, (0, 0, 0))

    def _block_display(self, row, root):
        resource = row["visual"]
        if resource is None:
            root["gx_entity_fallback"] = True
            return
        state = row.get("state", {})
        key = ("block", resource, tuple(sorted(state.items())))
        if key not in self.meshes:
            faces = self.pack.model_faces(resource, state, (0, 0, 0))
            mesh = self._mesh(key, resource, self._baked(faces, resource))
            if mesh is None:
                return
            mesh["gx_entity_fallback"] = any(mat.get("geonexis_fallback") for mat in mesh.materials)
        mesh = self.meshes[key]
        if mesh["gx_entity_fallback"]:
            root["gx_entity_fallback"] = True
        self._object("GX block display", mesh, root, (0, 0, 0))

    def build(self, row, root):
        kind = row["id"].partition(":")[2]
        from mob_shapes import SPECIES
        if kind in SPECIES:
            from mob_rig import build
            return build(self,row,root)
        if kind == "armor_stand":
            return self._stand(row, root)
        if kind in {"item_frame", "glow_item_frame"}:
            self._frame(row, root, kind == "glow_item_frame")
        elif kind == "painting":
            self._painting(row, root)
        elif kind == "block_display":
            self._block_display(row, root)
        elif kind in {"item", "item_display"}:
            is_drop = kind == "item"
            self._item(root, root, row["items"].get("item"), (0, 0, 0.16 if is_drop else 0),
                       0.35 if is_drop else 1, "GX " + kind)
        elif kind == "text_display":
            backing = self.materials.solid((0.035, 0.05, 0.07))
            letters = self.materials.solid((0.63, 0.67, 0.73))
            key = ("text placeholder",)
            if key not in self.meshes:
                faces = list(_box((0.78, 0.027, 0.28), backing))
                for i, length in enumerate((0.52, 0.42, 0.33)):
                    points, uv = _quad(length, 0.023, -0.016)
                    faces.append((tuple((x-0.27+length/2, y, z+0.07-i*0.07) for x, y, z in points), uv, letters))
                self._mesh(key, "Text placeholder", faces)
            self._object("GX text placeholder", self.meshes[key], root, (0, 0, 0.15))
            root["gx_entity_fallback"] = True
        return {}
