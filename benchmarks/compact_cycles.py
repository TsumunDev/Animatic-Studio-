"""Compare partitioned and unpartitioned 256² exports using one trusted fixture."""
import time

import bpy
from mathutils import Vector

scene = bpy.context.scene
assert tuple(scene["geonexis_bounds_chunks"]) == (128, -48, 143, -33)
assert tuple(scene["geonexis_world_origin_xyz"]) == (2303, 185, -512)
assert not scene.get("geonexis_focus")
scene.render.engine = "CYCLES"
scene.cycles.device = "CPU"
scene.cycles.samples = 2
scene.cycles.seed = 7
scene.cycles.use_adaptive_sampling = False
scene.cycles.use_denoising = False
scene.cycles.max_bounces = 2
scene.render.threads_mode = "FIXED"
scene.render.threads = 4
scene.render.resolution_x = 320
scene.render.resolution_y = 180
scene.render.resolution_percentage = 100
scene.world = bpy.data.worlds.new("Sky")
scene.world.color = (0.8, 0.8, 0.8)
camera = bpy.data.cameras.new("QA")
camera.type = "ORTHO"
camera.clip_end = 2000
obj = bpy.data.objects.new("QA", camera)
scene.collection.objects.link(obj)
scene.camera = obj
print("QA_OBJECTS", sum(o.type == "MESH" for o in scene.objects), flush=True)
for scale, direction in [(320, (0.55, -0.75, 1.3)), (95, (-0.9, 0.6, 1.0))]:
    v = Vector(direction)
    camera.ortho_scale = scale
    obj.location = Vector((-127, 128, -80)) + v*500
    obj.rotation_euler = v.to_track_quat("Z", "Y").to_euler()
    start = time.perf_counter()
    assert "FINISHED" in bpy.ops.render.render()
    print("QA_CYCLES", scale, round(time.perf_counter()-start, 3), flush=True)
