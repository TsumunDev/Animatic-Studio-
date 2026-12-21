"""Dedicated interactive Blender process only. Count distinct completed 3D draws."""
import bpy
import gpu
import json
import statistics
import sys
import time
from pathlib import Path
from mathutils import Quaternion

report, started, *options = sys.argv[sys.argv.index("--")+1:]
assert options in ([], ["--all-tiles"], ["--steps"], ["--full-steps"], ["--progressive"], ["--progressive-close"], ["--near"], ["--follow"])
staged = options in (["--steps"], ["--full-steps"])
close_up = options in (["--progressive-close"], ["--near"], ["--follow"])
progressive = close_up or options == ["--progressive"]
follow = options == ["--follow"]
missed = []
matrices = []
if follow:
    import numpy as np
    subjects = [o for o in bpy.data.objects if "gx_min" in o]
    if not subjects:
        subjects = [t for t in bpy.data.collections if "gx_min" in t]
    assert subjects
    corners = np.array([[(x,y,z,1.0) for x in (c["gx_min"][0],c["gx_max"][0])
                          for y in (c["gx_min"][1],c["gx_max"][1])
                          for z in (c["gx_min"][2],c["gx_max"][2])] for c in subjects])
stages = []
steps = []
phase = time.time()
area = next(a for a in bpy.context.screen.areas if a.type == "VIEW_3D")
view = area.spaces.active
rv = view.region_3d
if options and not progressive:
    # Benchmark a complete view without changing the saved opening preset.
    scene = bpy.context.scene
    background = (bpy.data.collections.get("Animatic Studio Background") or bpy.data.collections["Geonexis Background"])
    assert scene.get("geonexis_focus")
    if staged:
        zones = sorted(background.children, key=lambda zone: zone.name)
        assert len(zones) == scene["geonexis_zones"] and all(z.hide_viewport for z in zones)
        steps = [1, 4, 8, 0]
        if options == ["--full-steps"]:
            steps = [1, 4, 8, 12, len(zones), 0]
    elif scene.get("geonexis_zones"):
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
distances = []
deadline = time.perf_counter() + 150
requested = 0


def drawn():
    if bpy.context.area == area and requested > len(samples):
        if follow:
            matrices.append((np.array(rv.perspective_matrix), [c.hide_viewport for c in subjects]))
        distances.append(rv.view_distance)
        samples.append((time.perf_counter(), time.time()))


def tick():
    global requested, phase
    if progressive and time.perf_counter() < deadline and not samples:
        zones_live = (bpy.data.collections.get("Animatic Studio Background") or bpy.data.collections["Geonexis Background"]).children
        if any(zone.hide_viewport for zone in zones_live):
            # Keep the same close framing during warm-up too. Otherwise
            # startup zoom events may realise the entire panorama first.
            if follow and abs(rv.view_distance - 160.0) > 0.001:
                rv.view_distance = 160.0
                rv.update()
            return 0.01
    if len(samples) >= 35 or time.perf_counter() > deadline:
        data = dict(file=bpy.data.filepath, blender=bpy.app.version_string,
                    backend=gpu.platform.backend_type_get(), device=gpu.platform.renderer_get(),
                    view=[area.width, area.height, view.shading.type, view.shading.color_type],
                    view_distance=rv.view_distance, draws=len(samples), all_tiles_forced=options == ["--all-tiles"])
        if len(samples) == 35:
            data["distance_range"] = [min(distances), max(distances)]
            if close_up and any(abs(v - 160.0) > 0.001 for v in distances[5:]):
                print("Cadrage modifié pendant la mesure", data["distance_range"], flush=True)
                bpy.ops.wm.quit_blender()
                return None
            durations = [samples[i][0]-samples[i-1][0] for i in range(5, 35)]
            data.update(open_first_draw_s=samples[0][1]-(phase if stages else float(started)),frames_s=durations,
                        fps=30/sum(durations), median_ms=statistics.median(durations)*1000,
                        p95_ms=sorted(durations)[28]*1000)
        if progressive:
            assert len(samples)==35
            assert not any(z.hide_viewport for z in (bpy.data.collections.get("Animatic Studio Background") or bpy.data.collections["Geonexis Background"]).children)
            data["zones"] = len((bpy.data.collections.get("Animatic Studio Background") or bpy.data.collections["Geonexis Background"]).children)
            graph = bpy.context.evaluated_depsgraph_get()
            rendered = [o for name in ("Animatic Studio Background", "Animatic Studio Foreground")
                        for o in bpy.data.collections[name].all_objects if o.type=="MESH" and o.visible_get()]
            data["faces"] = sum(len(o.evaluated_get(graph).data.polygons) for o in rendered)
            if follow:
                for matrix, hidden in matrices:
                    clip = corners[hidden] @ matrix.T
                    separated = ((clip[:,:,:2]>clip[:,:,3:4]).all(axis=1)
                                 | (clip[:,:,:2]<-clip[:,:,3:4]).all(axis=1))
                    missed.append(int((~separated.any(axis=1)).sum()))
                data.update(subjects=len(subjects),missed=missed, total_faces=bpy.context.scene["geonexis_quads"])
                if any(missed) or data["faces"] <= 0:
                    print("Visibility failure", missed, data["faces"], flush=True)
                    bpy.ops.wm.quit_blender()
                    return None
            elif data["faces"] != bpy.context.scene["geonexis_quads"]:
                print("Incomplete visibility", data["faces"], bpy.context.scene["geonexis_quads"], flush=True)
                bpy.ops.wm.quit_blender()
                return None
        if staged:
            active = [z for z in zones if not z.hide_viewport]
            tiles = list((bpy.data.collections.get("Animatic Studio Foreground") or bpy.data.collections["Geonexis Foreground"]).children)
            tiles.extend(t for z in active for t in z.children)
            graph = bpy.context.evaluated_depsgraph_get()
            faces = sum(len(o.evaluated_get(graph).data.polygons) for t in tiles
                        for o in t.objects if o.type == "MESH")
            data.update(zones=len(active), sectors=len(tiles), faces=faces,
                        side=scene.get("geonexis_sector_chunks", 2),
                        start=phase, end=time.time())
            stages.append(data)
        Path(report).write_text(json.dumps(stages if staged else data,indent=2),encoding="utf8")
        if steps and len(samples) == 35:
            n = steps.pop(0)
            phase = time.time()
            for i, zone in enumerate(zones):
                zone.hide_viewport = i >= n
            bpy.context.view_layer.update()
            requested = 0
            distances.clear()
            samples.clear()
            return 0.1
        bpy.types.SpaceView3D.draw_handler_remove(handle, 'WINDOW')
        bpy.ops.wm.quit_blender()
        return None
    if requested == len(samples):
        if close_up:
            # Keep the camera fixed even if the opening view is still animating.
            scene = bpy.context.scene
            x0,z0,x1,z1 = scene["geonexis_bounds_chunks"]
            ox,oy,oz = scene["geonexis_world_origin_xyz"]
            rv.view_location = ((x0+x1+1)*8-ox, oz-(z0+z1+1)*8, 80-oy)
            rv.view_distance = 160.0
            rv.view_perspective = "ORTHO"
        requested += 1
        rv.view_rotation = Quaternion((0,0,1), requested*0.035) @ initial
        area.tag_redraw()
    return 0.001


handle = bpy.types.SpaceView3D.draw_handler_add(drawn, (), 'WINDOW', 'POST_PIXEL')
def checked_tick():
    try:
        return tick()
    except Exception:
        import traceback
        traceback.print_exc()
        bpy.ops.wm.quit_blender()
        return None


bpy.app.timers.register(checked_tick, first_interval=0.1)
