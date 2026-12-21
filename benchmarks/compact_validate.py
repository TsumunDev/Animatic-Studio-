"""Blender background QA for compact scenes. No file mutation."""
import bpy
import json
import numpy as np
from collections import Counter

scene = bpy.context.scene
assert scene["geonexis_compact"] == 1
assert not bpy.data.libraries
models = sorted((o for o in bpy.data.objects if o.name.startswith("GX modèle ")), key=lambda o: o.name)
assert len(models) == scene["geonexis_prototypes"]
materials = set()
stored = 0
active = 0
instances = 0
expanded = 0
individual = []
points = Counter()
expected_by_name = {}
background = (bpy.data.collections.get("Animatic Studio Background") or bpy.data.collections["Geonexis Background"])
foreground = (bpy.data.collections.get("Animatic Studio Foreground") or bpy.data.collections["Geonexis Foreground"])
focus = bool(scene.get("geonexis_focus", False))
zoned = focus and "geonexis_zones" in scene
assert (focus and not zoned) == background.hide_viewport and not background.hide_render
assert not foreground.hide_viewport and not foreground.hide_render
zones = list(background.children) if zoned else []
if zoned:
    assert len(zones) == scene["geonexis_zones"]
    assert all(z.name.startswith("Zone X ") and z.hide_viewport and not z.hide_render
               and 1 <= len(z.children) <= 64 for z in zones)
    assert any(area.type == "OUTLINER" and area.spaces.active.show_restrict_column_viewport
               for screen in bpy.data.screens for area in screen.areas)
if zones and any("geonexis_quads" in z for z in zones):
    assert all(0 <= z["geonexis_quads"] <= scene["geonexis_quads"] for z in zones)
    assert sum(z["geonexis_quads"] for z in zones) <= scene["geonexis_quads"]
rear = [tile for z in zones for tile in z.children] if zoned else list(background.children)
sectors = [*foreground.children, *rear]
assert all(not tile.hide_render and not tile.hide_viewport for tile in sectors)
assert len({tile.name for tile in sectors}) == len(sectors)
assert len(sectors) == scene.get("geonexis_tiles", len(sectors))
assert not focus or len(foreground.children) > 0
entities = (bpy.data.collections.get("Animatic Studio Entities")
            or bpy.data.collections.get("Geonexis Entities"))
entity_meshes = 0
moving = 0
for obj in bpy.data.objects:
    if obj.type != "MESH":
        continue
    mesh = obj.data
    if entities and obj.name in entities.objects:
        assert scene["geonexis_entity_models"] > 0 and not obj.hide_render
        assert mesh.polygons and all(m and m.node_tree for m in mesh.materials)
        assert all(n.image and n.image.packed_file and not n.image.library
                   for m in mesh.materials for n in m.node_tree.nodes if n.type == "TEX_IMAGE")
        entity_meshes += 1
        continue
    attr = mesh.attributes.get("gx_model")
    if attr:
        indices = np.empty(len(mesh.vertices), np.int32)
        attr.data.foreach_get("value", indices)
        assert not mesh.polygons and obj.modifiers[0].node_group
        assert indices.min() >= 0 and indices.max() < len(models)
        counts = np.bincount(indices, minlength=len(models))
        for i in np.flatnonzero(counts):
            n = int(counts[i])
            expanded += n * len(models[i].data.polygons)
            points[models[i].data.materials[0].get("geonexis_texture_id")] += n
        instances += len(indices)
        expected_by_name[obj.name] = sum(int(n)*len(models[i].data.polygons) for i,n in enumerate(counts) if n)
        continue
    if "geonexis_xyz" in obj:
        x, y, z = obj["geonexis_xyz"]
        ox, oy, oz = scene["geonexis_world_origin_xyz"]
        if obj.animation_data:
            assert obj.animation_data.action and "plants" in scene["geonexis_motion"].split(",")
            assert obj.location.z == y-oy
            assert x-ox <= obj.location.x <= x-ox+1 and oz-z-1 <= obj.location.y <= oz-z
            moving += 1
        else:
            assert tuple(obj.location) == (x-ox+.5, oz-z-.5, y-oy+.5)
        individual.append([obj["geonexis_block_id"], x, y, z])
    if scene.get("geonexis_flat"):
        smooth = np.empty(len(mesh.polygons), dtype=np.bool_)
        mesh.polygons.foreach_get("use_smooth", smooth)
        assert not smooth.any()
    assert len(mesh.uv_layers.active.uv) == 4*len(mesh.polygons)
    uv = np.empty(len(mesh.loops)*2, np.float32)
    mesh.uv_layers.active.uv.foreach_get("vector", uv)
    assert np.isfinite(uv).all()
    materials.update(mesh.materials)
    stored += len(mesh.polygons)
    if not obj.name.startswith("GX modèle "):
        active += len(mesh.polygons)
# Only in the disposable process. Evaluate every hidden sector in bounded groups.
if focus:
    for collection in rear:
        collection.hide_viewport = True
    for zone in zones:
        zone.hide_viewport = False
    background.hide_viewport = False
for start in range(0, len(sectors), 64):
    page = sectors[start:start+64]
    if focus:
        for collection in page:
            collection.hide_viewport = False
        bpy.context.view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    for collection in page:
        for obj in collection.objects:
            assert obj.name in bpy.context.view_layer.objects
            if "gx_min" in collection:
                evaluated = obj.evaluated_get(graph)
                matrix = np.array(evaluated.matrix_world, dtype=np.float64)
                bounds = np.array(evaluated.bound_box) @ matrix[:3,:3].T + matrix[:3,3]
                assert np.all(bounds.min(axis=0) >= np.array(collection["gx_min"]) - 0.001), obj.name
                assert np.all(bounds.max(axis=0) <= np.array(collection["gx_max"]) + 0.001), obj.name
                if "gx_min" in obj:
                    assert np.all(bounds.min(axis=0) >= np.array(obj["gx_min"]) - 0.001), obj.name
                    assert np.all(bounds.max(axis=0) <= np.array(obj["gx_max"]) + 0.001), obj.name
            if obj.name in expected_by_name:
                expected = expected_by_name.pop(obj.name)
                evaluated = obj.evaluated_get(graph).data
                assert len(evaluated.polygons) == expected
                if scene.get("geonexis_flat"):
                    smooth = np.empty(expected, dtype=np.bool_)
                    evaluated.polygons.foreach_get("use_smooth", smooth)
                    assert not smooth.any()
                if any(n.bl_idname == "GeometryNodeRemoveAttribute" for n in obj.modifiers[0].node_group.nodes):
                    assert "gx_model" not in evaluated.attributes
                assert evaluated.uv_layers.active and len(evaluated.uv_layers.active.uv) == 4*expected
                assert all(m and m.node_tree for m in evaluated.materials)
                uv = np.empty(8*expected, np.float32)
                evaluated.uv_layers.active.uv.foreach_get("vector", uv)
                assert np.isfinite(uv).all()
        if focus:
            collection.hide_viewport = True
assert not expected_by_name
assert moving == scene.get("geonexis_moving_blocks", 0)
images = {node.image for mat in materials for node in mat.node_tree.nodes if node.type == "TEX_IMAGE"}
assert all(image.packed_file and not image.library for image in images)
assert stored == scene["geonexis_stored"] and instances == scene["geonexis_instances"]
assert active+expanded == scene["geonexis_quads"]
assert active+expanded+scene["geonexis_merged"] == scene["geonexis_unmerged"]
print("GX_REOPENED",json.dumps(dict(origin=list(scene["geonexis_world_origin_xyz"]), bounds=list(scene["geonexis_bounds_chunks"]),
    sectors=len(sectors), zones=len(zones), focus=focus, foreground=len(foreground.children), fallback=sum(bool(m.get('geonexis_fallback')) for m in materials),
    images=len(images), materials=len(materials), stored=stored, individual=len(individual),
    entity_meshes=entity_meshes, moving_blocks=moving,
    instances=instances, model_count=len(models), counts=points.most_common(10), quads=active+expanded)))
