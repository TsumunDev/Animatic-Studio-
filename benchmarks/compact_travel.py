"""Verify the settled view after jumps and save only a temporary copy."""
import bpy
import json
import sys
import tempfile
import time
import traceback
from pathlib import Path
from mathutils import Vector

report = Path(sys.argv[sys.argv.index("--")+1])
scene = bpy.context.scene
area = next(a for a in bpy.context.screen.areas if a.type == "VIEW_3D")
rv = area.spaces.active.region_3d
bg = (bpy.data.collections.get("Animatic Studio Background") or bpy.data.collections["Geonexis Background"])
fg = (bpy.data.collections.get("Animatic Studio Foreground") or bpy.data.collections["Geonexis Foreground"])
tiles = [c for c in bpy.data.collections if "gx_min" in c]
subjects = [o for o in bpy.data.objects if "gx_min" in o] or tiles
start = time.monotonic()
source = bpy.data.filepath
steps = [(0.5, 0.5), (0.12, 0.12), (0.88, 0.88), (0.5, 0.5)]
observed = []
index = 0
pending = None


def needed(c):
    points = [rv.perspective_matrix @ Vector((x,y,z,1.0))
              for x in (c["gx_min"][0], c["gx_max"][0])
              for y in (c["gx_min"][1], c["gx_max"][1])
              for z in (c["gx_min"][2], c["gx_max"][2])]
    return not any(all(sign*p[axis] > p.w for p in points) for sign in (-1,1) for axis in (0,1))


def check():
    global index, pending
    assert time.monotonic() - start < 180
    if abs(rv.view_distance - 160.0) > 0.001:
        rv.view_distance = 160.0
        rv.update()
        return 0.01
    if any(z.hide_viewport for z in bg.children):
        return 0.01
    assert tiles and not any(c.hide_render for c in [bg,fg,*bg.children,*tiles])
    if index == len(steps):
        # Rotation can be prefetched more widely at launch than after a
        # translation. The exact set needed on screen must be identical.
        assert observed[0]["required"] == observed[-1]["required"]
        assert observed[1]["tiles"] != observed[2]["tiles"]
        with tempfile.TemporaryDirectory(dir=report.parent) as tmp:
            dst = str(Path(tmp)/"check.blend")
            result = bpy.ops.wm.save_as_mainfile(filepath=dst, copy=True, compress=True,
                                                 check_existing=False, relative_remap=False)
            assert "FINISHED" in result and bpy.data.filepath == source
            assert all(z.hide_viewport for z in bg.children)
            assert all(not c.hide_viewport for c in [*tiles,*subjects])
        with report.open("x", encoding="utf-8") as file:
            json.dump(dict(steps=observed, restored=True), file, indent=2)
        bpy.ops.wm.quit_blender()
        return None
    if pending is None:
        x0,z0,x1,z1 = scene["geonexis_bounds_chunks"]
        ox,oy,oz = scene["geonexis_world_origin_xyz"]
        a,b = steps[index]
        rv.view_location = ((x0+(x1+1-x0)*a)*16-ox, oz-(z0+(z1+1-z0)*b)*16, 80-oy)
        rv.view_distance = 160.0
        rv.update()
        pending = time.monotonic()
        area.tag_redraw()
        return 0.25
    required = [c for c in subjects if needed(c)]
    assert required
    missed = [c for c in required if c.hide_viewport or (c not in tiles and not c.visible_get())]
    if missed and time.monotonic()-pending < 15:
        area.tag_redraw()
        return 0.1
    assert not missed, [c.name for c in missed]
    live = sorted(c.name for c in tiles if not c.hide_viewport and any(not o.hide_viewport for o in c.objects))
    assert 0 < len(live) <= len(tiles)
    observed.append(dict(position=steps[index], tiles=live, required=sorted(c.name for c in required),
                         seconds=time.monotonic()-pending))
    pending = None
    index += 1
    return 0.1


def tick():
    try:
        return check()
    except Exception:
        traceback.print_exc()
        bpy.ops.wm.quit_blender()
        return None


bpy.app.timers.register(tick, first_interval=0.1)
