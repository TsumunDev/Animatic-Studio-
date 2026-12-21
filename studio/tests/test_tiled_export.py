"""Portable tiling and publication unit checks; real Blender test is opt-in."""
import argparse
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
from threading import Event
import unittest
from unittest.mock import patch

STUDIO = Path(__file__).resolve().parents[1]
ROOT = STUDIO.parent
sys.path.insert(0, str(STUDIO))
import pipeline
import tiled_export as tile

BLENDER = os.getenv("GEONEXIS_BLENDER")
CLI = os.getenv("GEONEXIS_BIN")


class TiledTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        self.world = self.root / "Monde"
        self.region = self.world / "region"
        self.region.mkdir(parents=True)
        self.out = self.root / "Plan en tuiles"

    def test_non_rectangular_grid_edges_and_negative_bounds(self):
        entries = list(tile.tiles((-5, -2, 0, 0), 2))
        self.assertEqual(len(entries), 6)
        self.assertEqual(entries[0], ((0, 0), (-5, -2, -4, -1)))
        self.assertEqual(entries[-1], ((2, 1), (-1, 0, 0, 0)))
        self.assertEqual(sum((r[2]-r[0]+1)*(r[3]-r[1]+1) for _, r in entries), 18)

    def test_anvil_summary_marks_sparse_and_boundary_chunks(self):
        raw = bytearray(tile.SECTOR * 3)
        struct.pack_into(">I", raw, 1023 * 4, (2 << 8) | 1)
        (self.region / "r.-1.-1.mca").write_bytes(raw)
        index = tile.Occupancy(self.region)
        self.assertTrue(index.has_stored_chunk((-1, -1, 1, 1)))
        self.assertFalse(index.has_stored_chunk((0, 0, 1, 1)))
        self.assertFalse(index.has_stored_chunk((-3, -3, -2, -2)))

    def test_foreground_grid_parser_and_selection_limit(self):
        self.assertEqual(tile.parse_foreground_grid("0,127"), (0, 127))
        for bad in ("-1,2", "1, 2", "1,2,3", "2", "a,1", "123456,0"):
            with self.subTest(bad=bad), self.assertRaises(argparse.ArgumentTypeError):
                tile.parse_foreground_grid(bad)
        planned = list(tile.tiles((-5, -2, 125, -2), 1))
        self.assertEqual(tile.validated_foreground(planned, []), set())
        self.assertEqual(tile.validated_foreground(planned, [(0, 0), (0, 0), (1, 0)]), {(0, 0), (1, 0)})
        with self.assertRaisesRegex(pipeline.PipelineError, "128"):
            tile.validated_foreground(planned, [(i, 0) for i in range(129)])
        with self.assertRaisesRegex(pipeline.PipelineError, "hors de la sélection"):
            tile.validated_foreground(planned, [(131, 0)])

    def test_foreground_fields_and_default_are_written_for_every_tile(self):
        def fake_convert(world, out, rect, *args, **kwargs):
            self.assertNotIn("scene_preset", kwargs, "source tiles use the raw preset")
            out.write_bytes(b"BLENDER fixture")
            return {"origin_xz": [rect[0]*16, rect[1]*16], "quads": 1}

        with patch.object(tile.pipeline, "executable", return_value=self.root / "exe"), \
                patch.object(tile.Occupancy, "has_stored_chunk", side_effect=lambda r: r[0] != 1), \
                patch.object(tile.pipeline, "convert", side_effect=fake_convert):
            one = tile.export_tiles(self.world, self.out, (-1, 0, 1, 0), 1, "g", "b",
                                    foreground=[(0, 0), (2, 0)])
            default = tile.export_tiles(self.world, self.root / "default", (-1, 0, 1, 0), 1, "g", "b")
        for report, flags in ((one, [True, False, True]), (default, [True, True, True])):
            rows = json.loads(Path(report["manifest"]).read_bytes())["tiles"]
            self.assertEqual([row["foreground"] for row in rows], flags)
            self.assertEqual([row["status"] for row in rows], ["written", "written", "no_stored_chunks"])
            self.assertEqual(report["foreground_tiles_written"], sum(flags[:2]))
            self.assertEqual(report["background_tiles_written"], 2-sum(flags[:2]))

    def test_no_merge_faces_is_forwarded_to_all_proxy_tiles(self):
        def fake_convert(world, out, rect, *args, **kwargs):
            out.write_bytes(b"BLENDER fixture")
            return {"origin_xz": [rect[0]*16, rect[1]*16], "quads": 1}

        with patch.object(tile.pipeline, "executable", return_value=self.root / "exe"), \
                patch.object(tile.Occupancy, "has_stored_chunk", return_value=True), \
                patch.object(tile.pipeline, "convert", side_effect=fake_convert) as convert:
            with self.assertRaisesRegex(pipeline.PipelineError, "proxy"):
                tile.export_tiles(self.world, self.out, (0, 0, 1, 0), 1, "g", "b",
                                  assets=self.root / "example.jar", no_merge_faces=True)
            convert.assert_not_called()
            self.assertFalse(self.out.exists())
            output = tile.export_tiles(self.world, self.out, (0, 0, 1, 0), 1, "g", "b",
                                       no_merge_faces=True)
        self.assertEqual(convert.call_count, 2)
        self.assertTrue(all(call.kwargs["no_merge_faces"] for call in convert.call_args_list))
        self.assertIs(json.loads(Path(output["manifest"]).read_bytes())["merge_faces"], False)

    def test_blender_quad_budget_signal_is_specific(self):
        for line, should_split in [("GEONEXIS_LIMIT textured_quads",True),
                                   ("unrelated Blender failure",False),
                                   ("prefix GEONEXIS_LIMIT textured_quads",False)]:
            def failed(*args, **kwargs):
                kwargs["stdout"].write((line+"\n").encode())
                return type("Exit", (), {"returncode":1})()
            with patch.object(pipeline.subprocess,"run",side_effect=failed), self.assertRaises(pipeline.PipelineError) as why:
                pipeline.command("Blender",["unused"],self.root)
            self.assertEqual(isinstance(why.exception,pipeline.TexturedStreamLimit),should_split)

    def test_only_stream_overflow_splits_with_stable_grid_offsets_and_foreground(self):
        assets = self.root / "assets"
        assets.mkdir()

        def fake_convert(world, out, rect, *args, **kwargs):
            if rect == (-2, -1, -1, 0):
                raise pipeline.TexturedStreamLimit("synthetic block-stream budget")
            out.write_bytes(b"BLENDER fixture")
            return {"origin_xz": [rect[0]*16, rect[1]*16], "quads": 1}

        with patch.object(tile.pipeline, "executable", return_value=self.root / "exe"), \
                patch.object(tile.Occupancy, "has_stored_chunk", return_value=True), \
                patch.object(tile.pipeline, "convert", side_effect=fake_convert) as convert:
            result = tile.export_tiles(self.world, self.out, (-2, -1, 0, 0), 2, "g", "b",
                                       assets=assets, foreground=[(1, 0)])
        self.assertEqual(convert.call_count, 6)
        self.assertEqual(result["tile_subdivisions"], 1)
        self.assertEqual((result["tiles_written"], result["foreground_tiles_written"]), (5, 1))
        info = json.loads(Path(result["manifest"]).read_bytes())
        self.assertEqual(info["format"], "geonexis-tiled-blend/2")
        self.assertEqual(info["world_origin_xz"], [-32, -16])
        parts = info["tiles"][:4]
        self.assertTrue(all(row["grid"] == [0, 0] and row["foreground"] is False for row in parts))
        self.assertEqual([row["part"] for row in parts], [[0], [1], [2], [3]])
        self.assertEqual([row["offset_blender_xyz"] for row in parts],
                         [[0, 0, 0], [16, 0, 0], [0, -16, 0], [16, -16, 0]])
        self.assertEqual([row["bounds_inclusive_chunks"] for row in parts],
                         [[-2,-1,-2,-1], [-1,-1,-1,-1], [-2,0,-2,0], [-1,0,-1,0]])
        self.assertEqual(len({row["scene"] for row in info["tiles"]}), 5)
        self.assertEqual(info["tiles"][-1]["grid"], [1, 0])
        self.assertIs(info["tiles"][-1]["foreground"], True)

    def test_single_chunk_overflow_never_publishes_partial_package(self):
        with patch.object(tile.pipeline, "executable", return_value=self.root / "exe"), \
                patch.object(tile.Occupancy, "has_stored_chunk", return_value=True), \
                patch.object(tile.pipeline, "convert", side_effect=pipeline.TexturedStreamLimit("exceeded")), \
                self.assertRaisesRegex(pipeline.PipelineError, "dépasse seul"):
            tile.export_tiles(self.world, self.out, (-1, 0, -1, 0), 2, "g", "b")
        self.assertFalse(self.out.exists())
        self.assertFalse(list(self.root.glob(".geonexis-tiled-*")))

    def test_parallel_export_publishes_in_grid_order_after_out_of_order_completion(self):
        complete_second = Event()
        completed = []

        def fake_convert(world, out, rect, *args, **kwargs):
            self.assertEqual(kwargs["blender_threads"], 4)
            if rect[0] == -1:
                self.assertTrue(complete_second.wait(timeout=5), "second worker did not run")
            out.write_bytes(b"BLENDER fixture")
            completed.append(rect[0])
            if rect[0] == 0:
                complete_second.set()
            return {"origin_xz": [rect[0]*16, rect[1]*16], "quads": 1}

        with patch.object(tile.os, "cpu_count", return_value=8), \
                patch.object(tile.pipeline, "executable", return_value=self.root / "exe"), \
                patch.object(tile.Occupancy, "has_stored_chunk", return_value=True), \
                patch.object(tile.pipeline, "convert", side_effect=fake_convert):
            output = tile.export_tiles(self.world, self.out, (-1, 0, 0, 0), 1, "g", "b",
                                       foreground=[(0, 0)], tile_workers=2)
        self.assertEqual(completed, [0, -1])
        self.assertEqual(output["tile_workers_used"], 2)
        info = json.loads(Path(output["manifest"]).read_bytes())
        self.assertEqual([(t["grid"], t["foreground"]) for t in info["tiles"]],
                         [([0, 0], True), ([1, 0], False)])

    def test_truncated_region_is_not_treated_as_empty(self):
        (self.region / "r.0.0.mca").write_bytes(b"partial")
        with self.assertRaises(pipeline.PipelineError):
            tile.Occupancy(self.region).has_stored_chunk((0, 0, 0, 0))

    def test_exclusive_publication_preserves_racing_empty_directory(self):
        self.out.mkdir()
        staging = self.root / "staging"
        staging.mkdir()
        (staging / "manifest.json").write_text("{}")
        with self.assertRaises((OSError, pipeline.PipelineError)):
            tile.exclusive_rename(staging, self.out)
        self.assertFalse(list(self.out.iterdir()))
        self.assertTrue((staging / "manifest.json").is_file())

    def test_failed_tile_never_publishes_final_package(self):
        def fake_convert(world, out, rect, *args, **kwargs):
            if rect[0] == 1:
                raise pipeline.PipelineError("simulated broken tile")
            out.write_bytes(b"BLENDER fixture")
            return {"origin_xz": [0, 0], "quads": 1}

        with patch.object(tile.os, "cpu_count", return_value=8), \
                patch.object(tile.pipeline, "executable", return_value=self.root / "exe"), \
                patch.object(tile.Occupancy, "has_stored_chunk", return_value=True), \
                patch.object(tile.pipeline, "convert", side_effect=fake_convert):
            for workers in (1, 2):
                with self.assertRaisesRegex(pipeline.PipelineError, "simulated broken tile"):
                    tile.export_tiles(self.world, self.out, (0, 0, 1, 0), 1, "g", "b", tile_workers=workers)
                self.assertFalse(self.out.exists())
                self.assertFalse(list(self.root.glob(".geonexis-tiled-*")))

    @unittest.skipUnless(BLENDER and CLI, "set GEONEXIS_BLENDER and GEONEXIS_BIN")
    def test_real_blender_outside_save_and_assembly(self):
        subprocess.run([sys.executable, str(ROOT / "fixtures" / "generate_demo.py"),
                        str(self.world)], check=True)
        cmd = [sys.executable, str(STUDIO / "tiled_export.py"), str(self.world), str(self.out),
               "-1", "-1", "1", "1", "--tile-chunks", "1", "--tile-workers", "2", "--y-range=4,10",
               "--foreground", "0,0", "--foreground", "1,1", "--no-merge-faces",
               "--scene-preset", "isometric",
               "--geonexis", CLI, "--blender", BLENDER]
        export = subprocess.run(cmd, check=True, capture_output=True, timeout=120)
        output = json.loads(export.stdout)
        self.assertEqual((output["tiles_written"], output["tiles_skipped"]), (4, 5))
        self.assertEqual((output["foreground_tiles_written"], output["background_tiles_written"]), (2, 2))
        self.assertIs(json.loads(Path(output["manifest"]).read_bytes())["merge_faces"], False)
        self.assertEqual(output["scene_preset"], "isometric")
        self.assertTrue((self.out / "blender_scene_preset.py").is_file())
        assembled = self.root / "Scène jointe.blend"
        prefix = [BLENDER, "-b", "--factory-startup", "--disable-autoexec"]
        subprocess.run([*prefix, "--python-exit-code", "1", "--python",
                        str(self.out / "assemble_tiles.py"), "--", str(assembled), "--all"],
                       check=True, timeout=90)
        check = """import bpy
scene = bpy.context.scene
coords = sorted([tuple(round(f) for f in o.location) for o in scene.objects if o.type == 'MESH'])
assert coords == [(0,-16,0),(0,0,0),(16,-16,0),(16,0,0)], coords
assert list(scene['geonexis_world_origin_xz']) == [-16,-16]
assert list(scene['geonexis_y_range']) == [4,10]
assert scene.camera and scene.camera.data.type == "ORTHO"
assert any(o.type == "LIGHT" for o in scene.objects)
def tile_names(name):
    collection = scene.collection.children[name]
    return sorted(child.name for child in collection.children)
assert tile_names('Animatic Studio Foreground') == ['Tile 0, 0', 'Tile 1, 1']
assert tile_names('Animatic Studio Background') == ['Tile 0, 1', 'Tile 1, 0']
"""
        subprocess.run([*prefix, str(assembled), "--python-exit-code", "1", "--python-expr", check],
                       check=True, timeout=60)


if __name__ == "__main__":
    unittest.main()
