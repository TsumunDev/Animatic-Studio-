"""Run in a fresh Blender with the reviewed local MiEx checkout. No addon installation."""
import bpy
import importlib.util
import json
from pathlib import Path
import sys
import time
from mathutils import Vector

source, dest = map(Path, sys.argv[sys.argv.index("--")+1:])
if dest.exists() or dest.suffix != '.blend':
    raise ValueError("Choose a new blend")
addon = Path(__file__).resolve().parents[3] / "MiEx/extras/Blender/BlenderAddon/MiExImport.py"
sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("bench_miex", addon)
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)
bpy.ops.wm.read_factory_settings(use_empty=True)
mod.register()
start = time.perf_counter()
result = bpy.ops.mieximport.world(filepath=str(source.resolve(strict=True)), import_type="render",
                                  hide_background="show", flatten=True)
if "FINISHED" not in result:
    raise RuntimeError(result)
scene = bpy.context.scene
objects = [o for o in scene.objects if o.type == "MESH"]
points = [o.matrix_world @ Vector(v) for o in objects for v in o.bound_box]
lo = Vector(tuple(map(min, zip(*points))))
hi = Vector(tuple(map(max, zip(*points))))
data = dict(seconds=time.perf_counter()-start, meshes=len(objects),
            faces=sum(len(o.data.polygons) for o in objects), images=len(bpy.data.images),
            materials=len(bpy.data.materials), bounds=[list(lo),list(hi)])
print("MIEX_IMPORTED", json.dumps(data), flush=True)
for screen in bpy.data.screens:
    for area in screen.areas:
        if area.type == 'VIEW_3D':
            view = area.spaces.active
            view.shading.type = 'SOLID'
            view.shading.color_type = 'TEXTURE'
            view.overlay.show_overlays = False
            view.region_3d.view_distance = (hi-lo).length * 1.10
            view.region_3d.view_location = (lo+hi)*0.5
            view.region_3d.view_rotation = Vector((0.95,-1.20,0.90)).to_track_quat("Z","Y")
            view.region_3d.view_perspective = "ORTHO"
            view.clip_end = max(view.clip_end, (hi-lo).length*12)
for mat in bpy.data.materials:
    if mat.node_tree:
        tex = next((n for n in mat.node_tree.nodes if n.type == 'TEX_IMAGE' and n.image), None)
        if tex:
            mat.node_tree.nodes.active = tex
bpy.ops.file.pack_all()
bpy.ops.wm.save_as_mainfile(filepath=str(dest), check_existing=False, compress=False)
