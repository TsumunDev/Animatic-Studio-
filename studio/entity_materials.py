"""Resolve the bounded, static Java assets supported by visible entities."""
from array import array
from dataclasses import dataclass
import json

import bpy

from assets import AssetError, MAX_CHAIN, _path, _rid
from blender_textured import Materials


_ARMOR = {
    "leather": (0.32, 0.14, 0.065),
    "chainmail": (0.34, 0.37, 0.40),
    "iron": (0.62, 0.66, 0.69),
    "golden": (0.88, 0.59, 0.10),
    "diamond": (0.06, 0.72, 0.62),
    "netherite": (0.14, 0.11, 0.14),
    "turtle": (0.26, 0.51, 0.19),
    "copper": (0.65, 0.28, 0.14),
}


@dataclass(frozen=True)
class Sprite:
    texture: str
    tint: bool = False


class EntityMaterials:
    def __init__(self, pack, folder):
        self.pack = pack
        self.textured = Materials(pack, folder)
        self.colors = {}
        self.dyes = {}
        self.trims = {}
        self.glow = {}

    def solid(self, color, metallic=0, emission=0):
        key = (color, metallic, emission)
        if key not in self.colors:
            mat = bpy.data.materials.new("GX Entity Surface")
            mat.diffuse_color = (*color, 1)
            mat.use_nodes = True
            shader = mat.node_tree.nodes.get("Principled BSDF")
            shader.inputs["Base Color"].default_value = mat.diffuse_color
            shader.inputs["Roughness"].default_value = 0.58
            shader.inputs["Metallic"].default_value = metallic
            if emission:
                shader.inputs["Emission Color"].default_value = mat.diffuse_color
                shader.inputs["Emission Strength"].default_value = emission
            self.colors[key] = mat
        return self.colors[key]

    def sprite(self, texture, entity_id, dye=None):
        mat, transform, missing, tinted = self.textured.get(Sprite(texture), entity_id)
        if dye is not None and not missing:
            key = (texture, dye)
            if key not in self.dyes:
                mat = mat.copy()
                mat.name = "GX Entity | " + texture + " | dye"
                mat["geonexis_shader_v1"] = json.dumps(key, separators=(",", ":"))
                nodes = mat.node_tree.nodes
                links = mat.node_tree.links
                shader = nodes.get("Principled BSDF")
                base = shader.inputs["Base Color"]
                tex = base.links[0].from_socket
                rgb = []
                for shift in (16, 8, 0):
                    srgb = ((dye >> shift) & 255) / 255
                    rgb.append(srgb / 12.92 if srgb < 0.04045 else ((srgb + 0.055) / 1.055) ** 2.4)
                mix = nodes.new("ShaderNodeMix")
                mix.data_type = "RGBA"
                mix.blend_type = "MULTIPLY"
                mix.inputs[0].default_value = 1.0
                mix.inputs[7].default_value = (*rgb, 1)
                links.new(tex, mix.inputs[6])
                links.new(mix.outputs[2], base)
                self.dyes[key] = mat
            mat, tinted = self.dyes[key], True
        return mat, transform, missing, tinted

    def lit(self, mat):
        if mat not in self.glow:
            copy = mat.copy()
            copy.name = "GX Glow | " + mat.name
            shader = copy.node_tree.nodes.get("Principled BSDF")
            base = shader.inputs["Base Color"]
            if base.links:
                copy.node_tree.links.new(base.links[0].from_socket, shader.inputs["Emission Color"])
            shader.inputs["Emission Strength"].default_value = 0.65
            copy["geonexis_shader_v1"] = "glow:" + mat.get("geonexis_shader_v1", "")
            self.glow[mat] = copy
        return self.glow[mat]

    def trim(self, item, suffix, pattern, material):
        key = (item, pattern, material)
        if key not in self.trims:
            if len(self.trims) >= 256:
                raise ValueError("Trop de combinaisons d’ornements dans le cadre.")
            try:
                self.trims[key] = self._trim(item, suffix, pattern, material)
            except AssetError:
                self.trims[key] = None
        return self.trims[key]

    def _trim(self, item, suffix, pattern, material):
        # Resolve registry data only through the bounded pack reader.
        def entry(resource, directory, field):
            ns, name = _rid(resource).split(":")
            data = self.pack._json_entry(f"data/{ns}/{directory}/{name}.json") or {}
            return _rid(data.get(field))

        ns, art = entry(pattern, "trim_pattern", "asset_id").split(":")
        palette = entry(material, "trim_material", "palette_id")
        equipment = item.removesuffix("_" + suffix)
        if equipment == "minecraft:golden":
            equipment = "minecraft:gold"
        model = self.pack._json_entry(_path(equipment, "equipment", "json")) or {}
        overrides = model.get("trim_overrides", [])
        if isinstance(overrides, list):
            for rule in overrides[:32]:
                if isinstance(rule, dict) and rule.get("when") == {"material": material}:
                    palette = _rid(rule.get("palette"))
                    break
        domain, path = palette.split(":")
        layer = "humanoid_leggings" if suffix == "leggings" else "humanoid"
        pattern_image = self.textured.image(f"{ns}:trims/entity/{layer}/{art}")
        base_image = self.textured.image("minecraft:palettes/trim_base")
        target = f"{domain}:palettes/{path}"
        target_image = self.textured.image(target)
        if not (pattern_image and base_image and target_image):
            return None
        if (tuple(pattern_image[0].size) != (64, 32) or tuple(base_image[0].size) != (8, 1)
                or tuple(target_image[0].size) != (8, 1)):
            return None
        # The source and key use the same colour space, so compare decoded
        # pixels directly. UVs point to palette swatches on the output mesh.
        base = array("f", [0.]) * 32
        base_image[0].pixels.foreach_get(base)
        colors = {tuple(base[i:i+3]): i//4 for i in range(0,32,4)}
        rgba = array("f", [0.]) * (64*32*4)
        pattern_image[0].pixels.foreach_get(rgba)
        groups = [set() for _ in range(8)]
        for i in range(0,len(rgba),4):
            if rgba[i+3] >= 0.5:
                swatch = colors.get(tuple(rgba[i:i+3]))
                if swatch is None:
                    return None
                groups[swatch].add((i//4 % 64, 31-i//256))
        return self.sprite(target, item)[0], groups

    def armor(self, item, slot, saved_dye=None):
        namespace, name = _rid(item).split(":")
        for material, color in _ARMOR.items():
            if name == f"{material}_{slot}":
                resource = {
                    "golden": "gold", "chainmail": "chainmail", "turtle": "turtle_scute",
                }.get(material, material)
                layer = "humanoid_leggings" if slot == "leggings" else "humanoid"
                fallback = f"{namespace}:entity/equipment/{layer}/{resource}"
                layers = []
                try:
                    definition = self.pack._json_entry(_path(f"{namespace}:{resource}", "equipment", "json"))
                    if definition:
                        choices = definition.get("layers", {}).get(layer, [])
                        if isinstance(choices, list):
                            for choice in choices[:4]:
                                ns, variant = _rid(choice.get("texture")).split(":")
                                dyeable = choice.get("dyeable")
                                value = dyeable.get("color_when_undyed") if isinstance(dyeable, dict) else None
                                dye = value & 0xFFFFFF if type(value) is int else None
                                if isinstance(dyeable, dict) and saved_dye is not None:
                                    dye = saved_dye
                                layers.append((f"{ns}:entity/equipment/{layer}/{variant}", dye))
                except (AssetError, AttributeError):
                    pass
                if not layers:
                    leather = saved_dye if saved_dye is not None else 0xA06540
                    layers.append((fallback, leather if material == "leather" else None))
                if saved_dye is not None and material == "leather":
                    color = tuple(((saved_dye >> shift & 255) / 255)**2.2 for shift in (16,8,0))
                return layers, self.solid(color, 0.55 if material != "leather" else 0)
        return None

    def painting(self, variant):
        if variant is None:
            return None, 1, 1
        try:
            ns, name = _rid(variant).split(":")
            data = self.pack._json_entry(f"data/{ns}/painting_variant/{name}.json") or {}
            ns, art = _rid(data.get("asset_id", variant)).split(":")
            texture = f"{ns}:painting/{art}"
            image = self.textured.image(texture)
            if image is None:
                return None, 1, 1
            px, py = image[0].size
            width, height = data.get("width", max(1, round(px / min(px, py)))), data.get(
                "height", max(1, round(py / min(px, py))))
            if type(width) is int and type(height) is int and 1 <= width <= 16 and 1 <= height <= 16:
                return texture, width, height
        except AssetError:
            pass
        return None, 1, 1

    def _item_base(self, resource):
        ns, name = _rid(resource).split(":")
        data = self.pack._json_entry(_path(resource, "items", "json"))
        if data is None:
            return f"{ns}:item/{name}"
        model = data.get("model")
        # Saved entities do not preserve an active draw. Resolve the resting bow only.
        if (resource == "minecraft:bow" and isinstance(model, dict)
                and model.get("type") in ("minecraft:condition", "condition")
                and model.get("property") in ("minecraft:using_item", "using_item")):
            model = model.get("on_false")
        if not isinstance(model, dict) or model.get("type") not in ("minecraft:model", "model"):
            raise AssetError("unsupported_item_model_dispatch")
        return _rid(model.get("model"))

    def item_faces(self, item):
        """Return cuboid faces or the textures of a generated Java item."""
        try:
            model = self._item_base(item)
            try:
                faces = self.pack._bake(model, 0, 0, False)
                if faces:
                    return faces, []
            except AssetError:
                pass
            aliases = {}
            chain = set()
            while model not in {"minecraft:builtin/generated", "minecraft:item/generated",
                                "minecraft:item/handheld", "minecraft:item/handheld_rod"}:
                if model in chain or len(chain) >= MAX_CHAIN:
                    raise AssetError("item_model_parent_cycle")
                chain.add(model)
                model_data = self.pack._json_entry(_path(model, "models", "json"))
                if not model_data or not model_data.get("parent"):
                    raise AssetError("unsupported_generated_item")
                parent_textures = model_data.get("textures", {})
                if not isinstance(parent_textures, dict):
                    raise AssetError("invalid_item_textures")
                for key, definition in parent_textures.items():
                    if key not in aliases:
                        if len(aliases) >= 512:
                            raise AssetError("item_texture_alias_limit")
                        aliases[key] = definition
                model = _rid(model_data["parent"])
            layers = [
                self.pack._texture(f"#layer{i}", aliases)[0]
                for i in range(5) if f"layer{i}" in aliases
            ]
            if layers and all(texture and self.textured.image(texture) for texture in layers):
                return [], layers
        except AssetError:
            pass
        return [], []
