"""Reopen the static armor collection and render a material comparison."""
from pathlib import Path
import sys
import bpy
from mathutils import Vector

scene = bpy.context.scene
group = (scene.collection.children.get("Animatic Studio Entities") or scene.collection.children["Geonexis Entities"])
assert not bpy.data.actions and not bpy.data.texts
assert scene["geonexis_entity_models"] == 8
assert scene["geonexis_entity_fallbacks"] == 0
assert all(m.get("geonexis_texture_id") for obj in group.objects if obj.type == "MESH"
           for m in obj.data.materials)
stands = [o for o in group.objects if o.get("gx_entity_id") == "minecraft:armor_stand"]
counts = sorted(sum("gx_entity_item_id" in ob for ob in root.children_recursive) for root in stands)
assert counts == [0] + [9] * 7, counts
# Inspect the actual texels of every wooden part. A complete mesh can still
# have an invisible shin if its UVs point at a transparent part of the sheet.
image = next(i for i in bpy.data.images if i.get("geonexis_texture_id") == "minecraft:entity/armorstand/armorstand")
assert tuple(image.size) == (64, 64)
alpha = image.pixels[:][3::4]
for obj in group.objects:
    if obj.type != "MESH" or not obj.name.startswith("GX stand"):
        continue
    mesh = obj.data
    for polygon in mesh.polygons:
        coords = [mesh.uv_layers.active.data[k].uv for k in polygon.loop_indices]
        xs, ys = (list(round(point[axis]*64) for point in coords) for axis in (0,1))
        assert all(alpha[y*64+x] > 0.5 for y in range(min(ys),max(ys))
                   for x in range(min(xs),max(xs))), (obj.name, xs, ys)
print("GX_ARMOR", counts, flush=True)
if "--" in sys.argv:
    path = Path(sys.argv[sys.argv.index("--")+1])
    assert not path.exists()
    camera = scene.camera
    camera.location = (0.5,-15,4.4)
    camera.rotation_mode = "QUATERNION"
    camera.rotation_quaternion = (Vector((0.5,-0.4,3.04))-camera.location).to_track_quat("-Z","Y")
    camera.data.ortho_scale = 9.4
    light = bpy.data.lights.new("Softbox", type="AREA")
    light.energy, light.shape, light.size = 500, "DISK", 7
    obj = bpy.data.objects.new("Softbox", light)
    scene.collection.objects.link(obj)
    obj.location = (-1,-5,4)
    obj.rotation_euler = (Vector((0.5,0,3))-obj.location).to_track_quat("-Z","Y").to_euler()
    scene.render.resolution_x, scene.render.resolution_y = 1500, 1080
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.eevee.taa_render_samples = 32
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
