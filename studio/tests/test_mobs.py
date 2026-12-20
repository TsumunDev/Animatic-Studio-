"""Exercise selected saved mobs and their cyclic motion without Blender."""
from collections import Counter
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/"studio"))
import mob_motion
from mob_shapes import SPECIES, shape


class SavedMobs(unittest.TestCase):
    @unittest.skipUnless(os.getenv("GEONEXIS_BIN"), "requires the Rust engine")
    def test_inventory_and_crops(self):
        with tempfile.TemporaryDirectory() as work:
            world = Path(work)/"dimension"
            subprocess.run([sys.executable, "-B", ROOT/"fixtures/generate_mobs.py", world],
                           check=True, capture_output=True, timeout=30)

            def read(types, y0=0, y1=5, models=True):
                cmd = [os.environ["GEONEXIS_BIN"], "entities", world, "-7", str(y0), "-5",
                       "6", str(y1), "4", types]
                if models:
                    cmd.append("--models")
                raw = subprocess.check_output(cmd, timeout=30)
                self.assertNotIn(b"PRIVATE_TEST_LABEL", raw)
                return json.loads(raw)

            all_types = ",".join(SPECIES)
            full = read(all_types)
            self.assertEqual(full, read(all_types))
            self.assertEqual(len(full), 22)
            self.assertEqual({row["id"][10:] for row in full}, set(SPECIES))
            self.assertEqual(read("sheep", 2), [])
            self.assertEqual(len(read(all_types, 2)), 6)
            self.assertEqual(len(read(all_types, 1, 1)), 16)
            for row in read("cow,skeleton", models=False):
                self.assertNotIn("model", row)
            sheep = [row["model"]["mob"] for row in read("sheep")]
            self.assertEqual(Counter(m["color"] for m in sheep), {0:2, 3:1, 14:1})
            self.assertEqual(sum(m["sheared"] for m in sheep), 1)
            self.assertEqual(sum(m["baby"] for m in sheep), 1)
            self.assertEqual(read("skeleton")[0]["items"]["mainhand"], "minecraft:bow")
            self.assertEqual({r["model"]["mob"]["variant"] for r in read("cow")},
                             {"minecraft:cold", "minecraft:temperate", "minecraft:warm"})

    def test_pose_channels(self):
        for kind in SPECIES:
            for baby in (True, False):
                joints = shape(kind, baby=baby)
                for mode in ("walk", "idle"):
                    with self.subTest(kind=kind, baby=baby, mode=mode):
                        channels = list(mob_motion.angles(kind, joints.keys(), mode, .3))
                        self.assertTrue(all(b in joints and 0 <= i < 3 for b,i,_ in channels))
                        self.assertEqual(len(channels), len({(b,i) for b,i,_ in channels}))
                        self.assertLessEqual(len(channels), 18 if kind == "spider" else 7)
                        self.assertEqual(any(b.endswith("_leg") for b,_,_ in channels), mode == "walk")
        self.assertEqual(mob_motion.samples((8,10,120)), [8,9,10])
        self.assertEqual(mob_motion.samples((1,49,24)), list(range(1,50,2)))
