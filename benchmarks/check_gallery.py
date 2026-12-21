"""Reopen the workshop, check rig and motion, optionally render a short proof."""
import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector


scene = bpy.context.scene
args = sys.argv[sys.argv.index("--")+1:]
assert (scene.frame_start,scene.frame_end,scene.render.fps) == (1,97,24)
assert scene["geonexis_entity_models"] == 8
assert scene["geonexis_moving_entities"] == 2 and scene["geonexis_moving_blocks"] == 3
assert not bpy.data.texts
collection = (scene.collection.children.get("Animatic Studio Entities") or scene.collection.children["Geonexis Entities"])
roots = {obj["gx_entity_id"][10:]:obj for obj in collection.objects if "gx_entity_id" in obj}
assert len(roots) == 8 and all(obj.parent is None for obj in roots.values())
assert all(ob.get("gx_entity_fallback") is None for name, ob in roots.items() if name != "text_display")
assert roots["text_display"]["gx_entity_fallback"]
assert all(image.packed_file for image in bpy.data.images if image.source == "FILE")
assert not any("PRIVATE_TEST" in str(dict(ob.items())) for ob in scene.objects)
gear = {o["gx_entity_item_id"]:o for o in collection.objects if "gx_entity_item_id" in o}
sword = gear["minecraft:golden_sword"]
helmet = gear["minecraft:diamond_helmet"]
assert sword.parent.name == "GX pivot | right_arm"
assert helmet.parent.name == "GX pivot | head"
assert gear["minecraft:leather_chestplate"]["gx_equipment_rgb"] == 0xAA2824
assert gear["minecraft:iron_leggings"]["gx_trim_pattern"] == "minecraft:spire"
assert helmet["gx_trim_pattern"] == "minecraft:sentry"
assert helmet["gx_trim_material"] == "minecraft:gold"
assert {mat.get("geonexis_texture_id") for mat in helmet.data.materials} == {
    "minecraft:entity/equipment/humanoid/diamond", "minecraft:palettes/trim/gold"}
# A solid proxy or a transparent full box still occludes the face in Solid view.
assert len(helmet.data.polygons) > 10
assert min(v.co.z for v in helmet.data.vertices if v.co.y < -0.31) > -0.10
assert len([o for o in collection.objects if o.get("gx_entity_item_id")=="minecraft:iron_leggings"]) == 3
for key, model in (("item_frame","item_frame"), ("glow_item_frame","glow_item_frame")):
    frame = next(ob for ob in roots[key].children if ob.name.startswith("GX frame"))
    assert {m.get("geonexis_texture_id") for m in frame.data.materials} == {
        "minecraft:block/birch_planks", "minecraft:block/" + model}
    for mat in frame.data.materials:
        shader = mat.node_tree.nodes.get("Principled BSDF")
        lit = shader.inputs["Emission Color"].is_linked and shader.inputs["Emission Strength"].default_value > 0
        assert lit == (key == "glow_item_frame")
assert {"minecraft:golden_boots","minecraft:iron_leggings","minecraft:leather_chestplate",
        "minecraft:apple"} <= gear.keys()
assert len([o for o in collection.objects if o.name.startswith("GX pivot | ")]) == 6
assert not roots["item_frame"].animation_data and not roots["painting"].animation_data
block = collection.objects["GX block display"]
assert (block.matrix_world.translation - Vector((2.15, -1.12, 0))).length < 0.0001
assert (block.matrix_world.to_scale() - Vector((0.7,0.72,0.72))).length < 0.0001
assert (gear["minecraft:iron_pickaxe"].matrix_world.translation - Vector((-2.5,-1.4,1.44))).length < 0.0001


def sample(frame):
    scene.frame_set(frame)
    assert (sword.parent.matrix_world.inverted() @ sword.matrix_world.translation - sword.location).length < 1e-5
    return {o.name: [v for row in o.matrix_world for v in row] for o in scene.objects if o.type == "MESH"}


rest, middle, end, repeat = (sample(f) for f in (1, 31, 97, 31))
def delta(first, second, name):
    return max(abs(a-b) for a,b in zip(first[name],second[name]))

assert all(delta(rest,end,k)<1e-5 and delta(middle,repeat,k)<1e-5 for k in rest)
assert all(delta(rest,middle,o.name)>0.01 for o in (sword,helmet,gear["minecraft:gold_ingot"]))
assert all(delta(rest,middle,o.name)<1e-6 for o in (block,gear["minecraft:emerald"]))
assert all(abs(a-b)<1e-5 for a,b in zip(gear["minecraft:emerald"].rotation_euler,(0,math.pi/4,0)))
print("GX_GALLERY",len(roots),"types",len(rest),"meshes",len(bpy.data.actions),"actions")

if args:
    directory = Path(args[0])
    directory.mkdir(exist_ok=False)
    camera = scene.camera
    target = Vector((0.03,-0.36,1.14))
    camera.location = (3.8,-12.3,5.75)
    if "--armor" in args:
        target = Vector((-0.51,-0.36,1.10))
        camera.location = (3.15,-11.2,3.8)
    camera.rotation_mode = "QUATERNION"
    camera.rotation_quaternion = (target - camera.location).to_track_quat("-Z","Y")
    camera.data.ortho_scale = 4.3 if "--armor" in args else 8.75
    scene.render.resolution_x, scene.render.resolution_y = 1120,630
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.eevee.taa_render_samples = 24 if "--armor" in args else 8
    scene.render.filepath = str(directory/"frame-")
    scene.frame_end = 96
    if "--clip" in args:
        bpy.ops.render.render(animation=True)
    else:
        scene.frame_set(14)
        scene.render.filepath += "0014.png"
        bpy.ops.render.render(write_still=True)
