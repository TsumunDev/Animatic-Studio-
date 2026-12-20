"""Dedicated interactive Blender process only. Count distinct completed 3D draws."""
import bpy
import json
import statistics
import sys
import time
from pathlib import Path
from mathutils import Quaternion

report, started, *options = sys.argv[sys.argv.index("--")+1:]
assert options in ([], ["--all-tiles"])
area = next(a for a in bpy.context.screen.areas if a.type == "VIEW_3D")
view = area.spaces.active
rv = view.region_3d
if options:
    # Benchmark a complete view without changing the saved opening preset.
    scene = bpy.context.scene
    background = bpy.data.collections["Geonexis Background"]
    assert scene.get("geonexis_focus")
    if scene.get("geonexis_zones"):
        for zone in background.children:
            zone.hide_viewport = False
    background.hide_viewport = False
    x0,z0,x1,z1 = scene["geonexis_bounds_chunks"]
    ox,oy,oz = scene["geonexis_world_origin_xyz"]
    y0,y1 = scene["geonexis_y_range"]
    rv.view_location = ((x0+x1+1)*8-ox, oz-(z0+z1+1)*8, (y0+y1+1)/2-oy)
    rv.view_distance = 1.1*((16*(x1-x0+1))**2+(16*(z1-z0+1))**2+(y1-y0+1)**2)**0.5
    bpy.context.view_layer.update()
initial = rv.view_rotation.copy()
samples = []
deadline = time.perf_counter() + 150
requested = 0


def drawn():
    if bpy.context.area == area and requested > len(samples):
        samples.append((time.perf_counter(), time.time()))


def tick():
    global requested
    if len(samples) >= 35 or time.perf_counter() > deadline:
        bpy.types.SpaceView3D.draw_handler_remove(handle, 'WINDOW')
        data = dict(file=bpy.data.filepath, blender=bpy.app.version_string,
                    view=[area.width, area.height, view.shading.type, view.shading.color_type],
                    draws=len(samples), all_tiles_forced=bool(options))
        if len(samples) == 35:
            durations = [samples[i][0]-samples[i-1][0] for i in range(5, 35)]
            data.update(open_first_draw_s=samples[0][1]-float(started),frames_s=durations,
                        fps=30/sum(durations), median_ms=statistics.median(durations)*1000,
                        p95_ms=sorted(durations)[28]*1000)
        Path(report).write_text(json.dumps(data,indent=2),encoding="utf8")
        bpy.ops.wm.quit_blender()
        return None
    if requested == len(samples):
        requested += 1
        rv.view_rotation = Quaternion((0,0,1), requested*0.035) @ initial
        area.tag_redraw()
    return 0.001


handle = bpy.types.SpaceView3D.draw_handler_add(drawn, (), 'WINDOW', 'POST_PIXEL')
bpy.app.timers.register(tick, first_interval=0.1)
