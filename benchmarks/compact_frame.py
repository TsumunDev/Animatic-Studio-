"""Read-only Workbench comparison in a dedicated background Blender."""
import bpy
import sys
from pathlib import Path
from mathutils import Vector

output, *options = sys.argv[sys.argv.index("--")+1:]
assert set(options) <= {"--canopy", "--flat-reference"}
dest = Path(output)
if dest.exists() or dest.suffix != ".png":
    raise ValueError("Choose a new .png")
scene = bpy.context.scene
assert tuple(scene["geonexis_bounds_chunks"]) == (128, -48, 159, -17)
assert tuple(scene["geonexis_world_origin_xyz"]) == (2303, 185, -512)
assert not scene.get("geonexis_focus")
camera = bpy.data.cameras.new("QA")
obj = bpy.data.objects.new("QA", camera)
scene.collection.objects.link(obj)
scene.camera = obj
camera.type = "ORTHO"
camera.ortho_scale = 295
camera.clip_end = 2000
direction = Vector((0.55,-0.75,1.30))
obj.location = direction*500
obj.rotation_euler = direction.to_track_quat("Z", "Y").to_euler()
if "--flat-reference" in options:
    assert not scene.get("geonexis_flat")
    for mesh in bpy.data.meshes:
        if mesh.polygons:
            mesh.shade_flat()
    bpy.context.view_layer.update()
if "--canopy" in options:
    camera.ortho_scale = 62
    obj.location += obj.rotation_euler.to_matrix() @ Vector((-78,45,0))
scene.render.engine = "BLENDER_WORKBENCH"
scene.display.shading.color_type = "TEXTURE"
scene.display.shading.light = "STUDIO"
scene.display.render_aa = "8"
scene.render.resolution_x = 960
scene.render.resolution_y = 640
scene.render.resolution_percentage = 100
scene.render.filepath = str(dest)
scene.render.image_settings.file_format = "PNG"
bpy.ops.render.render(write_still=True)
