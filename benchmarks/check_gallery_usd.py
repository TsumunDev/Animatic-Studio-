"""Compare every workshop vertex across the Blender to USD round trip."""
from pathlib import Path
import sys
import bpy
import numpy as np


def samples():
    scene = bpy.context.scene
    result = []
    for frame in (1, 14, 31, 58, 97):
        scene.frame_set(frame)
        graph = bpy.context.evaluated_depsgraph_get()
        points = []
        for obj in scene.objects:
            if obj.type != "MESH":
                continue
            evaluated = obj.evaluated_get(graph)
            matrix = np.array(evaluated.matrix_world, dtype=np.float64)
            for vertex in evaluated.data.vertices:
                points.append(matrix[:3,:3] @ vertex.co + matrix[:3,3])
        result.append(np.array(points))
    return result


source = samples()
assert all(0 < len(frame) < 10000 for frame in source)
path = Path(sys.argv[sys.argv.index("--")+1])
bpy.ops.wm.read_factory_settings(use_empty=True)
status = bpy.ops.wm.usd_import(filepath=str(path), set_frame_range=True, import_visible_only=False,
                              import_textures_mode="IMPORT_PACK", create_world_material=False)
assert "FINISHED" in status
target = samples()
# The importer can split or reorder vertices. Check nearest positions in
# both directions without allocating an all-pairs distance matrix.
from mathutils.kdtree import KDTree


def max_distance(a, b):
    tree = KDTree(len(b))
    for i, point in enumerate(b):
        tree.insert(point, i)
    tree.balance()
    return max(tree.find(point)[2] for point in a)


errors = [max(max_distance(a,b), max_distance(b,a)) for a,b in zip(source,target)]
print("GX_GALLERY_USD", len(source[0]), len(target[0]), errors, flush=True)
assert max(errors) < 0.0001, errors
