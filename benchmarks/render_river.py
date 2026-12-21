"""Low-resolution guide frames from a disposable delivered Blender scene. No scene save."""
from pathlib import Path
import bpy
import sys
import time

root = Path(sys.argv[-1]).resolve(strict=True)
out = root / "P03"
out.mkdir(exist_ok=False)
s = bpy.context.scene
assert s.frame_start == 1 and s.frame_end == 432
s.render.engine = "BLENDER_EEVEE" if "--eevee" in sys.argv else "BLENDER_WORKBENCH"
if s.render.engine == "BLENDER_EEVEE":
    s.eevee.taa_render_samples = 8
    if not any(o.type == "LIGHT" for o in s.objects):
        bpy.ops.object.light_add(type="SUN", rotation=(-0.9, 0.32, 0.12))
        bpy.context.object.data.energy = 2.5
    if s.world is None:
        s.world = bpy.data.worlds.new("Guide")
    s.world.color = (.58,.68,.84)
    s.view_settings.exposure = 0.5
s.display.render_aa = "OFF"
s.display.shading.light = "FLAT"
s.display.shading.color_type = "TEXTURE"
s.display.shading.show_shadows = False
s.display.shading.show_cavity = False
s.render.resolution_x = 384
s.render.resolution_y = 216
s.render.resolution_percentage = 100
s.render.image_settings.file_format = "PNG"
s.render.image_settings.color_mode = "RGB"
s.render.image_settings.color_depth = "8"
s.render.image_settings.compression = 12
s.render.use_file_extension = True
s.render.use_compositing = False
s.render.use_sequencer = False
s.view_settings.view_transform = "Standard"
start = time.monotonic()
for frame in [1,126,168,169,185,241,317,432,*range(167,217)]:
    s.frame_set(frame)
    if 167<=frame<=216 and (root/"sample-0432.png").exists():
        target = out / f"P03_{frame:04d}.png"
    else:
        target = root / f"sample-{frame:04d}.png"
    s.render.filepath = str(target)
    bpy.ops.render.render(write_still=True)
    assert target.is_file()
    print("GX_FRAME",frame, s.camera.name,round(time.monotonic()-start,1),flush=True)
assert len(list(out.glob("*.png")))==50
print("GX_RETURN_READY",flush=True)
