"""Reopen the aligned 26.3 shore batch from real_aligned_regions in Blender."""
from pathlib import Path
import sys

import bpy
from mathutils.bvhtree import BVHTree


def inspect(path, bounds, y_range, side):
    bpy.ops.wm.open_mainfile(filepath=str(path), load_ui=False, use_scripts=False)
    scene = bpy.context.scene
    assert tuple(scene["geonexis_bounds_blocks_xz"]) == bounds
    assert tuple(scene["geonexis_y_range"]) == y_range
    assert scene["geonexis_sector_chunks"] == side
    assert tuple(scene["geonexis_world_origin_xyz"]) == (2191, 100, -512)
    deps = bpy.context.evaluated_depsgraph_get()
    peaks = {}
    for source in scene.objects:
        if source.type != "MESH":
            continue
        obj = source.evaluated_get(deps)
        mesh = obj.to_mesh()
        try:
            if not mesh.polygons:
                continue
            vertices = [obj.matrix_world @ vertex.co for vertex in mesh.vertices]
            tree = BVHTree.FromPolygons(vertices, [tuple(p.vertices) for p in mesh.polygons])
            # Use the same Blender coordinates, without compensating for either crop.
            for x in range(-3, 3):
                for y in range(-3, 3):
                    hit, _, _, _ = tree.ray_cast((x + 0.5, y + 0.5, 230), (0, 0, -1), 400)
                    if hit is not None:
                        peaks[x, y] = max(peaks.get((x, y), -170), hit.z)
        finally:
            obj.to_mesh_clear()
    assert len(peaks) == 36, peaks
    return peaks


folder = Path(sys.argv[sys.argv.index("--") + 1])
def region(number):
    current = folder / f"Animatic Studio - {number:03d}.blend"
    return current if current.is_file() else folder / f"Geonexis-{number:03d}.blend"


left = inspect(region(1), (2160, -544, 2193, -510), (-64, 319), 2)
right = inspect(region(2), (2188, -515, 2223, -481), (-32, 240), 1)
error = max(abs(left[k] - right[k]) for k in left)
print("GX_ALIGNED", len(left), "columns, maximum vertical difference", error)
assert error < 0.0001, (left, right)
