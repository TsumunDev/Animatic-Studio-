"""Portable safety tests for the Studio bridge; no Blender or Rust required."""
import contextlib
from importlib.util import module_from_spec, spec_from_file_location
import io
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
import zlib

import pipeline


STUDIO = Path(__file__).resolve().parent
ROOT = STUDIO.parent
BLENDER = os.getenv("GEONEXIS_BLENDER")
CLI = os.getenv("GEONEXIS_BIN")


class StudioTest(unittest.TestCase):
    def test_skip_only_successful_empty_streams(self):
        for count, code, error in [(0, 0, pipeline.EmptyBlockStream), (1, 0, pipeline.PipelineError),
                                   (0, 1, pipeline.PipelineError)]:
            data = json.dumps({"type": "header"}) + "\n" + json.dumps({"type": "end", "blocks": count})
            with tempfile.TemporaryDirectory() as folder, self.assertRaises(pipeline.PipelineError) as exc:
                pipeline.stream_blocks([sys.executable, "-c", f"print({data!r});exit({code})"],
                                       Path(folder) / "blocks")
            self.assertIs(type(exc.exception), error)

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        self.world = self.root / "Monde Java"
        self.region = self.world / "dimensions" / "minecraft" / "overworld" / "region"
        self.region.mkdir(parents=True)
        self.out = self.root / "Ma scène.blend"

    def test_existing_scene_rejected(self):
        self.out.write_bytes(b"old")
        with self.assertRaises(pipeline.PipelineError):
            pipeline.checked_paths(self.world, self.out)
        self.assertEqual(self.out.read_bytes(), b"old")

    def test_output_inside_world_rejected_from_direct_region_argument(self):
        with self.assertRaises(pipeline.PipelineError):
            pipeline.checked_paths(self.region, self.world / "bad.blend")

    def test_inverted_and_out_of_range_bounds_rejected(self):
        for bounds in ((1, 0, 0, 0), (0, 0, 1_875_000, 0)):
            with self.assertRaises(pipeline.PipelineError):
                pipeline.checked_bounds(bounds)

    def test_publication_does_not_replace_a_competing_final_file(self):
        staged = self.root / "internal.blend"
        staged.write_bytes(b"new")
        self.out.write_bytes(b"other")
        with self.assertRaises(pipeline.PipelineError):
            pipeline.publish(staged, self.out)
        self.assertEqual(self.out.read_bytes(), b"other")
        self.assertEqual(staged.read_bytes(), b"new")

    def test_empty_crop_not_passed_to_blender(self):
        with patch.object(pipeline, "executable", return_value=self.root / "exe"), \
                patch.object(pipeline, "command", return_value='{"quads":0}') as cmd, \
                contextlib.redirect_stderr(io.StringIO()), \
                self.assertRaisesRegex(pipeline.PipelineError, "géométrie"):
            pipeline.convert(self.world, self.out, (0, 0, 0, 0), "g", "b")
        self.assertEqual(cmd.call_count, 1)
        self.assertFalse(self.out.exists())
        self.assertFalse(list(self.root.glob(".geonexis-studio-*")))

    def test_import_failure_cleans_temp_without_launching_gui(self):
        def fake_command(label, command, folder):
            if label == "Animatic Studio":
                command[3].write_text("fake crop for mocked test")
                return '{"quads":42}'
            self.assertEqual(label, "Blender")
            (folder / "scene.blend").write_bytes(b"partial")
            raise pipeline.PipelineError("simulated failure")

        with patch.object(pipeline, "executable", return_value=self.root / "exe"), \
                patch.object(pipeline, "command", side_effect=fake_command), \
                patch.object(pipeline, "launch_gui") as launch, \
                contextlib.redirect_stderr(io.StringIO()), \
                self.assertRaisesRegex(pipeline.PipelineError, "simulated failure"):
            pipeline.convert(self.world, self.out, (0, 0, 0, 0), "g", "b", True)
        launch.assert_not_called()
        self.assertFalse(self.out.exists())
        self.assertFalse(list(self.root.glob(".geonexis-studio-*")))

    def test_corrupt_scene_rejected_before_publication(self):
        self.out.write_bytes(b"fake")
        with self.assertRaises(pipeline.PipelineError):
            pipeline.verify_blend(self.out)

    def test_proxy_merge_flag_cannot_start_textured_export(self):
        with patch.object(pipeline, "convert_textured") as textured, \
                self.assertRaisesRegex(pipeline.PipelineError, "proxy"):
            pipeline.convert(self.world, self.out, (0, 0, 0, 0), "g", "b",
                             assets=self.root / "example.jar", no_merge_faces=True)
        textured.assert_not_called()
        self.assertFalse(self.out.exists())

    def test_cave_filter_cannot_start_textured_export(self):
        with patch.object(pipeline, "convert_textured") as textured, \
                self.assertRaisesRegex(pipeline.PipelineError, "proxy en un seul fichier"):
            pipeline.convert(self.world, self.out, (0, 0, 0, 0), "g", "b",
                             assets=self.root / "example.jar", hide_enclosed_caves=True)
        textured.assert_not_called()
        self.assertFalse(self.out.exists())

    def test_cave_cli_propagates_only_to_requested_proxy_mesh(self):
        captures = []

        def fake_command(label, command, folder):
            captures.append((label, command))
            if label == "Animatic Studio":
                command[3].write_text("fake crop for mocked test")
                return '{"quads":6}'
            (folder / "scene.blend").write_bytes(b"BLENDER fixture")
            return ('GEONEXIS_STUDIO {"meshes":1,"quads":6,"vertices":8,'
                    '"blender_version":"test","scene_preset":"raw"}')

        for enabled in (False, True):
            out = self.root / f"caves-{enabled}.blend"
            args = ["pipeline.py", str(self.world), str(out), "-1", "-1", "0", "0",
                    "--geonexis", "g", "--blender", "b", "--y-range=-8,24", "--no-merge-faces"]
            if enabled:
                args.append("--hide-enclosed-caves")
            output = io.StringIO()
            with patch.object(sys, "argv", args), \
                    patch.object(pipeline, "executable", return_value=self.root / "exe"), \
                    patch.object(pipeline, "command", side_effect=fake_command), \
                    contextlib.redirect_stderr(io.StringIO()), contextlib.redirect_stdout(output):
                self.assertEqual(pipeline.main(), 0)
            self.assertIs(json.loads(output.getvalue())["hide_enclosed_caves"], enabled)
            self.assertTrue(out.exists())
            expected = ["--cull", "--local-origin", "--y-range=-8,24"]
            if enabled:
                expected.append("--hide-enclosed-caves")
            self.assertEqual(captures[-2][1][-len(expected):], expected)
            self.assertNotIn("--hide-enclosed-caves", captures[-1][1])

    @unittest.skipUnless(BLENDER and CLI, "set GEONEXIS_BLENDER and GEONEXIS_BIN")
    def test_proxy_cave_filter_reopens_without_the_six_enclosed_faces(self):
        help_result = subprocess.run([CLI, "--help"], check=True, capture_output=True, timeout=10)
        if b"--hide-enclosed-caves" not in help_result.stdout + help_result.stderr:
            self.skipTest("Rust engine predates the enclosed caves filter")
        # A 6³ cube surrounded by air contains one isolated air voxel.
        spec = spec_from_file_location("geonexis_test_anvil", ROOT / "fixtures" / "generate_demo.py")
        nbt = module_from_spec(spec)
        spec.loader.exec_module(nbt)
        states = [int(3 <= x < 9 and 3 <= y < 9 and 3 <= z < 9 and (x, y, z) != (5, 5, 5))
                  for y in range(16) for z in range(16) for x in range(16)]
        words = [sum(states[i+j] << (j*4) for j in range(16))
                 for i in range(0, 4096, 16)]
        palette = nbt.nlist(10, [nbt.tag(8, "Name", nbt.nstring("minecraft:"+material)) + b"\0"
                                 for material in ("air", "stone")])
        blocks = nbt.tag(9, "palette", palette) + nbt.tag(12, "data", struct.pack(">i256Q", 256, *words)) + b"\0"
        section = nbt.tag(1, "Y", b"\0") + nbt.tag(10, "block_states", blocks) + b"\0"
        fields = b"".join(nbt.tag(3, key, struct.pack(">i", value))
                          for key, value in (("xPos", 0), ("zPos", 0), ("DataVersion", 3953)))
        data = zlib.compress(nbt.tag(10, "", fields + nbt.tag(9, "sections", nbt.nlist(10, [section])) + b"\0"))
        raw = bytearray(3*4096)
        struct.pack_into(">I", raw, 0, (2<<8) | 1)
        struct.pack_into(">IB", raw, 2*4096, len(data)+1, 2)
        raw[2*4096+5:2*4096+5+len(data)] = data
        region = self.region / "r.0.0.mca"
        region.write_bytes(raw)
        reports = []
        for enabled in (False, True):
            output = self.root / f"retained-cave-{not enabled}.blend"
            args = [sys.executable, str(STUDIO / "pipeline.py"), str(self.world), str(output),
                    "0", "0", "0", "0", "--geonexis", CLI, "--blender", BLENDER,
                    "--y-range=0,15", "--no-merge-faces"]
            if enabled:
                args.append("--hide-enclosed-caves")
            reports.append(json.loads(subprocess.run(args, check=True, capture_output=True, timeout=90).stdout))
            self.assertTrue(output.is_file())
            expected = 216 if enabled else 222
            check = f'import bpy; assert sum(len(o.data.polygons) for o in bpy.context.scene.objects if o.type == "MESH") == {expected}'
            subprocess.run([BLENDER, "-b", "--factory-startup", "--disable-autoexec",
                            str(output), "--python-exit-code", "1", "--python-expr", check],
                           check=True, timeout=60)
        self.assertEqual([r["quads"] for r in reports], [222, 216])
        self.assertEqual(region.read_bytes(), bytes(raw))

    def test_preset_flags_and_confirmation(self):
        self.assertEqual(pipeline.scene_preset_flags("raw"), [])
        self.assertEqual(pipeline.scene_preset_flags("isometric"), ["--scene-preset", "isometric"])
        pipeline.verify_scene_preset({}, "raw")
        with self.assertRaises(pipeline.PipelineError):
            pipeline.scene_preset_flags("unsupported")
        with self.assertRaises(pipeline.PipelineError):
            pipeline.verify_scene_preset({}, "preview")

    @unittest.skipUnless(BLENDER and CLI, "set GEONEXIS_BLENDER and GEONEXIS_BIN")
    def test_proxy_face_merging_preserves_exact_visible_face_footprint(self):
        subprocess.run([sys.executable, str(ROOT / "fixtures" / "generate_demo.py"),
                        str(self.world)], check=True)
        base = [sys.executable, str(STUDIO / "pipeline.py"), str(self.world)]
        args = ["-1", "-1", "0", "0", "--y-range=4,10", "--geonexis", CLI, "--blender", BLENDER]
        plain_path = self.root / "Faces visibles.blend"
        merged = json.loads(subprocess.run([*base, str(self.out), *args], check=True,
                                           capture_output=True, timeout=90).stdout)
        plain = json.loads(subprocess.run([*base, str(plain_path), *args, "--no-merge-faces",
                                          "--scene-preset", "isometric"],
                                          check=True, capture_output=True, timeout=90).stdout)
        self.assertIs(merged["merge_faces"], True)
        self.assertIs(plain["merge_faces"], False)
        self.assertEqual((merged["scene_preset"], plain["scene_preset"]), ("raw", "isometric"))
        self.assertGreater(plain["quads"], merged["quads"])
        self.assertEqual(merged["origin_xz"], plain["origin_xz"])
        # Expand each axis-aligned polygon into signed unit faces. Comparing
        # multisets catches changed silhouette, normals and hidden duplicates.
        check = """
import bpy, sys
from collections import Counter

def footprint(path):
    bpy.ops.wm.open_mainfile(filepath=path, load_ui=False)
    result = Counter()
    for obj in bpy.context.scene.objects:
        if obj.type != "MESH":
            continue
        mesh = obj.data
        for face in mesh.polygons:
            pts = [obj.matrix_world @ mesh.vertices[i].co for i in face.vertices]
            # OBJ import applies a floating-point 90-degree axis conversion.
            assert all(abs(n-round(n)) < 1e-4 for point in pts for n in point)
            lo, hi = [[round(fn(p[d] for p in pts)) for d in range(3)] for fn in (min, max)]
            fixed, = [d for d in range(3) if lo[d] == hi[d]]
            u, v = [d for d in range(3) if d != fixed]
            normal = (pts[1]-pts[0]).cross(pts[2]-pts[0])
            assert abs(normal[fixed]) > 0
            parity = 1 if normal[fixed] > 0 else -1
            assert abs(face.area - (hi[u]-lo[u]) * (hi[v]-lo[v])) < 1e-4
            for a in range(lo[u], hi[u]):
                for b in range(lo[v], hi[v]):
                    result[fixed, parity, lo[fixed], a, b] += 1
    return result

first = footprint(sys.argv[-2])
assert bpy.context.scene.camera is None
assert not any(obj.type == "LIGHT" for obj in bpy.context.scene.objects)
second = footprint(sys.argv[-1])
assert bpy.context.scene.camera is not None
assert bpy.context.scene.camera.data.type == "ORTHO"
assert any(obj.type == "LIGHT" for obj in bpy.context.scene.objects)
assert first and first == second, (first-second, second-first)
assert max(first.values()) == 1
"""
        subprocess.run([BLENDER, "-b", "--factory-startup", "--disable-autoexec",
                        "--python-exit-code", "1", "--python-expr", check, "--",
                        str(self.out), str(plain_path)], check=True, timeout=60)


if __name__ == "__main__":
    unittest.main()
