"""Palette contract, bounded PNG decode, and optional real Minecraft QA."""
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest
import zipfile
import zlib

STUDIO = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(STUDIO))
from map_palette import palette, representative_png


def chunk(tag, data):
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag+data))


def png(w, h, depth, kind, scanlines, extras=(), interlace=0):
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w,h,depth,kind,0,0,interlace))
            + b"".join(chunk(tag, body) for tag, body in extras)
            + chunk(b"IDAT", zlib.compress(scanlines)) + chunk(b"IEND", b""))


def pixel(*color):
    return png(1,1,8,2,b"\x00"+bytes(color))


class MapPaletteTest(unittest.TestCase):
    def test_surface_palette_keeps_biomes_separate_and_applies_pack_order(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            sources = [root/"low.zip", root/"high.zip"]
            for path, color in zip(sources, [0x102030, "#506070"]):
                with zipfile.ZipFile(path, "w") as archive:
                    for name, value in [("lake", color), ("bad", "#------"), ("bool", True)]:
                        archive.writestr(f"data/demo/worldgen/biome/{name}.json",
                                         json.dumps({"effects":{"water_color":value}}))
            names = root/"requested.json"
            names.write_text(json.dumps({"blocks":[], "biomes":["demo:lake","demo:bad","demo:bool"]}))
            for base, pack, rgb in [(*sources, [80,96,112]), (*reversed(sources), [16,32,48])]:
                cmd = [sys.executable, "-B", str(STUDIO/"map_palette.py"), str(base), "--pack",
                       str(pack), "--names-file", str(names), "--surface"]
                self.assertEqual(json.loads(subprocess.check_output(cmd)),
                                 {"blocks":{}, "water":{"demo:lake":rgb}})

    def test_select_top_and_last_pack_wins(self):
        state = b'{"variants":{"":{"model":"demo:block/colored"}}}'
        model = b'{"parent":"minecraft:block/cube_bottom_top","textures":{"top":"demo:block/top","bottom":"demo:block/bottom","side":"demo:block/side"}}'
        parent = b'{"textures":{"particle":"#side"},"elements":[{"from":[0,0,0],"to":[16,16,16],"faces":{"up":{"texture":"#top"},"down":{"texture":"#bottom"},"south":{"texture":"#side"}}}]}'
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)
            base, low, high = (path / n for n in ("base.jar","lower.zip","higher.zip"))
            with zipfile.ZipFile(base, "w") as archive:
                archive.writestr("assets/demo/blockstates/colored.json", state)
                archive.writestr("assets/demo/models/block/colored.json", model)
                archive.writestr("assets/minecraft/models/block/cube_bottom_top.json", parent)
                for name, rgb in (("top",(20,30,40)),("side",(200,30,30)),("bottom",(10,200,30))):
                    archive.writestr(f"assets/demo/textures/block/{name}.png", pixel(*rgb))
            for z, color in [(low,(215,158,29)),(high,(42,105,234))]:
                with zipfile.ZipFile(z, "w") as archive:
                    archive.writestr("assets/demo/textures/block/top.png", pixel(*color))
            self.assertEqual(palette([base], ["demo:colored"]), {"demo:colored":[20,30,40]})
            self.assertEqual(palette([base,low,high], ["demo:colored","minecraft:air"]),
                             {"demo:colored":[42,105,234]})
            names = path/"names.json"
            names.write_text(json.dumps(["demo:colored"]), encoding="utf-8")
            output = subprocess.check_output([sys.executable,str(STUDIO/"map_palette.py"),str(base),
                                              "--pack",str(low),"--pack",str(high),
                                              "--names-file",str(names)])
            self.assertEqual(json.loads(output), {"demo:colored":[42,105,234]})

    def test_exact_sprite_and_declared_particle_are_fallbacks_only(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)/"demo.zip"
            with zipfile.ZipFile(path, "w") as archive:
                for n in ("with_top","direct","particle"):
                    state = {"variants":{"":{"model":f"demo:block/{n}"}}}
                    archive.writestr(f"assets/demo/blockstates/{n}.json",json.dumps(state))
                    model = {"textures":{"particle":"demo:block/declared", "top":"demo:block/top"}}
                    if n == "with_top":
                        model["elements"] = [{"from":[0,0,0],"to":[16,16,16],
                                              "faces":{"up":{"texture":"#top"}}}]
                    archive.writestr(f"assets/demo/models/block/{n}.json",json.dumps(model))
                for n,rgb in (("with_top",(1,2,3)),("direct",(10,20,30)),
                              ("top",(101,102,103)),("declared",(191,192,193))):
                    archive.writestr(f"assets/demo/textures/block/{n}.png",pixel(*rgb))
                archive.writestr("assets/minecraft/textures/block/air.png",pixel(200,20,30))
            colors = palette([path],["demo:with_top","demo:direct","demo:particle","minecraft:air"])
            self.assertEqual(colors,{"demo:with_top":[101,102,103],"demo:direct":[10,20,30],
                                     "demo:particle":[191,192,193]})

    def test_alpha_weighted_rgba_and_packed_palette(self):
        rgba = png(3,1,8,6,bytes([0, 255,0,0,255, 0,0,255,128, 0,255,0,0]))
        self.assertEqual(representative_png(rgba), [170,0,85])
        indexed = png(4,1,2,3,bytes([0,0b00011001]), [
            (b"PLTE",bytes([250,0,0, 0,0,250, 0,250,0])),
            (b"tRNS",bytes([255,0,255])),
        ])
        self.assertEqual(representative_png(indexed),[125,125,0])

    def test_all_standard_row_filters_and_grayscale16(self):
        # Five equal two-RGB-pixel rows encoded using None, Sub, Up, Average,
        # and Paeth in that order. Their weighted mean has no alpha.
        a = bytes([20,40,60, 100,200,250])
        sub = bytes([20,40,60, 80,160,190])
        up = bytes(6)
        avg = bytes([10,20,30, 40,80,95])
        paeth = bytes(6)
        blob = png(2,5,8,2,b"".join(bytes([i])+row for i,row in enumerate([a,sub,up,avg,paeth])))
        self.assertEqual(representative_png(blob), [60,120,155])
        gray = png(2,1,16,0,bytes([0,0,0,255,255]), [(b"tRNS",bytes([0,0]))])
        self.assertEqual(representative_png(gray), [255,255,255])

    def test_animated_frame_and_invalid_budget(self):
        strip = png(2,4,8,2, bytes([0, 255,0,0, 255,0,0])*2 + bytes([0, 0,0,255, 0,0,255])*2)
        self.assertEqual(representative_png(strip, {"animation":{"frames":[{"index":1}]}}),[0,0,255])
        with self.assertRaises(ValueError):
            representative_png(png(4096,4096,8,2,b""))
        with self.assertRaises(ValueError):
            representative_png(png(16,16,8,2,b"", interlace=1))
        broken = pixel(1,2,3)[:-1] + b"\0"
        with self.assertRaises(ValueError):
            representative_png(broken)

    @unittest.skipUnless(os.environ.get("GEONEXIS_TEST_CLIENT_JAR"), "set verified local client JAR")
    def test_real_vanilla_colors(self):
        base = Path(os.environ["GEONEXIS_TEST_CLIENT_JAR"])
        got = palette([base], [f"minecraft:{n}" for n in (
            "granite","stone","diorite","oak_log","grass_block","water","heavy_core","chest","air")])
        stone, granite = got["minecraft:stone"], got["minecraft:granite"]
        self.assertLess(max(stone)-min(stone), 8)
        self.assertGreater(granite[0]-granite[1], 25)
        self.assertGreater(granite[1]-granite[2], 8)
        self.assertGreater(got["minecraft:diorite"][0], stone[0]+30)
        self.assertGreater(got["minecraft:grass_block"][1], got["minecraft:grass_block"][0])
        self.assertGreater(got["minecraft:water"][2], got["minecraft:water"][1])
        self.assertNotEqual(got["minecraft:heavy_core"], stone)
        self.assertIn("minecraft:chest",got)
        self.assertNotIn("minecraft:air",got)


if __name__ == "__main__":
    unittest.main()
