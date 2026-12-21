"""Read-only checks against dry walls, panes and iron bars in a local Java 26.3 JAR."""
import itertools
import json
import os
from pathlib import Path
import sys
import unittest
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from stage_textures import AssetPack, bars, detail, pane, wall


class ConnectedModels(unittest.TestCase):
    def test_incomplete_or_unsupported_states_do_not_read_resources(self):
        for bad in ("oak_fence_gate/east/true", "oak_fence_gate/up/true/true",
                    "redstone_lamp/yes", "carrots/9", "beetroots/4", "wheat/03"):
            self.assertIsNone(detail(None, "minecraft:" + bad))
        for mask in ("00000", "1000", "10202", "11121x", "00311"):
            self.assertIsNone(wall(None, "minecraft:cobblestone_wall/" + mask))
        for key in ("minecraft:glass_pane/2222", "minecraft:unknown_stained_glass_pane/1111",
                    "minecraft:iron_bars/0000"):
            self.assertIsNone(pane(None, key))
        for key in ("minecraft:iron_bars/2222", "minecraft:copper_bars/1111"):
            self.assertIsNone(bars(None, key))

    @unittest.skipUnless(os.getenv("GX_STAGE_CLIENT"), "local Java client not configured")
    def test_gate_openings_lights_and_crop_models(self):
        path = Path(os.environ["GX_STAGE_CLIENT"])
        with zipfile.ZipFile(path) as archive:
            gates = sorted(Path(name).stem for name in archive.namelist()
                           if name.startswith("assets/minecraft/blockstates/")
                           and name.endswith("_fence_gate.json"))
        self.assertIn("oak_fence_gate", gates)
        with AssetPack([path]) as pack:
            tiles = set()
            for name in gates:
                for facing, wall, opened in itertools.product(
                        ("north", "south", "west", "east"), ("true", "false"), ("true", "false")):
                    key = f"minecraft:{name}/{facing}/{wall}/{opened}"
                    m = detail(pack, key)
                    self.assertIsNotNone(m, key)
                    self.assertEqual(len(m["faces"]), 38 if name == "bamboo_fence_gate" and opened == "false" else 40, key)
                    points = [p for f in m["faces"] for p in f["verts"]]
                    axis = 0 if facing in ("north", "south") else 2
                    self.assertEqual(any(p[axis] == 0.5 for p in points), opened == "false", key)
                    self.assertEqual(max(p[1] for p in points), 13/16 if wall == "true" else 1, key)
                    tiles.update(f["tile"] for f in m["faces"])
            for name in ("wheat", "carrots", "potatoes", "beetroots"):
                for age in range(4 if name == "beetroots" else 8):
                    m = detail(pack, f"minecraft:{name}/{age}")
                    self.assertEqual(len(m["faces"]), 8)
                    stage = age if name in ("wheat", "beetroots") else (0, 0, 1, 1, 2, 2, 2, 3)[age]
                    self.assertEqual({f["tile"] for f in m["faces"]}, {f"block/{name}_stage{stage}"})
                    tiles.update(f["tile"] for f in m["faces"])
            for key, tile in (("torch/standing", "torch"), ("soul_torch/standing", "soul_torch"),
                              ("redstone_lamp/true", "redstone_lamp_on"), ("redstone_lamp/false", "redstone_lamp")):
                m = detail(pack, f"minecraft:{key}")
                self.assertEqual(len(m["faces"]), 6)
                self.assertEqual({f["tile"] for f in m["faces"]}, {"block/" + tile})
                tiles.add("block/" + tile)
            for tile in sorted(tiles | {"block/water_flow", "block/water_still"}):
                self.assertTrue(pack.texture_bytes(tile), tile)

    @unittest.skipUnless(os.getenv("GX_STAGE_CLIENT"), "local Java client not configured")
    def test_client_colored_panes_and_iron_bars(self):
        path = Path(os.environ["GX_STAGE_CLIENT"])
        with zipfile.ZipFile(path) as archive:
            self.assertEqual(json.loads(archive.read("version.json"))["id"], "26.3")
            names = sorted(Path(name).stem for name in archive.namelist()
                           if name.startswith("assets/minecraft/blockstates/")
                           and name.endswith("_stained_glass_pane.json"))
        self.assertEqual(len(names), 16)
        with AssetPack([path]) as pack:
            tiles = set()
            for name in [*names, "iron_bars"]:
                iron = name == "iron_bars"
                expected = {"block/iron_bars"} if iron else {
                    f"block/{name.removesuffix('_pane')}", f"block/{name}_top"}
                for mask in map("".join, itertools.product("01", repeat=4)):
                    key = f"minecraft:{name}/{mask}"
                    model = (bars if iron else pane)(pack, key)
                    self.assertIsNotNone(model, key)
                    faces = model["faces"]
                    count = mask.count("1")
                    size = 4 + 4*(count < 2) + 7*count + 2*mask[2:].count("1") if iron else 6 + 4*count
                    self.assertEqual(len(faces), size, key)
                    self.assertEqual({f["tile"] for f in faces}, expected, key)
                    self.assertCountEqual([f["side"] for f in faces if f["cull"]],
                                          [s for bit, s in zip(mask, (4, 1, 5, 0)) if bit == "1"], key)
                    tiles.update(expected)
            for tile in sorted(tiles):
                self.assertTrue(pack.texture_bytes(tile), tile)

    @unittest.skipUnless(os.getenv("GX_STAGE_CLIENT"), "local Java client not configured")
    def test_client_wall_heights_and_pane_edges(self):
        path = Path(os.environ["GX_STAGE_CLIENT"])
        with zipfile.ZipFile(path) as archive:
            self.assertEqual(json.loads(archive.read("version.json"))["id"], "26.3")
            walls = sorted(Path(name).stem for name in archive.namelist()
                           if name.startswith("assets/minecraft/blockstates/") and name.endswith("_wall.json"))
        self.assertIn("cobblestone_wall", walls)
        tiles = set()
        with AssetPack([path]) as pack:
            for name in walls:
                for values in itertools.product("012", "012", "012", "012", "01"):
                    mask = "".join(values)
                    if mask == "00000":
                        continue
                    key = f"minecraft:{name}/{mask}"
                    model = wall(pack, key)
                    self.assertIsNotNone(model, key)
                    faces = model["faces"]
                    tiles.update(f["tile"] for f in faces)
                    has_post = mask[4] == "1"
                    self.assertEqual(len(faces), 6 * has_post + 5 * (4 - mask[:4].count("0")), key)
                    for bit, side in zip(mask, (4, 1, 5, 0)):
                        caps = [f for f in faces if f["side"] == side and f["cull"]]
                        self.assertEqual(len(caps), int(bit != "0"), key)
                        if caps:
                            points = caps[0]["verts"]
                            self.assertEqual({p[1] for p in points}, {0, 14/16 if bit == "1" else 1}, key)
                            self.assertEqual({p[side//2] for p in points}, {side % 2}, key)
                            self.assertEqual({p[2-side//2] for p in points}, {5/16, 11/16}, key)
                            self.assertEqual(len(set(caps[0]["uv"])), 4, key)
            for mask in range(16):
                key = f"minecraft:glass_pane/{mask:04b}"
                model = pane(pack, key)
                self.assertIsNotNone(model, key)
                faces = model["faces"]
                self.assertEqual(len(faces), 6 + 4 * mask.bit_count())
                self.assertEqual(len(model["parts"]), 4)
                self.assertEqual({f["tile"] for f in faces}, {"block/glass", "block/glass_pane_top"})
                tiles.update(f["tile"] for f in faces)
                for bit, side in zip(f"{mask:04b}", (4, 1, 5, 0)):
                    caps = [f for f in faces if f["side"] == side and f["cull"]]
                    self.assertEqual(len(caps), int(bit), key)
                    if caps:
                        self.assertEqual({p[side//2] for p in caps[0]["verts"]}, {side % 2})
            for tile in sorted(tiles):
                self.assertTrue(pack.texture_bytes(tile), tile)


if __name__ == "__main__":
    unittest.main()
