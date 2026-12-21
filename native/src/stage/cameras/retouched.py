"""Rebuild the edited viewport mesh as a separate layer of a new working copy."""
def import_retouched(scene, poses, digest):
    import numpy as np
    import hashlib
    with Path(poses).with_name("terrain.gx").open("rb") as stream:
        raw = stream.read((160 << 20) + 1)
    if len(raw) > 160 << 20 or hashlib.sha256(raw).hexdigest() != digest:
        raise ValueError("Invalid terrain snapshot")
    offset = 4 + int.from_bytes(raw[:4], "little")
    if offset > 48 << 20 or offset >= len(raw):
        raise ValueError("Invalid terrain header")
    images = json.loads(raw[4:offset])
    dtype = np.dtype([("xyz", "<f4", 3), ("tint", "u1", 4), ("uv", "<f4", 2), ("rect", "<u2", 4)])
    verts = np.frombuffer(raw, dtype=dtype, offset=offset)
    count = len(verts)
    if not 4 <= count <= 3600000 or count % 4 or len(images) > 512:
        raise ValueError("Invalid terrain size")
    name = "Animatic Studio · Terrain retouché"
    group = bpy.data.collections.new(name)
    scene.collection.children.link(group)
    data = bpy.data.meshes.new(name)
    obj = bpy.data.objects.new(name, data)
    group.objects.link(obj)
    obj["gx_terrain_edit"] = digest
    coords = verts["xyz"][:, (0, 2, 1)].copy()
    coords[:, 1] *= -1
    data.vertices.add(count)
    data.vertices.foreach_set("co", coords.ravel())
    data.loops.add(count)
    data.loops.foreach_set("vertex_index", np.arange(count, dtype=np.int32))
    data.polygons.add(count // 4)
    data.polygons.foreach_set("loop_start", np.arange(0, count, 4, dtype=np.int32))
    data.update(calc_edges=True)
    uv = verts["uv"].copy()
    uv[:, 1] = 1 - uv[:, 1]
    data.uv_layers.new(name="UVMap").uv.foreach_set("vector", uv.ravel())
    tint = verts["tint"].astype(np.float32) / 255
    tint[:, 3] = 1
    attr = data.color_attributes.new(name="gx_tint", type="BYTE_COLOR", domain="CORNER")
    attr.data.foreach_set("color_srgb", tint.ravel())
    cache = {}
    slots = {0: 0}
    data.materials.append(_performance_material((255, 255, 255)))
    for tile in images:
        x, y = tile["rect"][:2]
        slots[1 + x + 4096 * y] = len(data.materials)
        data.materials.append(_performance_skin(tile, cache))
    for mat in set(data.materials):
        nodes = mat.node_tree.nodes
        links = mat.node_tree.links
        shader = next(n for n in nodes if n.type == "BSDF_PRINCIPLED")
        texture = next((n for n in nodes if n.type == "TEX_IMAGE"), None)
        color = nodes.new("ShaderNodeVertexColor")
        color.layer_name = "gx_tint"
        color.location = (-640, -200)
        result = color.outputs["Color"]
        if texture:
            texture.location = (-640, 200)
            multiply = nodes.new("ShaderNodeMixRGB")
            multiply.location = (-300, 180)
            multiply.blend_type = "MULTIPLY"
            multiply.inputs[0].default_value = 1.0
            links.new(texture.outputs["Color"], multiply.inputs[1])
            links.new(result, multiply.inputs[2])
            result = multiply.outputs[0]
        links.new(result, shader.inputs["Base Color"])
    rects = verts["rect"][::4].astype(np.int32)
    codes = np.where(rects[:, 2] == 0, 0, 1 + rects[:, 0] + rects[:, 1] * 4096)
    indices = np.fromiter((slots[int(i)] for i in codes), dtype=np.int32, count=len(codes))
    data.polygons.foreach_set("material_index", indices)
    data.update()
    for brand in ("Animatic Studio", "Geonexis"):
        for layer in ("Background", "Foreground"):
            base = scene.collection.children.get(f"{brand} {layer}")
            if base:
                base.hide_render = base.hide_viewport = True


def verify_retouched(scene, digest):
    objects = [o for o in scene.objects if o.get("gx_terrain_edit") == digest]
    if len(objects) != 1 or not objects[0].data.uv_layers.active or not objects[0].data.polygons:
        raise ValueError("Edited terrain missing after reopening")
