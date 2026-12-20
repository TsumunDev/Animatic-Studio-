from collections import Counter
import json
import os
from pathlib import Path
import struct
import tempfile
import unittest
from zipfile import ZIP_DEFLATED, ZipFile
import zlib

if __package__:
    from .assets import AssetPack, AssetError, MAX_JSON
else:
    from assets import AssetPack, AssetError, MAX_JSON


def _png(r=255, g=0, b=170, a=121):
    def chunk(name, data):
        return struct.pack(">I", len(data)) + name + data + struct.pack(
            ">I", zlib.crc32(name + data))
    return (b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(bytes([0, r, g, b, a])))
            + chunk(b"IEND", b""))


def _normal(vertices):
    a, b, c, _ = vertices
    u, v = tuple(y - x for x, y in zip(a, b)), tuple(y - x for x, y in zip(a, c))
    return (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0])


def _element(direction="north", texture="#panel", *, lo=None, hi=None, **options):
    return {"from": lo if lo is not None else [0, 0, 0],
            "to": hi if hi is not None else [16, 16, 16],
            "faces": {direction: {"texture": texture, **options}}}


class TestAssetPack(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.base = self.root / "base"
        self.override = self.root / "override"

    def write(self, entry, value, root=None):
        target = (self.base if root is None else root) / entry
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(value if isinstance(value, bytes) else json.dumps(value).encode())
        return target

    def model(self, name, elements=None, **extra):
        data = dict(extra)
        if elements is not None:
            data["elements"] = elements
        self.write(f"assets/demo/models/block/{name}.json", data)

    def state(self, name, variant=None, **extra):
        data = dict(extra)
        if variant is not None:
            data["variants"] = variant
        self.write(f"assets/demo/blockstates/{name}.json", data)

    def test_priority_jar_folders_child_alias_and_png_alpha(self):
        jar = self.root / "base.jar"
        red, blue = _png(), _png(r=0, b=255)
        model = {"elements": [_element(tintindex=0, cullface="north")],
                 "textures": {"panel": "#parent", "parent": "demo:block/base"}}
        with ZipFile(jar, "w", compression=ZIP_DEFLATED) as out:
            out.writestr("assets/demo/models/block/base.json", json.dumps(model))
            out.writestr("assets/demo/textures/block/panel.png", red)
        self.model("panel", parent="demo:block/base", textures={
            "parent": {"sprite": "demo:block/panel", "force_translucent": True}})
        self.state("panel", {"": {"model": "demo:block/panel"}})
        self.write("assets/demo/textures/block/panel.png", blue, self.override)
        self.write("assets/demo/textures/block/panel.png.mcmeta",
                   {"animation": {"frames": [0]}}, self.override)
        with AssetPack([jar, self.base, self.override]) as pack:
            face, = pack.model_faces("demo:panel", {}, (1, 2, 3))
            self.assertEqual((face.texture, face.cull), ("demo:block/panel", "north"))
            self.assertTrue(face.tint)
            self.assertTrue(face.force_translucent)
            self.assertEqual(_normal(face.verts), (0, 0, -1))
            self.assertEqual(face.uv, ((0, 1), (0, 0), (1, 0), (1, 1)))
            self.assertEqual(pack.texture_bytes(face.texture), blue)
            ranks = []
            self.assertEqual(pack.texture_bytes(face.texture, ranks=ranks, conflicts=True), blue)
            self.assertEqual(ranks, [1])  # The client JAR is not a competing overlay.
            self.write("assets/demo/textures/block/panel.png", b"unreadable PNG")
            self.assertEqual(pack.texture_bytes(face.texture, ranks=ranks, conflicts=True), blue)
            self.assertEqual(ranks, [1, 2])
            self.assertEqual(pack.texture_metadata(face.texture), {"animation": {"frames": [0]}})
            self.assertFalse(pack.issues)
        with self.assertRaises(RuntimeError):
            pack.texture_bytes("demo:block/panel")

    def test_metadata_priority_tracks_the_png_provider_and_cache_scope(self):
        meta = {"animation": {"frames": [0]}}
        self.write("assets/demo/textures/block/panel.png.mcmeta", meta)
        self.write("assets/demo/textures/block/panel.png", _png(), self.override)
        with AssetPack([self.base, self.override]) as pack:
            ranks = []
            self.assertEqual(pack.texture_bytes("demo:block/panel", ranks=ranks), _png())
            self.assertEqual(ranks, [1])
            self.assertEqual(pack.texture_metadata("demo:block/panel"), meta)
            self.assertIsNone(pack.texture_metadata("demo:block/panel", ranks[0]))
            self.assertEqual(pack.texture_metadata("demo:block/panel"), meta)

    def test_variant_rotations_cull_and_uvlock(self):
        self.model("north", [_element(cullface="north", uv=[2, 3, 10, 11], rotation=90),
                             _element("up", cullface="up", texture="demo:block/panel")],
                   textures={"panel": "demo:block/panel"})
        self.state("rot", {"lock=false": {"model": "demo:block/north", "y": 90},
                           "lock=true": {"model": "demo:block/north", "y": 90, "uvlock": True},
                           "lock=up": {"model": "demo:block/north", "x": 90}})
        with AssetPack([self.base]) as pack:
            front, top = pack.model_faces("demo:rot", {"lock": "false"}, (0, 0, 0))
            _, locked = pack.model_faces("demo:rot", {"lock": "true"}, (0, 0, 0))
            rotated, _ = pack.model_faces("demo:rot", {"lock": "up"}, (0, 0, 0))
        self.assertEqual(front.cull, "east")
        self.assertEqual(_normal(front.verts), (1, 0, 0))
        self.assertEqual(front.uv[0], (2 / 16, 1 - 11 / 16))
        self.assertEqual(top.verts, locked.verts)
        self.assertEqual(locked.uv[0], (1, 1))
        self.assertEqual(rotated.cull, "down")
        self.assertEqual(_normal(rotated.verts), (0, -1, 0))

    def test_multipart_and_or_negation_and_no_guessed_defaults(self):
        self.model("base", [_element("up", "demo:block/base")])
        self.model("rail", [_element("down", "demo:block/rail")])
        self.state("post", multipart=[
            {"apply": {"model": "demo:block/base"}},
            {"when": {"OR": [
                {"AND": [{"axis": "x|z"}, {"open": "!false"}]},
                {"axis": "y"},
            ]}, "apply": {"model": "demo:block/rail"}},
        ])
        with AssetPack([self.base]) as pack:
            def faces(props):
                return [f.texture for f in pack.model_faces("demo:post", props, (1, 0, 1))]
            self.assertEqual(faces({"axis": "x", "open": "true"}),
                             ["demo:block/base", "demo:block/rail"])
            self.assertEqual(faces({"axis": "y", "open": "false"}),
                             ["demo:block/base", "demo:block/rail"])
            self.assertEqual(faces({"axis": "z", "open": "false"}), ["demo:block/base"])
            self.assertEqual(faces({}), ["demo:block/base"])
            self.assertIn("multipart_missing_property", pack.issues)

    def test_tilted_zero_width_plane_and_element_rescale(self):
        e = _element("north", "demo:block/green", lo=[0, 0, 8], hi=[16, 16, 8])
        e["rotation"] = {"axis": "y", "angle": 45, "origin": [8, 8, 8], "rescale": True}
        e["faces"]["east"] = {"texture": "demo:block/green"}
        self.model("weed", [e])
        self.state("weed", {"": {"model": "demo:block/weed"}})
        with AssetPack([self.base]) as pack:
            f, = pack.model_faces("demo:weed", {}, (0, 0, 0))
            self.assertFalse(pack.issues)
        self.assertAlmostEqual(f.verts[0][0], 1)
        self.assertAlmostEqual(f.verts[0][2], 0)
        self.assertAlmostEqual(f.verts[2][0], 0)
        self.assertAlmostEqual(f.verts[2][2], 1)
        self.assertLess(_normal(f.verts)[0], 0)
        self.assertLess(_normal(f.verts)[2], 0)
        self.assertIsNone(f.cull)

    def test_reversed_axis_retains_inner_face(self):
        self.model("shell", [_element("north", "demo:block/shell"),
                             _element("north", "demo:block/shell",
                                      lo=[15.9, 0.1, 0.1], hi=[0.1, 15.9, 15.9])])
        self.state("shell", {"": {"model": "demo:block/shell"}})
        with AssetPack([self.base]) as pack:
            a, b = pack.model_faces("demo:shell", {}, (0, 0, 0))
        self.assertLess(_normal(a.verts)[2], 0)
        self.assertGreater(_normal(b.verts)[2], 0)

    def test_weighted_variants_are_position_stable_not_game_rng(self):
        for name in ("left", "right"):
            self.model(name, [_element(texture=f"demo:block/{name}")])
        self.state("weighted", {"": [
            {"model": "demo:block/left", "weight": 20},
            {"model": "demo:block/right", "weight": 1},
        ]})
        def samples():
            with AssetPack([self.base]) as pack:
                return [pack.model_faces("demo:weighted", {}, (i, -1, 0))[0].texture
                        for i in range(-100, 100)]
        first = samples()
        self.assertEqual(first, samples())
        counts = Counter(first)
        self.assertGreater(counts["demo:block/left"], 150)
        self.assertGreater(counts["demo:block/right"], 0)

    def test_parent_cycle_texture_cycle_and_invisible_blocks(self):
        self.model("bad", parent="demo:block/next")
        self.model("next", parent="demo:block/bad")
        self.state("bad", {"": {"model": "demo:block/bad"}})
        self.model("alias", [_element()], textures={"panel": "#other", "other": "#panel"})
        self.state("alias", {"": {"model": "demo:block/alias"}})
        self.model("empty", [])
        self.state("empty", {"": {"model": "demo:block/empty"}})
        with AssetPack([self.base]) as pack:
            self.assertEqual(pack.model_faces("minecraft:cave_air", {}, (0, 0, 0)), [])
            self.assertEqual(pack.model_faces("demo:empty", {}, (0, 0, 0)), [])
            self.assertEqual(len(pack.model_faces("demo:bad", {}, (0, 0, 0))), 6)
            face, = pack.model_faces("demo:alias", {}, (0, 0, 0))
            self.assertIsNone(face.texture)
            self.assertTrue({"model_parent_cycle_or_depth", "texture_alias_cycle_or_depth",
                             "debug_cube_fallback"}.issubset(pack.issues))

    def test_rejects_traversal_and_bounded_zip_reads(self):
        jar = self.root / "patch.zip"
        entry = "assets/demo/blockstates/x.json"
        with ZipFile(jar, "w", compression=ZIP_DEFLATED) as z:
            z.writestr(entry, b" " * (1 + MAX_JSON))
            z.writestr("assets/demo/textures/block/good.png", _png())
            z.writestr("../../escaped", b"never extracted")
        with AssetPack([jar]) as pack:
            self.assertIsNone(pack.texture_bytes("demo:../../escaped"))
            self.assertIn("invalid_resource_id", pack.issues)
            self.assertEqual(len(pack.model_faces("demo:x", {}, (0, 0, 0))), 6)
            self.assertIn("asset_too_large", pack.issues)
            self.assertEqual(pack.texture_bytes("demo:block/good"), _png())
        self.assertFalse((self.root / "escaped").exists())

    def test_symlink_cannot_escape_directory_pack(self):
        secret = self.write("outside.png", _png(), self.root)
        target = self.base / "assets/demo/textures/block/escape.png"
        target.parent.mkdir(parents=True)
        try:
            target.symlink_to(secret)
        except (OSError, NotImplementedError):
            self.skipTest("symlinks are unavailable on this machine")
        with AssetPack([self.base]) as pack:
            self.assertIsNone(pack.texture_bytes("demo:block/escape"))
            self.assertIn("asset_path_escape", pack.issues)

    def test_version_follows_only_first_source(self):
        self.write("version.json", {"id": "26.3"})
        self.write("version.json", {"id": "26.4"}, self.override)
        with AssetPack([self.base, self.override]) as pack:
            self.assertEqual(pack.vanilla_version, "26.3")
        with self.assertRaises(AssetError):
            bogus = self.write("raw.jar", b"not a zip", self.root)
            AssetPack([bogus])

    @unittest.skipUnless(os.environ.get("GEONEXIS_TEST_CLIENT_JAR"),
                         "exact official 26.3 client assets not configured")
    def test_verified_26_3_vanilla_smoke(self):
        with AssetPack([Path(os.environ["GEONEXIS_TEST_CLIENT_JAR"])]) as pack:
            self.assertEqual(pack.vanilla_version, "26.3")
            def faces(name, **props):
                return pack.model_faces(f"minecraft:{name}", props, (10, 64, -8))
            slab = faces("oak_slab")
            top_slab = faces("oak_slab", type="top")
            self.assertEqual(max(v[1] for f in slab for v in f.verts), 0.5)
            self.assertEqual(min(v[1] for f in top_slab for v in f.verts), 0.5)
            self.assertEqual(len(faces("oak_stairs")), 11)
            self.assertGreater(len(faces("oak_fence", east="true")), len(faces("oak_fence")))
            self.assertEqual(len(faces("short_grass")), 4)
            self.assertEqual(sum(f.tint for f in faces("grass_block")), 5)
            self.assertGreater(len(faces("snow")), 6)
            glass = faces("glass_pane", north="true")
            self.assertTrue(all(f.force_translucent and pack.texture_bytes(f.texture) for f in glass))
            self.assertTrue(all(f.texture for f in faces("redstone_wire", east="side")))
            self.assertNotIn("debug_cube_fallback", pack.issues)


if __name__ == "__main__":
    unittest.main()
