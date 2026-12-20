"""Verify exact X/Z crops through the compact engine and a reopened Blender scene."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


STUDIO = Path(__file__).resolve().parents[1]
BLENDER = os.getenv("GEONEXIS_BLENDER")
ENGINE = os.getenv("GEONEXIS_BIN")
CLIENT = os.getenv("GEONEXIS_TEST_CLIENT_JAR")


@unittest.skipUnless(BLENDER and ENGINE and CLIENT, "requires Blender, the engine and a Minecraft client JAR")
class CompactCropTests(unittest.TestCase):
    def test_crops_through_chunks_and_preserves_cut_faces(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            world, scene = root / "world", root / "cut.blend"
            subprocess.run([sys.executable, str(STUDIO.parent / "fixtures/generate_demo.py"),
                            str(world)], check=True, timeout=30)
            blender = [BLENDER, "-b", "--factory-startup", "--disable-autoexec",
                       "--offline-mode", "--python-exit-code", "1"]
            command = [*blender, "--python", str(STUDIO / "blender_compact.py"), "--",
                       str(world), str(scene), "-1", "-1", "0", "0", "--side", "1",
                       "--geonexis", ENGINE, "--assets", CLIENT, "--y-range=1,1"]
            # A narrower block envelope and reversed bounds within the same
            # chunk must both fail before Blender can publish anything.
            for crop in [("0", "-1", "1", "2"), ("-1", "-1", "-2", "2")]:
                failed = subprocess.run([*command, "--xz-range", *crop], capture_output=True,
                                        text=True, errors="replace", timeout=60)
                self.assertNotEqual(failed.returncode, 0, failed.stdout)
                self.assertIn("X/Z en blocs", failed.stderr + failed.stdout)
                self.assertFalse(scene.exists())
                self.assertFalse(list(root.glob(".gx-*")))

            made = subprocess.run([*command, "--xz-range", "-2", "-1", "1", "2"],
                                  capture_output=True, text=True, errors="replace", timeout=120)
            self.assertEqual(made.returncode, 0, made.stdout + made.stderr)
            report = next(json.loads(line.split(" ", 1)[1]) for line in made.stdout.splitlines()
                          if line.startswith("GEONEXIS_COMPACT "))
            self.assertEqual(report["bounds_blocks_xz"], [-2, -1, 1, 2])
            self.assertEqual(report["origin_xz"], [-16, -16])
            self.assertEqual(report["unmerged"], 48)

            # The solid 4x4 slab crosses both seams, with terrain outside the
            # crop. Inspect evaluated geometry including any realized instances.
            check = """
import bpy
import runpy
from collections import Counter

scene = bpy.context.scene
footprint = runpy.run_path(NAVIGATION)["view_footprint"]
assert footprint(scene) == (16, -17, 4, 4)
legacy = dict(geonexis_bounds_chunks=[-1, -1, 0, 0], geonexis_world_origin_xyz=[-16, 0, -16])
assert footprint(legacy) == (16, -16, 32, 32)
legacy["geonexis_bounds_blocks_xz"] = [0, 0, 1, 1]
assert footprint(legacy) == (16, -16, 32, 32)
assert list(scene["geonexis_bounds_blocks_xz"]) == [-2, -1, 1, 2]
assert list(scene["geonexis_bounds_chunks"]) == [-1, -1, 0, 0]
assert list(scene["geonexis_world_origin_xyz"]) == [-16, 0, -16]
low, high = (14, -19, 1), (18, -15, 2)
depsgraph = bpy.context.evaluated_depsgraph_get()
surfaces = Counter()
for source in scene.objects:
    if source.type != "MESH":
        continue
    obj = source.evaluated_get(depsgraph)
    mesh = obj.to_mesh()
    vertices = [obj.matrix_world @ v.co for v in mesh.vertices]
    assert all(all(low[i] <= v[i] <= high[i] for i in range(3)) for v in vertices)
    for face in mesh.polygons:
        axis = max(range(3), key=lambda i: abs(face.normal[i]))
        edge = high[axis] if face.normal[axis] > 0 else low[axis]
        assert all(vertices[j][axis] == edge for j in face.vertices), (axis, edge)
        surfaces[axis, edge] += face.area
    obj.to_mesh_clear()
assert surfaces == {(0, 14): 4, (0, 18): 4, (1, -19): 4, (1, -15): 4,
                    (2, 1): 16, (2, 2): 16}, surfaces
print("GEONEXIS_COMPACT_CROP_REOPEN_OK")
"""
            check = "NAVIGATION = " + repr(str(STUDIO / "blender_navigation.py")) + "\n" + check
            reopened = subprocess.run([*blender, str(scene), "--python-expr", check],
                                      capture_output=True, text=True, errors="replace", timeout=60)
            self.assertEqual(reopened.returncode, 0, reopened.stdout + reopened.stderr)
            self.assertIn("GEONEXIS_COMPACT_CROP_REOPEN_OK", reopened.stdout)
