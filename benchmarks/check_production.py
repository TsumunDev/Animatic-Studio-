"""Blender background rehearsal on a disposable two- or six-shot copy only."""
import sys
import json
import shutil
import hashlib
from pathlib import Path
import bpy

bridge = Path(__file__).resolve().parents[1] / "native/src/stage/cameras"
for module in ("import_cameras", "import_shots", "link_candidate", "continuity", "production"):
    script = (bridge / (module + ".py")).read_text(encoding="utf-8").split("if __name__")[0]
    exec(compile(script, str(bridge / (module + ".py")), "exec"))

def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()

base = Path(sys.argv[-1]).resolve(strict=True)
assert base.name == "plateau-1"
source = base / "Cameras.blend"
initial = digest(source)

def scratch():
    for index in range(2, 200):
        path = base.parent / ("plateau-%d" % index)
        try:
            path.mkdir()
        except FileExistsError:
            continue
        shutil.copyfile(base / "cameras.json",path / "cameras.json")
        return path
    raise RuntimeError("Too many prior rehearsals")

native = _prod_read(base / "performance.json",64<<20)
lengths = [s["frames"] for s in native["shots"]]
assert lengths in ([32,26],[72,96,48,72,72,72])
index = 1 if len(lengths)==2 else 2
start = sum(lengths[:index])
head = start if index==1 else 184
key = str(native["shots"][index]["id"])
origin = native["origin"]
_work_dependencies(source,origin)
scene = _work_open(source)
work = scratch()
context = _prod_read(base/"production.json")["context"] if (base/"production.json").exists() else {"project":"test"}
if (base/"terrain.gx").is_file():
    shutil.copyfile(base/"terrain.gx",work/"terrain.gx")
    print("GX_GROUND_INPUT", _prod_ground(scene,work),flush=True)
_prod_write(work / "performance.json",native,64<<20)
_prod_seal(scene,work,native,{**context,"project":"test"})
scene.frame_set(1)
camera = _prod_index(scene,native)[0][key]
camera.name = "Renamed by artist"
light = bpy.data.lights.new("Proof","POINT")
light.energy = 317.25
scene.collection.objects.link(bpy.data.objects.new("Proof",light))
mat = next(m for m in bpy.data.materials if not m.library)
mat.diffuse_color = [0.2,0.3,0.4,1.0]
rig = next(iter(_prod_index(scene,native)[1].values()))
wrist = next((b for b in rig.pose.bones if "right_arm" in b.name),rig.pose.bones[0])
wrist.constraints.new("LIMIT_ROTATION")
wrist.rotation_mode = "QUATERNION"
wrist.rotation_quaternion.rotate(__import__('mathutils').Euler((0.2,0.0,0.0)))
wrist.keyframe_insert("rotation_quaternion",frame=head+1)
path = work/"Cameras.blend"
_work_save(path)
fingerprint=digest(path)
request = _prod_read(base / "performance.json",64<<20)
request["head"]=head
for view in request["shots"][index]["views"]:
    view["aspect"]=9/16
    view["fov"]=48.
request["shots"][index]["revision"] += 1
request["shots"][0]["revision"] += 1
for view in request["shots"][0]["views"]:
    view["fov"]=52.
trial=scratch()
_prod_write(trial/"request.json",request,64<<20)
bpy.ops.wm.read_factory_settings(use_empty=True)
_prod_run(path,fingerprint,trial,key,"inspect","test",origin)
review=_prod_read(trial/"review.json")
print("GX_INSPECTION",review, flush=True)
assert review["eligible"]
assert review["choices"] == [native["shots"][0]["id"],int(key)]
bpy.ops.wm.read_factory_settings(use_empty=True)
_prod_run(path,fingerprint,trial,key,"trial","test",origin)
partial=trial/".Cameras.partial.blend"
bpy.ops.wm.read_factory_settings(use_empty=True)
_prod_run(partial,digest(partial),trial,key,"verify","test",origin)
scene=bpy.context.scene
assert bpy.data.lights["Proof"].energy == 317.25
updated=_prod_read(trial/"performance.json",64<<20)
assert updated["shots"][0]==native["shots"][0]
assert list(_prod_read(trial/"production.json")["blender"]["pose_samples"].values())[0][1][0]==lengths[0]
assert _prod_index(scene,updated)[0][key].name=="Renamed by artist"
assert len(_prod_index(scene,updated)[0])==len(lengths)
cam=_prod_index(scene,updated)[0][key]
cam["gx_shot"]="invalid"
try:
    _prod_index(scene,updated)
except ValueError:
    pass
else:
    raise AssertionError("Missing shot ID accepted")
cam["gx_shot"]=key
assert not _prod_deltas(_prod_read(trial/"production.json"),updated,key,cam,
                        _prod_read(trial/"production.json")["blender"])[1]
verify_shots(scene,updated)
for n, length in enumerate(lengths):
    for local in (0,length-1):
        scene.frame_set(sum(lengths[:n])+local+1)
        assert scene.camera["gx_shot"]==str(native["shots"][n]["id"])
multi=scratch()
_prod_write(multi/"request.json",request,64<<20)
_prod_run(path,fingerprint,multi,key,"trial","test",origin,review["choices"])
second=multi/".Cameras.partial.blend"
bpy.ops.wm.read_factory_settings(use_empty=True)
_prod_run(second,digest(second),multi,key,"verify","test",origin,review["choices"])
assert _prod_read(multi/"performance.json",64<<20)["shots"]==request["shots"]
print("GX_MULTI_REOPEN_OK",review["choices"],head+1,flush=True)
if (base/"terrain.gx").is_file():
    assert digest(base/"terrain.gx")==digest(multi/"terrain.gx")==digest(trial/"terrain.gx")
    print("GX_GROUND_REOPEN_OK",_prod_ground(bpy.context.scene,multi),flush=True)
scene=_work_open(path)
cam=_prod_index(scene,native)[0][key]
cam.data.lens = 35.25
cam.data.keyframe_insert("lens", frame=38)
conflict=scratch()
if (work/"terrain.gx").is_file():
    shutil.copyfile(work/"terrain.gx",conflict/"terrain.gx")
shutil.copyfile(work/"production.json",conflict/"production.json")
shutil.copyfile(work/"performance.json",conflict/"performance.json")
conflict_file=conflict/"Cameras.blend"
_work_save(conflict_file)
refusal=scratch()
_prod_write(refusal/"request.json",request,64<<20)
bpy.ops.wm.read_factory_settings(use_empty=True)
_prod_run(conflict_file,digest(conflict_file),refusal,key,"inspect","test",origin)
assert not _prod_read(refusal/"review.json")["eligible"]
assert _prod_read(refusal/"review.json")["choices"]==review["choices"][:1]
assert digest(path)==fingerprint and digest(source)==initial
print("GX_PRODUCTION_REHEARSAL_OK",trial,flush=True)
