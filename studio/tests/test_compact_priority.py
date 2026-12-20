"""Verify pack order against embedded bytes in reopened compact files."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import zipfile

if __package__:
    from .test_map_palette import png
else:
    from test_map_palette import png

STUDIO = Path(__file__).resolve().parents[1]
BLENDER = os.getenv("GEONEXIS_BLENDER")
ENGINE = os.getenv("GEONEXIS_BIN")
CLIENT = os.getenv("GEONEXIS_TEST_CLIENT_JAR")

CHECK = """
import bpy, hashlib
images = {node.image for obj in bpy.context.scene.objects if obj.type == "MESH"
          for mat in obj.data.materials if mat for node in mat.node_tree.nodes
          if node.type == "TEX_IMAGE" and node.image and
          node.image.get("geonexis_texture_id") == "minecraft:block/stone"}
image, = images
assert hashlib.sha256(image.packed_file.data).hexdigest() == expected
assert image["geonexis_pack_rank"] == 1
assert list(image["geonexis_shadowed_packs"]) == [2]
assert bpy.context.scene["geonexis_texture_conflicts"] == 1
scene = bpy.context.scene
assert (scene.frame_start, scene.frame_end) == (1, 2)
for mat in bpy.data.materials:
    if mat.get("geonexis_texture_id") != "minecraft:block/stone" or not mat.users:
        continue
    tree = mat.node_tree
    assert tree.nodes["Principled BSDF"].inputs["Alpha"].links[0].from_node.operation == "LESS_THAN"
    if animated:
        offset = next(n.inputs[1] for n in tree.nodes if n.type == "VECT_MATH")
        for frame, y in [(1, 0), (2, 0.5), (1, 0)]:
            scene.frame_set(frame)
            assert tuple(offset.default_value) == (0, y, 0), tuple(offset.default_value)
    else:
        assert not tree.animation_data
print("PRIORITY_OK")
"""


@unittest.skipUnless(BLENDER and ENGINE and CLIENT, "requires Blender, the engine and a client JAR")
class PriorityTests(unittest.TestCase):
    def test_reverse_directory_and_archive(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            world = root / "world"
            subprocess.run([sys.executable, "-B", str(STUDIO.parent / "fixtures/generate_demo.py"),
                            str(world)], check=True, timeout=30)
            folder, archive = root / "folder", root / "archive.zip"
            entry = "assets/minecraft/textures/block/stone.png"
            (folder / entry).parent.mkdir(parents=True)
            red = png(1, 2, 8, 2, bytes([0,250,5,0, 0,240,10,5]))
            blue = png(1, 2, 8, 2, bytes([0,10,0,245, 0,5,0,250]))
            (folder / entry).write_bytes(red)
            with zipfile.ZipFile(archive, "w") as out:
                out.writestr(entry, blue)
                out.writestr(entry + ".mcmeta", json.dumps({"animation":{"frames":[1,0]}}))
            blender = [BLENDER, "-b", "--factory-startup", "--disable-autoexec",
                       "--offline-mode", "--python-exit-code", "1"]
            for low, high, data in [(folder, archive, blue), (archive, folder, red)]:
                scene = root / (high.name + ".blend")
                command = [*blender, "--python", str(STUDIO / "blender_compact.py"), "--",
                           str(world), str(scene), "-1", "-1", "0", "0", "--side", "1",
                           "--geonexis", ENGINE, "--assets", CLIENT, "--y-range=1,1",
                           "--pack", str(low), "--pack", str(high), "--appearance",
                           json.dumps(dict(animate=True, first=1, last=2, fps=20, alpha_cutoff=20))]
                made = subprocess.run(command, capture_output=True, text=True, errors="replace", timeout=120)
                self.assertEqual(made.returncode, 0, made.stdout + made.stderr)
                report = next(json.loads(line.split(" ", 1)[1]) for line in made.stdout.splitlines()
                              if line.startswith("GEONEXIS_COMPACT "))
                self.assertEqual(report["texture_conflicts"], 1)
                self.assertEqual(report["texture_examples"], [
                    {"texture":"minecraft:block/stone", "winner":1, "shadowed":[2]}])
                check = f"animated = {high == archive}\nexpected = '{hashlib.sha256(data).hexdigest()}'\n" + CHECK
                result = subprocess.run([*blender, str(scene), "--python-expr", check],
                                        capture_output=True, text=True, errors="replace", timeout=60)
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertIn("PRIORITY_OK", result.stdout)
