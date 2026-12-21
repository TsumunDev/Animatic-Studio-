"""Read-only fence checks. Set GX_STAGE_CLIENT to a local 26.3 client JAR."""
import json
import os
from pathlib import Path
import sys
import unittest
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from stage_textures import AssetPack, fence


class FenceTests(unittest.TestCase):
    def test_bad_keys_are_rejected_before_resource_access(self):
        for key in ["minecraft:oak_fence/1", "minecraft:oak_fence/2100",
                    "minecraft:oak_fence_gate/0100", "custom:oak_fence/0000"]:
            self.assertIsNone(fence(None, key))

    @unittest.skipUnless(os.getenv("GX_STAGE_CLIENT"), "local Java client not configured")
    def test_java_26_3_rails_and_caps(self):
        path = Path(os.environ["GX_STAGE_CLIENT"])
        with zipfile.ZipFile(path) as archive:
            self.assertEqual(json.loads(archive.read("version.json"))["id"], "26.3")
        with AssetPack([path]) as pack:
            for material in ("oak", "pale_oak", "bamboo", "nether_brick", "crimson", "warped"):
                for mask in range(16):
                    key = f"minecraft:{material}_fence/{mask:04b}"
                    with self.subTest(key=key):
                        result = fence(pack, key)
                        self.assertIsNotNone(result)
                        self.assertEqual(len(result["parts"]), mask.bit_count())
                        faces = result["faces"]
                        self.assertEqual(len(faces), 6 + 10 * mask.bit_count())
                        self.assertEqual(sum(f["cull"] for f in faces), 2 + 2 * mask.bit_count())
                        for bit, side in zip(f"{mask:04b}", (4, 1, 5, 0)):
                            caps = [f for f in faces if f["cull"] and f["side"] == side]
                            self.assertEqual(len(caps), 2 * int(bit))
                            if caps:
                                self.assertEqual(sorted({int(16*p[1]) for f in caps for p in f["verts"]}),
                                                 [6, 9, 12, 15])
                                for f in caps:
                                    self.assertEqual({p[side//2] for p in f["verts"]}, {side % 2})
                                    self.assertEqual(len(set(f["uv"])), 4)
                        for tile in {f["tile"] for f in faces}:
                            self.assertTrue(pack.texture_bytes(tile))


if __name__ == "__main__":
    unittest.main()
