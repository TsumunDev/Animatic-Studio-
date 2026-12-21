"""Check type/volume filters, native coordinates and non-rendering anchors."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]
ENGINE = os.getenv("GEONEXIS_BIN")
CLIENT = os.getenv("GEONEXIS_TEST_CLIENT_JAR")
BLENDER = os.getenv("GEONEXIS_BLENDER")
CHECK = """
import bpy
from mathutils import Vector
scene = bpy.context.scene
assert scene["geonexis_entity_anchors"] == 2
a, b = sorted(scene.collection.children["Animatic Studio Entities"].objects, key=lambda o:o.name)
assert a["gx_entity_id"] == "minecraft:armor_stand"
assert b["gx_entity_id"] == "minecraft:item_frame"
assert a["gx_equipment_head"] == "minecraft:iron_helmet"
assert a["gx_equipment_mainhand"] == "minecraft:stick"
assert b["gx_equipment_item"] == "minecraft:apple"
assert tuple(a["gx_pose_left_arm"]) == (15, -20.5, 85)
assert b["gx_frame_eighth_turns"] == 3
assert tuple(a.location) == (-0.25, 0.5, -7.5)
assert tuple(b.location) == (2.75, -2.5, -8)
for ob, expected in ((a,(-1,0,0)), (b,(0,-0.8660254,-0.5))):
    assert ob.type == "EMPTY" and ob.hide_render and ob.animation_data is None
    assert (ob.matrix_world.to_3x3() @ Vector((0,0,1)) - Vector(expected)).length < 0.00001
assert not bpy.data.actions and not bpy.data.texts
"""


@unittest.skipUnless(ENGINE, "requires the Rust engine")
class EntityTests(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.world = self.root / "world"
        subprocess.run([sys.executable, "-B", ROOT/"fixtures/generate_entities.py", self.world],
                       check=True, timeout=30, capture_output=True)

    def test_inventory(self):
        cmd = [ENGINE, "entities", self.world, "-2", "1", "-1", "1", "1", "2"]
        types = "armor_stand,item_frame"
        raw = subprocess.check_output([*cmd, types], timeout=30)
        self.assertEqual(raw, subprocess.check_output([*cmd, types], timeout=30))
        self.assertNotIn(b"PRIVATE", raw)
        self.assertEqual([r["id"] for r in json.loads(raw)],
                         ["minecraft:armor_stand", "minecraft:item_frame"])
        visuals = json.loads(subprocess.check_output([*cmd, "painting,block_display"], timeout=30))
        self.assertEqual([r["visual"] for r in visuals], ["minecraft:kebab", "minecraft:stone"])
        for invalid in ("", "player", "item,item", "item;painting"):
            result = subprocess.run([*cmd, invalid], capture_output=True, timeout=30)
            self.assertNotEqual(result.returncode, 0)
            self.assertFalse(result.stdout)
        cmd[7] = "10"
        broad = subprocess.check_output([*cmd, "armor_stand,item,text_display"], timeout=30)
        self.assertNotIn(b"PRIVATE", broad)
        self.assertEqual(json.loads(broad)[1]["items"]["head"], "minecraft:golden_helmet")
        dimension = self.world / "dimensions" / "geonexis" / "sky"
        self.assertEqual(subprocess.check_output([*cmd[:2], dimension, *cmd[3:], types], timeout=30), b"[]")

    @unittest.skipUnless(BLENDER and CLIENT, "requires Blender and client")
    def test_reopened_scene_and_fail_closed(self):
        scene = self.root / "out.blend"
        blender = [BLENDER, "-b", "--factory-startup", "--disable-autoexec",
                   "--offline-mode", "--python-exit-code", "1"]
        bridge = Path(os.getenv("GX_PIPELINE", ROOT/"studio/pipeline.py")).with_name("blender_compact.py")
        cmd = [*blender, "--python", bridge, "--", self.world, scene, "-1", "-1", "0", "0",
               "--geonexis", ENGINE, "--assets", CLIENT, "--origin", "-1", "9", "0",
               "--xz-range", "-2", "-1", "1", "2", "--y-range=1,1"]
        opted = [*cmd, "--entity-types", "armor_stand,item_frame"]
        def run(*args, success=True):
            p = subprocess.run(args, timeout=120, capture_output=True, text=True, errors="replace")
            self.assertEqual(p.returncode == 0, success, p.stdout + p.stderr)
            return p.stdout
        out = run(*opted)
        report = next(json.loads(l.split(" ", 1)[1]) for l in out.splitlines() if l.startswith("GEONEXIS_COMPACT "))
        self.assertEqual((report["entity_anchors"], report["unmerged"]), (2, 48))
        run(*blender, scene, "--python-expr", CHECK)
        scene.unlink()
        # A visible model alone never opts into animation or other types.
        visible = [*cmd, "--entity-types", "armor_stand", "--entity-models"]
        run(*visible, "--motion", "item", "--timeline", "1", "97", "24", success=False)
        self.assertFalse(scene.exists())
        run(*visible)
        run(*blender, scene, "--python-expr", """
import bpy
group = bpy.data.collections["Animatic Studio Entities"]
assert bpy.context.scene["geonexis_entity_models"] == 1
assert [o["gx_entity_id"] for o in group.objects if "gx_entity_id" in o] == ["minecraft:armor_stand"]
assert any(o.get("gx_entity_item_id") == "minecraft:iron_helmet" for o in group.objects)
assert not bpy.data.actions and not bpy.data.texts
assert all(not o.animation_data for o in group.objects)
""")
        scene.unlink()
        damaged = self.world / "dimensions/minecraft/overworld/entities/r.0.0.mca"
        damaged.write_bytes(b"short")
        run(*opted, success=False)
        self.assertFalse(scene.exists())
        run(*cmd)
        run(*blender, scene, "--python-expr",
            'import bpy; assert "geonexis_entity_anchors" not in bpy.context.scene and "Animatic Studio Entities" not in bpy.data.collections')
