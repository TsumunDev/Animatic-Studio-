"""Use only in a dedicated Blender process with a focused Animatic Studio probe."""
import hashlib
from pathlib import Path
import runpy
import sys
import time
import traceback

import bpy
import gpu
import numpy as np


report = Path(sys.argv[sys.argv.index("--") + 1])
assert not report.exists()
assert not any(report.with_suffix(f".{key}.png").exists() for key in
               ("before","active","full","foreground","relief","repeat","restored","again"))
scene = bpy.context.scene
large = scene.get("geonexis_tiles") == 96
wide = scene.get("geonexis_tiles") == 16
module = runpy.run_path(str(Path(__file__).resolve().parents[1] / "studio/blender_relief.py"))
operator = module["GX_OT_relief"]
cells = [cell for cell in module["background"](scene) if cell is not None]
if large:
    assert 0 < len(cells) <= 92*1024
    assert all(-767 <= a < c <= 769 and -512 <= d < b <= 512 and
               (a >= 129 or c <= -127 or b <= -128 or d >= 128) for a,b,c,d,h in cells)
elif wide:
    assert len(cells) == 3072, len(cells)
    assert all(-79 <= a < c <= 177 and -128 <= d < b <= 128 and
               (a >= 113 or c <= -15 or b <= -64 or d >= 64) for a,b,c,d,h in cells)
else:
    assert len(cells) == 192
    assert all(-30 <= a < c <= 32 and -31 <= d < b <= 31 and (a >= 1 or b <= 0)
               for a,b,c,d,h in cells)
points, colors, indices = module["triangles"](cells, scene)
walls = 256 if wide else 48
assert np.isfinite(points).all() and np.isfinite(colors).all()
if not large:
    assert indices.shape == ((len(cells)+walls)*2,3), indices.shape
top = points[:4*len(cells)]
assert len(set(map(tuple, top))) == len(set(map(tuple, top[:,:2])))
zones = list((scene.collection.children.get("Animatic Studio Background") or scene.collection.children["Geonexis Background"]).children)
assert all(z.hide_viewport and not z.hide_render for z in zones)
area = next(a for a in bpy.context.screen.areas if a.type == "VIEW_3D")
area.spaces.active.region_3d.view_distance = 315 if wide else 92
area.spaces.active.region_3d.view_location = (49,0,24) if wide else (0,0,34)
if large:
    area.spaces.active.region_3d.view_distance = 1850
    area.spaces.active.region_3d.view_location = (1,0,-80)
engine = sys.argv[sys.argv.index("--") + 2:]
assert engine in ([], ["BLENDER_EEVEE"], ["CYCLES"])
scene.render.engine = engine[0] if engine else "BLENDER_WORKBENCH"
if scene.render.engine == "CYCLES":
    scene.cycles.samples = 2
    scene.cycles.use_denoising = False
if scene.render.engine == "BLENDER_EEVEE":
    scene.eevee.taa_render_samples = 2
scene.render.resolution_x = 320
scene.render.resolution_y = 240
scene.render.resolution_percentage = 100
scene.render.image_settings.file_format = "PNG"
scene.render.use_stamp = False
scene.display.render_aa = "OFF"
initial = len(scene.objects), len(bpy.data.meshes)
draws = []
closed = []
changed = []
original_draw, original_cancel = operator.draw_relief, operator.cancel


def capture():
    region = bpy.context.region
    buf = gpu.state.active_framebuffer_get().read_color(0,0,region.width,region.height,4,0,"UBYTE")
    return np.frombuffer(buf,dtype=np.uint8).reshape((region.height,region.width,4))[::-1,:,:3].copy()


def draw(self):
    before = capture() if bpy.context.area == self.area and len(draws) == 1 else None
    original_draw(self)
    if bpy.context.area == self.area and not self.error:
        draws.append(time.perf_counter())
        if before is not None:
            after = capture()
            changed.append(int(np.count_nonzero(np.any(before != after,axis=2))))


def cancel(self, context):
    original_cancel(self, context)
    closed.append(self.handle is None)


operator.draw_relief, operator.cancel = draw, cancel
bpy.utils.register_class(operator)


renders = {}


def render(label):
    out = report.with_suffix("." + label + ".png")
    assert not out.exists()
    scene.render.filepath = str(out)
    bpy.ops.render.render(write_still=True)
    # Compare decoded pixels. Blender can embed per-render metadata in PNGs.
    image = bpy.data.images.load(str(out), check_existing=False)
    try:
        pixels = np.empty(len(image.pixels), np.float32)
        image.pixels.foreach_get(pixels)
        renders[label] = pixels.reshape((-1,4))
        return hashlib.sha256(pixels.tobytes()).hexdigest()
    finally:
        bpy.data.images.remove(image)


start = time.perf_counter()
baseline = None
enabled = None


def tick():
    global baseline, enabled
    try:
        assert time.perf_counter() - start < 100
        if baseline is None:
            with bpy.context.temp_override(area=area):
                bpy.ops.screen.screenshot_area(filepath=str(report.with_suffix(".before.png")))
            baseline = "viewport-only"
            if not large:
                baseline = render("full")
                if scene.render.engine == "BLENDER_EEVEE":
                    render("repeat")
                for zone in zones:
                    zone.hide_render = True
                assert render("foreground") != baseline, "camera or render excludes the background"
                for zone in zones:
                    zone.hide_render = False
                if scene.render.engine == "BLENDER_EEVEE":
                    baseline = render("restored")
                    render("again")
            assert bpy.ops.wm.geonexis_relief("INVOKE_DEFAULT") == {"RUNNING_MODAL"}
        elif len(draws) >= 3 and enabled is None:
            assert not closed
            assert changed and changed[0] > 100, changed
            with bpy.context.temp_override(area=area):
                bpy.ops.screen.screenshot_area(filepath=str(report.with_suffix(".active.png")))
            enabled = "viewport-only" if large else render("relief")
            if renders:
                for label in renders:
                    diff = np.abs(renders.get("restored",renders["full"]) - renders[label])
                    print("GX_DIFF", label, int(np.count_nonzero(diff.any(axis=1))),
                          float(diff.max()), float(diff.mean()), flush=True)
            assert enabled == baseline, (enabled, baseline)
            bpy.context.window.event_simulate(type="ESC", value="PRESS")
        elif closed:
            assert enabled and closed == [True]
            assert all(z.hide_viewport and not z.hide_render for z in zones)
            assert initial == (len(scene.objects), len(bpy.data.meshes))
            report.write_text(f"PASS {gpu.platform.backend_type_get()} cells={len(cells)} draws={len(draws)} changed={changed[0]} render={enabled}")
            bpy.ops.wm.quit_blender()
            return None
        area.tag_redraw()
        return 0.1
    except Exception:
        report.write_text(traceback.format_exc(), encoding="utf-8")
        bpy.ops.wm.quit_blender()
        return None


bpy.app.timers.register(tick, first_interval=0.3)
