"""Blender -b --factory-startup --disable-autoexec --offline-mode
--python-exit-code 1 --python benchmarks/check_stage_candidate.py
"""

import hashlib
import json
import runpy
import shutil
from pathlib import Path
from tempfile import TemporaryDirectory

import bpy


ROOT = Path(__file__).resolve().parents[1]
SCRIPTS = ROOT / "native/src/stage/cameras"
LINK = runpy.run_path(str(SCRIPTS / "link_candidate.py"))
CONTINUITY = runpy.run_path(str(SCRIPTS / "continuity.py"), init_globals=LINK)
ORIGIN = [3216, 74, -9132]
ROOTS = ("Animatic Studio Background", "Animatic Studio Foreground")
ZONE = "Zone X 0…1 Z 0…1"


def take(scene, root, plan):
    source = root / "takes" / plan / "scene.blend"
    source.parent.mkdir(parents=True)
    assert bpy.ops.wm.save_as_mainfile(filepath=str(source), copy=True) == {"FINISHED"}
    digest = hashlib.sha256(source.read_bytes()).hexdigest()
    source.with_name("manifest.json").write_text(json.dumps({
        "schema": "geonexis-take-v1", "plan_id": plan, "blend": f"takes/{plan}/scene.blend",
        "sha256": digest, "origin": list(scene["geonexis_world_origin_xyz"]),
        "bytes": source.stat().st_size,
    }))
    return source, digest


def open_work(path):
    assert bpy.ops.wm.open_mainfile(filepath=str(path), load_ui=False, use_scripts=False) == {"FINISHED"}
    return bpy.context.scene


def run(scratch):
    root = scratch / "original project"
    scene = bpy.context.scene
    scene["geonexis_compact"] = 1
    scene["geonexis_world_origin_xyz"] = ORIGIN
    for name in ROOTS:
        scene.collection.children.link(bpy.data.collections.new(name))
    background = scene.collection.children[ROOTS[0]]
    zone = bpy.data.collections.new(ZONE)
    background.children.link(zone)
    zone.hide_viewport = True
    cube = bpy.data.objects["Cube"]
    zone.objects.link(cube)
    for group in list(cube.users_collection):
        if group != zone:
            group.objects.unlink(cube)
    mesh = cube.data.copy()
    foreground = bpy.data.objects.new("Terrain foreground", mesh)
    scene.collection.children[ROOTS[1]].objects.link(foreground)
    source, digest = take(scene, root, "1" * 64)
    foreground.location.y = 5
    version_two, digest_two = take(scene, root, "2" * 64)

    scene = open_work(source)
    work = root / "plateau-1000" / "Cameras.blend"
    work.parent.mkdir()
    assert bpy.ops.wm.save_as_mainfile(filepath=str(work), copy=True) == {"FINISHED"}
    scene = open_work(work)
    actor = bpy.data.objects.new("Edited actor", None)
    scene.collection.objects.link(actor)
    actor.location.x = 2.5
    local_camera = scene.camera
    local_terrain = scene.collection.children[ROOTS[0]]
    bpy.context.view_layer.update()
    active_before = {obj.original for obj in bpy.context.evaluated_depsgraph_get().objects}
    try:
        LINK["link_candidate"](scene, source, "0" * 64)
    except ValueError as error:
        assert "manifest, digest, or terrain origin" in str(error), error
    else:
        raise AssertionError("Unexpected digest accepted")
    candidate = LINK["link_candidate"](scene, source, digest)
    assert LINK["link_candidate"](scene, source, digest) == candidate
    candidate_two = LINK["link_candidate"](scene, version_two, digest_two)
    linked_foreground = candidate_two.children[ROOTS[1]].objects["Terrain foreground"]
    assert linked_foreground.location.y == 5 and foreground_is_local(scene)
    bpy.context.view_layer.update()
    assert active_before == {obj.original for obj in bpy.context.evaluated_depsgraph_get().objects}
    assert scene.camera == local_camera and actor.location.x == 2.5
    assert scene.collection.children[ROOTS[0]] == local_terrain
    assert bpy.ops.wm.save_as_mainfile(filepath=str(work)) == {"FINISHED"}

    # Move the project tree under a different absolute directory before opening.
    moved = scratch / "relocated project"
    shutil.copytree(root, moved)
    moved_work = moved / work.relative_to(root)
    scene = open_work(moved_work)
    for reviewed in (digest, digest_two):
        candidate = LINK["verify_candidate"](scene, reviewed)
        library = candidate.children[ROOTS[0]].library
        assert Path(bpy.path.abspath(library.filepath)).resolve().is_relative_to(moved)
    assert foreground_is_local(scene)
    assert scene.collection.children[ROOTS[0]].children[ZONE].hide_viewport
    assert scene.objects["Edited actor"].location.x == 2.5
    assert scene.camera.name == "Camera" and any(obj.type == "LIGHT" for obj in scene.objects)
    assert hashlib.sha256(source.read_bytes()).hexdigest() == digest
    assert hashlib.sha256(version_two.read_bytes()).hexdigest() == digest_two
    continuity(root, work, source, digest, version_two, digest_two)
    scene = open_work(moved_work)
    # A same-size edit behind a resolved library must fail digest verification.
    moved_source = moved / source.relative_to(root)
    with moved_source.open("r+b") as file:
        file.seek(-1, 2)
        last = file.read(1)
        file.seek(-1, 2)
        file.write(bytes([last[0] ^ 1]))
    try:
        LINK["verify_candidate"](scene, digest)
    except ValueError as error:
        assert "digest does not match" in str(error), error
    else:
        raise AssertionError("Modified terrain library accepted")



def continuity(root, base, source, digest, second_take, digest_two):
    scene = open_work(base)
    old_candidate = LINK["verify_candidate"](scene, digest_two)
    bpy.data.collections.remove(old_candidate)
    # Retain this deliberate visibility change as well as manual shot and rig edits.
    accepted = LINK["verify_candidate"](scene, digest)
    accepted.hide_viewport = False
    accepted.hide_render = False
    scene.camera.data.lens = 37
    scene.camera.location.x = 2.75
    scene.frame_start, scene.frame_end = (1, 150)
    marker = scene.timeline_markers.new("Manual cut", frame=72)
    marker.camera = scene.camera
    key = bpy.data.objects.new("Manual key", bpy.data.lights.new("Manual key", "AREA"))
    scene.collection.objects.link(key)
    key.data.energy = 850
    actor = scene.objects["Edited actor"]
    actor.location.x = 2.5
    actor.keyframe_insert("location", frame=1)
    actor.location.x = 3.25
    actor.keyframe_insert("location", frame=31)
    prop = bpy.data.objects.new("Manual prop", bpy.data.meshes.new("Manual prop"))
    scene.collection.objects.link(prop)
    prop.parent = actor
    prop.location.y = 1.5
    assert bpy.ops.wm.save_as_mainfile(filepath=str(base)) == {"FINISHED"}
    base_hash = hashlib.sha256(base.read_bytes()).hexdigest()
    child = root / "plateau-1001" / "Cameras.blend"
    child.parent.mkdir()
    registry = child.with_name("cameras.json")
    registry.write_text(json.dumps({
        "version": 1,
        "scope": {"world": "fixture", "dimension": "overworld", "series": "Animatic Studio",
                  "episode": "2", "scene": "Continuation", "location": "Valley"},
    }), encoding="utf-8")
    resume = CONTINUITY["resume_working_copy"]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    try:
        resume(registry, child, second_take, digest_two, base, base_hash, [0, 0, 0])
    except ValueError as error:
        assert "manifest, digest, or terrain origin" in str(error), error
    else:
        raise AssertionError("Mismatched origin accepted")
    assert not child.exists()
    resume(registry, child, second_take, digest_two, base, base_hash, ORIGIN)
    scene = bpy.context.scene
    assert scene.camera.location.x == 2.75
    assert abs(scene.camera.data.lens - 37) < 0.0001
    assert scene.timeline_markers["Manual cut"].camera == scene.camera
    assert scene.frame_end == 150
    assert scene.objects["Manual key"].data.energy == 850
    scene.frame_set(31)
    assert scene.objects["Edited actor"].location.x == 3.25
    assert scene.objects["Manual prop"].parent == scene.objects["Edited actor"]
    assert scene.objects["Manual prop"].location.y == 1.5
    assert scene["geonexis_working_parent_sha256"] == base_hash
    assert foreground_is_local(scene)
    assert not LINK["verify_candidate"](scene, digest, require_hidden=False).hide_viewport
    assert LINK["verify_candidate"](scene, digest_two).hide_viewport
    assert hashlib.sha256(base.read_bytes()).hexdigest() == base_hash
    assert hashlib.sha256(source.read_bytes()).hexdigest() == digest
    assert hashlib.sha256(second_take.read_bytes()).hexdigest() == digest_two

    # A descendant can resume an already accepted candidate without hiding it.
    descendant = root / "plateau-1002" / "Cameras.blend"
    descendant.parent.mkdir()
    child_hash = hashlib.sha256(child.read_bytes()).hexdigest()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    resume(registry, descendant, source, digest, child, child_hash, ORIGIN)
    scene = bpy.context.scene
    assert not LINK["verify_candidate"](scene, digest, require_hidden=False).hide_viewport
    assert LINK["verify_candidate"](scene, digest_two).hide_viewport
    assert scene.objects["Manual key"].data.energy == 850
    assert hashlib.sha256(child.read_bytes()).hexdigest() == child_hash

def foreground_is_local(scene):
    terrain = scene.collection.children[ROOTS[1]].objects["Terrain foreground"]
    return terrain.library is None and terrain.location.y == 0


if __name__ == "__main__":
    (ROOT / "target").mkdir(exist_ok=True)
    with TemporaryDirectory(prefix="stage-candidate-", dir=ROOT / "target") as folder:
        run(Path(folder))
    print(f"GX_CANDIDATE_VERIFIED Blender {bpy.app.version_string}", flush=True)
