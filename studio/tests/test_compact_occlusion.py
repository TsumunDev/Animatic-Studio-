"""Reopen evaluated Blender geometry on both sides of the X=0 sector seam."""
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

CHECK = """
import bpy
from collections import Counter

deps = bpy.context.evaluated_depsgraph_get()
cuts = Counter()
floors = Counter()
individual = Counter()
for src in bpy.context.scene.objects:
    if src.type != "MESH":
        continue
    obj = src.evaluated_get(deps)
    mesh = obj.to_mesh()
    if "geonexis_block_id" in src:
        individual[src["geonexis_block_id"], len(mesh.polygons)] += 1
    vertices = [obj.matrix_world @ v.co for v in mesh.vertices]
    for poly in mesh.polygons:
        points = [vertices[j] for j in poly.vertices]
        x, y, h = zip(*points)
        if min(x) == max(x) == 0 and min(y) < 0 and min(h) == 3:
            cuts[-max(y), int(poly.normal.x)] += round(poly.area, 5)
        # Sample the floor on both sides of each tunnel, including merged quads.
        if min(h) == max(h) == 2 and poly.normal.z > 0:
            for z in (-4, -8):
                for block in (-1, 0):
                    if min(x) < block+0.5 < max(x) and min(y) < -z-0.5 < max(y):
                        floors[block,z] += 1
        if min(h) == max(h) == 4 and min(x) == -1 and max(y) == -7:
            cuts["slab"] += 1
    obj.to_mesh_clear()
print("PROBE", cuts, floors, individual)
def pair(z):
    return cuts[z,1], cuts[z,-1]
if case == "individual":
    assert individual == {("minecraft:glass", 6): 4, ("minecraft:water", 6): 2}, individual
    assert pair(1) == (1,1) and pair(3) == (1,0) and pair(5) == (1,1)
elif case == "internal":
    assert pair(1) == pair(13) == (1,1) and cuts["slab"] == 2
else:
    assert pair(1) == (0,0) and pair(3) == pair(5) == (1,1)
    assert pair(7) == (1,0) and cuts["slab"] == 0
    assert pair(9) == (1,0) and pair(11) == (0,0)
    assert pair(13) == ((1,0) if case == "cut" else (0,0))
    for x in (-1,0):
        assert floors[x,-8] == 1
        assert floors[x,-4] == int(case == "cut")
print("OCCLUSION_OK")
"""


@unittest.skipUnless(BLENDER and ENGINE and CLIENT, "requires Blender, the engine and a client JAR")
class OcclusionTests(unittest.TestCase):
    def test_sector_seam(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            world = root / "world"
            subprocess.run([sys.executable, "-B", str(STUDIO.parent / "fixtures/generate_occlusion.py"),
                            str(world)], check=True, timeout=30)
            blender = [BLENDER, "-b", "--factory-startup", "--disable-autoexec",
                       "--offline-mode", "--python-exit-code", "1"]
            for case, rules in [
                ("hide", "hide"), ("fill", "fill;hide"),
                ("cut", "hide;box:0,3,-4,0,3,-4;box:0,3,13,0,3,13;air"),
                ("individual", "groups:glass,leaves;except:glass,oak_leaves;split:water,glass"),
                ("internal", "keep_faces"),
            ]:
                with self.subTest(case=case):
                    scene = root / (case + ".blend")
                    command = [*blender, "--python", str(STUDIO / "blender_compact.py"), "--",
                               str(world), str(scene), "-1", "-1", "0", "0", "--side", "1",
                               "--origin", "0", "0", "0", "--geonexis", ENGINE, "--assets", CLIENT,
                               "--appearance", json.dumps(dict(fluids=True)), "--rules", rules]
                    made = subprocess.run(command, capture_output=True, text=True, errors="replace", timeout=120)
                    self.assertEqual(made.returncode, 0, made.stdout + made.stderr)
                    check = "case = " + repr(case) + "\n" + CHECK
                    result = subprocess.run([*blender, str(scene), "--python-expr", check],
                                            capture_output=True, text=True, errors="replace", timeout=60)
                    self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                    self.assertIn("OCCLUSION_OK", result.stdout)
