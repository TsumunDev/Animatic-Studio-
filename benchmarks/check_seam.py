"""Verify the world-space coordinates of interior landmarks in the overlap."""
import sys
import bpy


def landmarks(path):
    bpy.ops.wm.open_mainfile(filepath=path, load_ui=False, use_scripts=False)
    assert list(bpy.context.scene["geonexis_world_origin_xyz"]) == [-32, 3, 7]
    points = set()
    for obj in bpy.context.scene.objects:
        if obj.type != "MESH":
            continue
        matrix = obj.matrix_world
        for vertex in obj.data.vertices:
            x, y, z = matrix @ vertex.co
            # Minecraft X = -16..-1, Z = 0..127. Ignore exposed crop faces.
            if 17 < x < 31 and -119 < y < 6 and z > 0:
                points.add((round(x, 4), round(y, 4), round(z, 4)))
    return points


left, right = map(landmarks, sys.argv[sys.argv.index("--") + 1:])
common = left & right
assert len(common) >= 16, (len(left), len(right), len(common))
print("GX_SHARED_LANDMARKS", len(common), min(common), max(common))
