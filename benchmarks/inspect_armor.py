"""Inspect the actual exported equipment at rest, raised and from behind."""
from pathlib import Path
import sys
import bpy
from mathutils import Vector

output = Path(sys.argv[sys.argv.index("--")+1])
output.mkdir(exist_ok=False)
scene = bpy.context.scene
camera = scene.camera
camera.rotation_mode = "QUATERNION"
scene.render.resolution_x, scene.render.resolution_y = 1080, 900
scene.render.resolution_percentage = 100
scene.render.image_settings.file_format = "PNG"
scene.eevee.taa_render_samples = 32
for label,frame,eye,target,width in (
        ("rest",1,(2,-10,3.8),(-0.54,-0.36,1.05),3.05),
        ("salute",31,(1.8,-10,3),(-0.73,-0.36,1.05),3.15),
        ("back",1,(-0.55,0.78,1.05),(-0.55,-0.3,1.05),3.1),
        ("frames",1,(4,-9,3.8),(1,0.9,1.5),2.6)):
    camera.data.type = "ORTHO"
    camera.data.ortho_scale = width
    camera.location = eye
    camera.rotation_quaternion = (Vector(target)-camera.location).to_track_quat("-Z","Y")
    scene.frame_set(frame)
    scene.render.filepath = str(output / (label+".png"))
    bpy.ops.render.render(write_still=True)
