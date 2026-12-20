"""Reopen the real compact mesh and check water positions, UVs and vertex colours."""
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
import bpy, math
from collections import defaultdict
tops = defaultdict(float)
seam = defaultdict(set)
for obj in bpy.context.scene.objects:
    if obj.type != "MESH":
        continue
    mesh = obj.data
    for face in mesh.polygons:
        mat = mesh.materials[face.material_index]
        if not mat.get("geonexis_texture_id", "").startswith("minecraft:block/water_"):
            continue
        vertices = [obj.matrix_world @ mesh.vertices[j].co for j in face.vertices]
        assert face.area > 0
        for i in face.loop_indices:
            assert all(math.isfinite(f) and 0 <= f <= 1 for f in mesh.uv_layers.active.uv[i].vector)
        if vertices[0].y > 0:
            x, = [k for k in (-5, -3, 1, 3) if all(k <= v.x <= k+1 for v in vertices)]
            assert all((3 <= v.z <= 3.5 if x == 3 else 3.5 <= v.z <= 4) for v in vertices), (x, vertices)
            if abs(face.normal.z) > 0.1:
                # Project the four corners onto the horizontal plane.
                area = abs(sum(a.x*b.y-b.x*a.y for a,b in zip(vertices,vertices[1:]+vertices[:1]))) / 2
                tops[x] += area
                if x in (-5,3):
                    assert max(v.x for v in vertices) <= x+0.5
                if x == -3:
                    assert min(v.y for v in vertices) == 2 and max(v.x for v in vertices) <= x+0.5
                if x == 1:
                    assert not (min(v.x for v in vertices) >= 1.5 and max(v.y for v in vertices) <= 2.5)
        elif face.normal.z > 0.1:
            for v, i in zip(vertices,face.loop_indices):
                if v.x == 0:
                    rgb = tuple(round(c*255) for c in mesh.color_attributes["gx_biome"].data[i].color_srgb[:3])
                    seam[v.y].add((round(v.z,5), rgb, obj.name))
assert dict(tops) == {-5:0.5, -3:0.25, 1:0.75, 3:0.5}, tops
assert set(seam) == {-3,-4}, seam
for points in seam.values():
    assert len({name for h,c,name in points}) == 2 and len({(h,c) for h,c,name in points}) == 1, points
    h, rgb, _ = next(iter(points))
    assert 3 < h < 4 and rgb != (255,255,255), points
    if custom:
        assert rgb == (70, 90, 110), points
print("GEONEXIS_SHORE_OK")
"""


@unittest.skipUnless(BLENDER and ENGINE and CLIENT, "requires Blender, the engine and a client JAR")
class CompactWaterTests(unittest.TestCase):
    def test_waterlogged_stairs_and_shared_biome_seam(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            world = root / "world"
            subprocess.run([sys.executable, "-B", str(STUDIO.parent / "fixtures/generate_water.py"),
                            str(world)], check=True, timeout=30)
            pack = root / "pack"
            data = pack / "data/minecraft/worldgen/biome"
            data.mkdir(parents=True)
            for name, color in [("river", "#1e3246"), ("swamp", "#5a6e82")]:
                (data / (name+".json")).write_text(json.dumps({"effects":{"water_color":color}}))
            blender = [BLENDER, "-b", "--factory-startup", "--disable-autoexec",
                       "--offline-mode", "--python-exit-code", "1"]
            options = json.dumps(dict(fluids=True, biomes=True, radius=1, smooth=True))
            for custom in [False, True]:
                scene = root / f"shore-{custom}.blend"
                command = [*blender, "--python", str(STUDIO / "blender_compact.py"), "--",
                           str(world), str(scene), "-1", "-1", "0", "0", "--side", "1",
                           "--origin", "0", "0", "0", "--geonexis", ENGINE, "--assets", CLIENT,
                           "--appearance", options]
                if custom:
                    command.extend(["--pack", str(pack)])
                made = subprocess.run(command, capture_output=True, text=True, errors="replace", timeout=90)
                self.assertEqual(made.returncode, 0, made.stdout + made.stderr)
                check = f"custom={custom}\n" + CHECK
                read = subprocess.run([*blender, str(scene), "--python-expr", check],
                                      capture_output=True, text=True, errors="replace", timeout=60)
                self.assertEqual(read.returncode, 0, read.stdout + read.stderr)
                self.assertIn("GEONEXIS_SHORE_OK", read.stdout)
