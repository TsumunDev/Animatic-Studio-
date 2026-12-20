"""Local pack inventory checks, without Minecraft or Blender."""
import json
import tempfile
import unittest
import zipfile
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from stage_textures import AssetPack, panel, stairs, texture_inventory


class PackInventory(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.folder = self.root / "folder"
        self.key = "assets/minecraft/textures/block/stone.png"
        tile = self.folder / self.key
        tile.parent.mkdir(parents=True)
        tile.write_bytes(b"names only")
        self.pack = self.root / "pack.zip"
        with zipfile.ZipFile(self.pack, "w") as archive:
            for name in (self.key, "../" + self.key, self.key.upper(),
                         self.key + ".mcmeta", self.key.replace("stone", "dirt")):
                archive.writestr(name, b"names only")

    def test_priority_and_names(self):
        result = texture_inventory([self.pack, self.folder, self.pack])
        self.assertEqual(result, dict(textures=2, total=2, examples=[
            ("minecraft:block/dirt", [1, 3]),
            ("minecraft:block/stone", [1, 2, 3])]))

    def stair_model(self, height=8, weighted=False):
        root = self.folder / "assets/minecraft"
        model = root / "models/block/test_stairs.json"
        state = root / "blockstates/test_stairs.json"
        for file in (model, state):
            file.parent.mkdir(parents=True, exist_ok=True)
        directions = ("east", "west", "up", "down", "south", "north")
        faces = {d: dict(texture="minecraft:block/stone", uv=[0, 0, 16, 16]) for d in directions}
        elements = [{"from": [0, 0, 0], "to": [16, height, 16], "faces": faces},
                    {"from": [0, height, 8], "to": [16, 16, 16], "faces": faces}]
        model.write_text(json.dumps(dict(elements=elements)), encoding="utf8")
        variant = dict(model="minecraft:block/test_stairs")
        state.write_text(json.dumps(dict(variants={"": [variant, variant] if weighted else variant})),
                         encoding="utf8")
        with AssetPack([self.folder]) as pack:
            return stairs(pack, "minecraft:test_stairs/bottom/south/straight")

    def test_stair_treads_and_uv(self):
        step = self.stair_model()
        self.assertEqual(step["mask"], 0xf3)
        self.assertEqual(len(step["faces"]), 22)
        top = [face for face in step["faces"] if face["side"] == 3]
        self.assertEqual(sorted(f["verts"][0][1] for f in top), [.5, .5, 1, 1])
        self.assertEqual({u for f in top for u, _ in f["uv"]}, {0, .5, 1})

    def test_unsupported_stair_models(self):
        self.assertIsNone(self.stair_model(height=7))
        self.assertIsNone(self.stair_model(weighted=True))

    def test_panel_variant_keeps_rotated_faces_and_uv(self):
        root = self.folder / "assets/minecraft"
        model = root / "models/block/test_door.json"
        state = root / "blockstates/test_door.json"
        for file in (model, state):
            file.parent.mkdir(parents=True, exist_ok=True)
        faces = {d: dict(texture="minecraft:block/stone", uv=[0, 0, 3, 16])
                 for d in ("east", "west", "down", "south", "north")}
        faces["west"]["cullface"] = "west"
        element = {"from": [0, 0, 0], "to": [3, 16, 16], "faces": faces}
        model.write_text(json.dumps(dict(elements=[element])), encoding="utf8")
        variant = dict(model="minecraft:block/test_door", y=90)
        state.write_text(json.dumps(dict(variants={
            "facing=east,open=true,hinge=left,half=lower,powered=false": variant,
            "facing=east,open=true,hinge=left,half=lower,powered=true": [variant, variant],
        })), encoding="utf8")
        with AssetPack([self.folder]) as pack:
            result = panel(pack, "minecraft:test_door/east/lower/true/false/left")
            self.assertIsNone(panel(pack, "minecraft:test_door/east/lower/true/true/left"))
        self.assertTrue(result["panel"])
        self.assertEqual([f["side"] for f in result["faces"]], [0, 1, 2, 4, 5])
        outer = result["faces"][3]
        self.assertTrue(outer["cull"])
        self.assertEqual({p[2] for p in outer["verts"]}, {0})
        self.assertEqual(outer["uv"], [(0, 0), (0, 1), (3/16, 1), (3/16, 0)])

    def test_limits(self):
        for count in (1, 16):
            with self.assertRaises(ValueError):
                texture_inventory([self.pack] * count)
        (self.folder / "assets" / Path(*["a"] * 17)).mkdir(parents=True)
        with self.assertRaisesRegex(ValueError, "nesting"):
            texture_inventory([self.pack, self.folder])
