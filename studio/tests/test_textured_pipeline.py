import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

from studio import pipeline


class TexturedPipelineTests(unittest.TestCase):
    def test_protect_changed_states_and_disable_for_models_and_textures(self):
        import zipfile
        with tempfile.TemporaryDirectory() as temp, patch.object(pipeline, "unmodified_vanilla", return_value=True):
            base = Path(temp)
            overlay = base / "pack"
            mc = overlay / "assets/minecraft"
            (mc / "blockstates").mkdir(parents=True)
            (mc / "blockstates/stone.json").write_text("{}")
            jar = base / "client.jar"
            self.assertEqual(pipeline.culling_flags(jar, [overlay], None), ["--protected-states=stone"])
            self.assertEqual(pipeline.culling_flags(jar, [], "keep_faces"), [])
            archive = base / "pack.zip"
            with zipfile.ZipFile(archive, "w") as z:
                z.writestr("assets/minecraft/textures/block/stone.png", b"")
            self.assertEqual(pipeline.culling_flags(jar, [overlay, archive], None), [])
            (mc / "models").mkdir()
            self.assertEqual(pipeline.culling_flags(jar, [overlay], None), [])

    def test_resolved_pack_model_wins_over_builtin(self):
        import json
        from studio.assets import AssetPack
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)
            model = path / "assets/minecraft/models/block/chest.json"
            model.parent.mkdir(parents=True)
            def element(texture):
                return {"from": [0, 0, 0], "to": [16, 16, 16],
                        "faces": {"up": {"texture": texture}}}
            for data, expected in [({}, "minecraft:entity/chest/normal"),
                                   ({"elements": [element("pack:block/wood")]}, "pack:block/wood")]:
                model.write_text(json.dumps(data))
                with AssetPack([path]) as pack:
                    faces = pack.model_faces("minecraft:chest", {}, (1, 2, 3),
                                             [element("minecraft:entity/chest/normal")])
                    self.assertEqual([f.texture for f in faces], [expected])

    def test_streaming_and_both_limits(self):
        with tempfile.TemporaryDirectory() as temp:
            base = Path(temp)
            args = [sys.executable, "-c", "print('{\"block\":true}\\n' * 3, end='')"]
            out = base / "blocks.ndjson"
            pipeline.stream_blocks(args, out)
            self.assertEqual(out.read_text().count("\n"), 3)
            with patch.object(pipeline, "TEXTURED_MAX_RECORDS", 2):
                bad = base / "records.ndjson"
                with self.assertRaisesRegex(pipeline.PipelineError, "Zone trop dense"):
                    pipeline.stream_blocks(args, bad)
                self.assertEqual(bad.stat().st_size, 0)
            with patch.object(pipeline, "TEXTURED_MAX_BYTES", 4):
                bad = base / "bytes.ndjson"
                with self.assertRaisesRegex(pipeline.PipelineError, "Zone trop dense"):
                    pipeline.stream_blocks(args, bad)
                self.assertEqual(bad.stat().st_size, 0)

    def test_protects_source_resource_directory_and_requires_base(self):
        with tempfile.TemporaryDirectory() as temp:
            base = Path(temp)
            world = base / "world"
            world.mkdir()
            assets = base / "assets"
            assets.mkdir()
            with self.assertRaisesRegex(pipeline.PipelineError, "hors des dossiers de ressources"):
                pipeline.convert(world, assets / "cropped.blend", (0, 0, 0, 0),
                                 sys.executable, sys.executable, assets=assets)
            with self.assertRaisesRegex(pipeline.PipelineError, "nécessitent une base"):
                pipeline.convert(world, base / "cropped.blend", (0, 0, 0, 0),
                                 sys.executable, sys.executable, packs=(assets,))

    def test_no_vanilla_culling_and_stable_overlay_order(self):
        if not Path(pipeline.__file__).with_name("blender_textured.py").is_file():
            self.skipTest("textured Blender worker has not been installed")
        with tempfile.TemporaryDirectory() as temp:
            base = Path(temp)
            world = base / "world"
            world.mkdir()
            assets = base / "client.jar"
            assets.touch()
            overlay_one, overlay_two = base / "pack1.zip", base / "pack2"
            overlay_one.touch()
            overlay_two.mkdir()
            output = base / "sample.blend"
            blocks = {"mesh": False}
            def read(args, destination):
                self.assertEqual(list(args[1:]), ["blocks", world, -1, 0, -1, 0])
                destination.write_bytes(b"{}\n")
            def blender(_, args, location):
                start = args.index("--")
                self.assertEqual(args[-5:], [assets, overlay_one, overlay_two, "--scene-preset", "preview"])
                scene = args[start + 2]
                self.assertEqual(scene.parent, location)
                scene.write_bytes(b"BLENDER" + bytes(8192))
                blocks["mesh"] = True
                return ("GEONEXIS_TEXTURED "
                        '{"meshes":1,"quads":6,"vertices":8,"blocks":1,"materials":1,'
                        '"textures":1,"missing_faces":0,"missing_textures":0,"blender_version":"test",'
                        '"scene_preset":"preview"}')
            with patch.object(pipeline, "stream_blocks", side_effect=read), patch.object(
                    pipeline, "command", side_effect=blender):
                result = pipeline.convert(world, output, (-1, 0, -1, 0), sys.executable,
                                          sys.executable, assets=assets,
                                          packs=(overlay_one, overlay_two), scene_preset="preview")
            self.assertEqual(result["mode"], "textured")
            self.assertEqual(result["scene_preset"], "preview")
            self.assertEqual(result["origin_xz"], [-16, 0])
            self.assertTrue(blocks["mesh"])
            self.assertTrue(output.is_file())
            self.assertFalse(any(p.name.startswith(".geonexis-textured-") for p in base.iterdir()))


if __name__ == "__main__":
    unittest.main()
