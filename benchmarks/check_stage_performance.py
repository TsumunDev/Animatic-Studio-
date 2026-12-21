"""Run with Blender -b --factory-startup --disable-autoexec --offline-mode
--python-exit-code 1 --python benchmarks/check_stage_performance.py.
"""

import hashlib
import json
from pathlib import Path
from tempfile import TemporaryDirectory

import bpy
from mathutils import Euler, Matrix, Vector


ROOT = Path(__file__).resolve().parents[1]
SCRIPTS = ROOT / "native/src/stage/cameras"
ORIGIN = [29900000, 90, -29800000]
ZONE = "Zone X 0…1 Z 0…1"


def joint(position, orientation, scale):
    p = [a + b for a, b in zip(position, ORIGIN)]
    matrix = Euler(orientation).to_matrix() * scale
    return {"p": p, "axes": [list(axis) for axis in matrix.col]}


def sample(frame):
    return {"frame": frame, "joints": [
        joint((9 + frame, 2, 4), (0.25 * frame, 0.4, -0.5), 1.4),
        joint((8 + frame, 1, 4), (0.1, 1.5 * frame, 0), 0.9),
        joint((9.5 + frame, 1.7, 3.75), (0, 0.7, 0.3 * frame), 0.7),
    ]}


def run(folder):
    # Execute the scripts in one namespace, as in the transfer worker.
    scripts = (SCRIPTS / "import_cameras.py").read_text(encoding="utf-8").split("if __name__", 1)[0]
    scripts += "\n" + (SCRIPTS / "import_performance.py").read_text(encoding="utf-8")
    transfer = {}
    exec(compile(scripts, "Animatic Studio transfer worker", "exec"), transfer)
    scene = bpy.context.scene
    scene["geonexis_compact"] = 1
    scene["geonexis_world_origin_xyz"] = ORIGIN
    # Preserve the compact terrain hierarchy and the take's existing render rig.
    terrain = bpy.data.collections.new("Animatic Studio Background")
    scene.collection.children.link(terrain)
    hidden = bpy.data.collections.new(ZONE)
    terrain.children.link(hidden)
    hidden.hide_viewport = True
    input_take, output_take = folder / "base.blend", folder / "performance.blend"
    bpy.ops.wm.save_as_mainfile(filepath=str(input_take))
    digest = hashlib.sha256(input_take.read_bytes()).digest()

    registry = folder / "cameras.json"
    registry.write_text(json.dumps({"version": 1, "selected": 12, "cameras": [{
        "id": 12, "revision": 1, "name": "Camera fixture", "locked": True,
        "view": {"eye": [ORIGIN[0] + 8, 95, ORIGIN[2] + 7], "yaw": 35, "pitch": 30,
                 "fov": 51, "ortho": False, "scale": 15, "aspect": 1.5},
    }]}))
    transfer["import_cameras"](scene, registry)
    bones = [
        {"name": "hand", "parent": 1, "pivot": [0.8, 1.25, 0.15]},
        {"name": "body", "parent": None, "pivot": [0, 0.2, 0.1]},
        {"name": "held item", "parent": 0, "pivot": [1.1, 0.95, 0.05]},
    ]
    cubes = [
        {"bone": 2, "center": [1.4, 0.85, 0.05], "size": [0.6, 0.3, 0.4], "color": [90, 130, 170]},
        {"bone": 1, "center": [0, 0.6, 0.1], "size": [0.5, 0.8, 0.5], "color": [65, 81, 93]},
    ]
    item = {
        "id": (1 << 64) - 1, "name": "Actor fixture", "actor": True,
        "model": "fixture:actor", "bones": bones, "cubes": cubes,
        "samples": [sample(frame) for frame in range(3)],
    }
    prop = dict(
        item, id=1, name="Prop fixture", actor=False, model="fixture:prop",
        bones=[{"name": "pivot", "parent": None, "pivot": [0, 0, 0]}],
        cubes=[dict(cubes[0], bone=0)],
        samples=[{"frame": 1, "joints": [joint((5, 3, 2), (0.2, 0.3, 0.4), 1.2)]}],
    )
    attachment_samples = []
    for frame in range(3):
        hand = sample(frame)["joints"][0]
        offset = Matrix(hand["axes"]).transposed() @ Vector((0.2, -0.55, 0.3))
        pivot = [a + b for a, b in zip(hand["p"], offset)]
        attachment_samples.append({"frame": frame, "joints": [dict(hand, p=pivot)]})
    carried = dict(
        prop, id=2, name="Attached fixture", samples=attachment_samples,
        attachment={"target": item["id"], "bone": 0, "offset": [0.2, -0.55, 0.3]},
    )
    transferred = dict(
        prop, id=3, name="Transfer fixture",
        samples=[
            {"frame": 0, "joints": [joint((2, 1, 0), (0.1, 0.2, 0.3), 0.8)]},
            {"frame": 1, "joints": [joint((3, 1.5, 0), (0.2, 0.3, 0.4), 0.8)]},
            {"frame": 2, "joints": [joint((4, 1, 0), (0.2, 0.25, 0.4), 0.8)]},
        ],
    )
    path = folder / "performance.json"
    record = {"version": 1, "revision": 47, "frames": 3, "head": 1, "origin": ORIGIN,
              "items": [carried, item, prop, transferred]}
    item["bones"][0]["parent"] = 2
    path.write_text(json.dumps(record))
    before = len(scene.objects)
    try:
        transfer["import_performance"](scene, path)
    except ValueError as error:
        assert "Cyclic bone parents" in str(error), error
    else:
        raise AssertionError("Cyclic hierarchy should be rejected")
    assert len(scene.objects) == before
    item["bones"][0]["parent"] = 1
    path.write_text(json.dumps(record))
    transfer["import_performance"](scene, path)
    bpy.ops.wm.save_as_mainfile(filepath=str(output_take), copy=True)
    bpy.ops.wm.open_mainfile(filepath=str(output_take), load_ui=False, use_scripts=False)
    scene = bpy.context.scene
    transfer["verify_performance"](scene, path)
    assert scene.camera["geonexis_camera_id"] == "12"
    assert scene.collection.children["Animatic Studio Background"].children[ZONE].hide_viewport
    assert any(obj.type == "LIGHT" for obj in scene.objects)
    assert hashlib.sha256(input_take.read_bytes()).digest() == digest

    actor = scene.collection.children["Animatic Studio · Acteurs"].objects["Actor fixture"]
    prop = scene.collection.children["Animatic Studio · Décors"].objects["Prop fixture"]
    assert prop.animation_data is None
    attached = scene.collection.children["Animatic Studio · Décors"].objects["Attached fixture"]
    assert attached.parent == actor and attached.parent_bone == "hand"
    animated_prop = scene.collection.children["Animatic Studio · Décors"].objects["Transfer fixture"]
    assert animated_prop.parent is None and animated_prop.animation_data.action is not None
    actor_mesh = next(child for child in actor.children if child.type == "MESH")
    prop_mesh = prop.children[0]
    assert actor_mesh.data.materials[0] == prop_mesh.data.materials[0]
    scene.frame_set(2)
    graph = bpy.context.evaluated_depsgraph_get()
    mesh = actor_mesh.evaluated_get(graph)
    cube = item["cubes"][0]
    first_corner = Vector(tuple(a - b / 2 for a, b in zip(cube["center"], cube["size"])))
    held = item["samples"][1]["joints"][2]
    axes = Matrix(held["axes"]).transposed()
    pivot_position = Vector(tuple(a - b for a, b in zip(held["p"], ORIGIN)))
    point = pivot_position + axes @ (first_corner - Vector(bones[2]["pivot"]))
    expected = Vector((point.x, -point.z, point.y))
    got = mesh.matrix_world @ mesh.data.vertices[0].co
    assert (got - expected).length < 0.0002, (got, expected)

    before = attached.evaluated_get(graph).matrix_world.translation.copy()
    actor.location.x += 1
    bpy.context.view_layer.update()
    after = attached.evaluated_get(graph).matrix_world.translation
    assert (after - before - Vector((1, 0, 0))).length < 0.0002
    # Reopen verification must detect a saved performance with no action.
    actor.animation_data_clear()
    try:
        transfer["verify_performance"](scene, path)
    except ValueError as error:
        assert "Performance action did not survive" in str(error), error
    else:
        raise AssertionError("Missing action should be rejected")

if __name__ == "__main__":
    (ROOT / "target").mkdir(exist_ok=True)
    with TemporaryDirectory(prefix="stage-performance-", dir=ROOT / "target") as folder:
        run(Path(folder))
    print(f"GX_PERFORMANCE_VERIFIED Blender {bpy.app.version_string}", flush=True)
