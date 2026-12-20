"""Check the same animated Java selection reopened with two different sector sizes."""
import bpy
import hashlib
import json
import numpy as np
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "studio"))
from compact_effects import sequence


def check_sequence():
    options = dict(fps=30, first=10, speed=200, phase=2)
    transform = (0.5, 0.5, 0.0, 0.5)
    meta = dict(animation=dict(frametime=2, frames=[2, {"index": 1, "time": 3}, 0]))
    keys, end = sequence(meta, transform, options)
    assert [time for time, _ in keys] == [7, 13, 22] and end == 28
    assert keys[0][1] == (0.0, -0.5, 0.0) and keys[1][1] == (0.5, 0.0, 0.0)
    for invalid in [[4], [False], [{"index": 0, "time": -1}], [0]*4097]:
        try:
            sequence(dict(animation=dict(frames=invalid)), transform, options)
        except ValueError:
            continue
        raise AssertionError("Invalid frame list accepted")


def inspect(path):
    bpy.ops.wm.open_mainfile(filepath=path, load_ui=False, use_scripts=False)
    scene = bpy.context.scene
    assert (scene.render.fps, scene.frame_start, scene.frame_end) == (30, 1, 180)
    animated = {}
    for mat in bpy.data.materials:
        tree = mat.node_tree
        resource = mat.get("geonexis_texture_id")
        if not tree or not resource:
            continue
        if not tree.animation_data or not tree.animation_data.action:
            continue
        assert len(mat.name) <= 32
        assert any(n.type == 'MATH' and n.operation == 'LESS_THAN' for n in tree.nodes)
        offset = next(n.inputs[1] for n in tree.nodes if n.type == 'VECT_MATH')
        def read(frame):
            scene.frame_set(frame)
            return tuple(offset.default_value)
        samples = [read(frame) for frame in (1, 24, 48, 1)]
        assert samples[0] == samples[-1]
        if len(set(samples)) > 1:
            animated[resource] = samples
    print("GX_ANIMATED", sorted(animated), flush=True)
    assert animated
    colors = set()
    rows = []
    slopes = 0
    water = 0
    for obj in scene.objects:
        if obj.type != 'MESH':
            continue
        mesh = obj.data
        layer = mesh.color_attributes.get("gx_biome")
        if not layer:
            continue
        count = len(mesh.loops)
        color = np.empty((count, 4), dtype=np.float32)
        layer.data.foreach_get("color_srgb", color.ravel())
        rgb = np.rint(color[:, :3]*255).astype(np.uint8)
        colors.update(map(tuple, np.unique(rgb, axis=0).tolist()))
        for face in mesh.polygons:
            mat = mesh.materials[face.material_index]
            resource = mat.get("geonexis_texture_id", mat.name)
            points = [obj.matrix_world @ mesh.vertices[i].co for i in face.vertices]
            if "block/water_" in resource:
                water += 1
                if abs(face.normal.z) > .1 and max(v.z for v in points)-min(v.z for v in points) > 1e-4:
                    slopes += 1
            rows.append((resource, tuple((tuple(round(x*10000) for x in v), bytes(rgb[i]))
                                         for v, i in zip(points,face.loop_indices))))
    digest = hashlib.sha256()
    for row in sorted(rows):
        digest.update(repr(row).encode())
    result = dict(animated=len(animated), colors=len(colors), water=water, slopes=slopes,
                  faces=len(rows), corners_sha256=digest.hexdigest())
    print("GX_APPEARANCE", json.dumps(result), flush=True)
    assert len(colors) > 1 and water > 0 and slopes > 0
    return result, animated


check_sequence()
a, b = sys.argv[sys.argv.index("--")+1:]
assert inspect(a) == inspect(b)
