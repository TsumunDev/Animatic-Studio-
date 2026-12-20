"""Integration with real Blender (opt in: GEONEXIS_BLENDER=/path/to/blender)."""

import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import unittest
import zlib


STUDIO = Path(__file__).resolve().parents[1]
BLENDER = os.getenv("GEONEXIS_BLENDER")


def png(width, height, rows):
    def chunk(name, payload):
        return struct.pack(">I", len(payload)) + name + payload + struct.pack(">I", zlib.crc32(name + payload))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(b"".join(b"\x00" + row for row in rows)))
            + chunk(b"IEND", b""))


@unittest.skipUnless(BLENDER, "set GEONEXIS_BLENDER to run real Blender integration")
class TexturedBlenderTest(unittest.TestCase):
    def test_packed_alpha_uvs_cull_and_world_anchor_survive_reopen(self):
        with tempfile.TemporaryDirectory() as t:
            root = Path(t)
            pack = root / "ressources locales"
            src = pack / "assets" / "test"
            models = src / "models" / "block"
            states = src / "blockstates"
            textures = src / "textures" / "block"
            for d in (models, states, textures):
                d.mkdir(parents=True)
            (models / "pane.json").write_text(json.dumps({
                "textures": {"plane": "test:block/pane"},
                "elements": [{"from": [7, 0, 0], "to": [9, 16, 16], "faces": {
                    "north": {"texture": "#plane", "uv": [0, 0, 16, 16]},
                    "south": {"texture": "#plane", "cullface": "south"},
                }}],
            }), encoding="utf-8")
            (states / "pane.json").write_text('{"variants":{"":{"model":"test:block/pane"}}}', encoding="utf-8")
            texture = textures / "pane.png"
            texture.write_bytes(png(2, 4, [
                b"\xff\x00\x00\xff" * 2, b"\xff\x00\x00\xff" * 2,
                b"\x00\xff\x00\x00" * 2, b"\x00\xff\x00\x80" * 2,
            ]))
            meta = texture.with_suffix(".png.mcmeta")
            meta.write_text('{"animation":{"frames":[1,0]}}', encoding="utf-8")
            export = root / "blocks.ndjson"
            export.write_text("\n".join(map(json.dumps, [
                {"type": "header", "origin_xz": [-16, 32]},
                {"type": "block", "x": 0, "y": -3, "z": 0, "id": "test:pane", "p": {}, "faces": 0},
                {"type": "block", "x": 16, "y": -3, "z": 0, "id": "test:pane", "p": {}, "faces": 32},
                {"type": "end", "blocks": 2},
            ])) + "\n", encoding="utf-8")
            scene = root / "résultat.blend"
            caller = [BLENDER, "-b", "--factory-startup", "--disable-autoexec", "--python-exit-code", "1"]
            generate = subprocess.run(
                [*caller, "--python", str(STUDIO / "blender_textured.py"), "--", str(export), str(scene), str(pack),
                 "--scene-preset", "preview"],
                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace", timeout=60,
            )
            self.assertEqual(generate.returncode, 0, generate.stdout)
            answer = next(line for line in generate.stdout.splitlines() if line.startswith("GEONEXIS_TEXTURED "))
            report = json.loads(answer.split(" ", 1)[1])
            for k, v in {"blocks": 2, "quads": 3, "meshes": 2, "textures": 1, "materials": 1,
                         "missing_faces": 0, "culled_faces": 1, "animated_textures_first_frame": 1}.items():
                self.assertEqual(report[k], v, report)
            self.assertEqual(report["origin_xz"], [-16, 32])
            self.assertEqual(report["scene_preset"], "preview")
            texture.unlink()
            meta.unlink()
            checks = """
import bpy
scene = bpy.context.scene
assert list(scene['geonexis_world_origin_xz']) == [-16, 32]
assert scene.camera and any(o.type == "LIGHT" for o in scene.objects)
meshes = [o for o in scene.objects if o.type == "MESH"]
assert len(meshes) == 2
assert sum(len(o.data.polygons) for o in meshes) == 3
assert all(p.normal.length > 0.99 for o in meshes for p in o.data.polygons)
assert all(0 <= loop.uv.y <= 0.5 for o in meshes for loop in o.data.uv_layers.active.data)
assert min(v.co.z for o in meshes for v in o.data.vertices) == -3
mat = next(m for m in bpy.data.materials if 'geonexis_texture_id' in m)
tex = next(n for n in mat.node_tree.nodes if n.type == 'TEX_IMAGE')
assert tex.image.packed_file and list(tex.image.size) == [2, 4]
assert tex.interpolation == 'Closest'
assert any(link.from_socket.name == 'Alpha' and link.to_socket.name == 'Alpha' for link in mat.node_tree.links)
print('GEONEXIS_TEXTURED_REOPEN_OK')
"""
            reopened = subprocess.run(
                [*caller, str(scene), "--python-expr", checks],
                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace", timeout=60,
            )
            self.assertEqual(reopened.returncode, 0, reopened.stdout)
            self.assertIn("GEONEXIS_TEXTURED_REOPEN_OK", reopened.stdout)


if __name__ == "__main__":
    unittest.main()
