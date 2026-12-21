"""Exercise portable USD packages via Blender's production bridge."""
import hashlib
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest


BLENDER = os.getenv("GEONEXIS_BLENDER")
FLAGS = ["-b", "--factory-startup", "--disable-autoexec",
         "--offline-mode", "--python-exit-code", "1"]
STUDIO = Path(__file__).resolve().parents[1]
ROOT = STUDIO.parent
FIXTURE = """
import bpy, pathlib, sys
dest, mode = sys.argv[sys.argv.index("--")+1:]
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.unit_settings.system = "METRIC"
scene.unit_settings.scale_length = 1.0
scene["geonexis_compact"] = 1
scene["geonexis_quads"] = 599995 if mode == "face-budget" else 6
scene["geonexis_bounds_chunks"] = [0, 0, 0, 0]
scene["geonexis_world_origin_xyz"] = [101, 9, -64]
scene.frame_end = {"long": 601, "face-budget": 100}.get(mode, 3)
scene.render.fps = 30
for name in ("Background", "Foreground"):
    layer = bpy.data.collections.new("Animatic Studio " + name)
    scene.collection.children.link(layer)
tile = bpy.data.collections.new("Tile 0, 0")
layer.children.link(tile)
bpy.ops.mesh.primitive_cube_add(size=1)
cube = bpy.context.object
cube.name = "Ground"
tile.objects.link(cube)
scene.collection.objects.unlink(cube)

image = bpy.data.images.new("Color", width=2, height=2, alpha=True)
image.pixels = [0.2, 0.4, 0.6, 1.0] * 4
image.filepath_raw = str(pathlib.Path(dest).with_suffix(".png"))
image.file_format = "PNG"
image.save()
if mode != "external":
    image.pack()
mat = bpy.data.materials.new("Paint")
mat.use_nodes = True
nodes = mat.node_tree.nodes
tex = nodes.new("ShaderNodeTexImage")
tex.image = image
mat.node_tree.links.new(tex.outputs["Color"], nodes.get("Principled BSDF").inputs["Base Color"])
cube.data.materials.append(mat)

actor = bpy.data.objects.new("Actor", None)
actor["gx_entity_id"] = "minecraft:cow"
scene.collection.objects.link(actor)
actor.location = (3.0, -4.0, 2.0)
actor.keyframe_insert("location", frame=1)
actor.location.x = 5.0
actor.keyframe_insert("location", frame=3)
gear = bpy.data.objects.new("Equipment", cube.data)
scene.collection.objects.link(gear)
gear.parent = actor
gear.location = (0.25, 0.5, 0.75)

if mode == "instances":
    originals = bpy.data.collections.new("Prototype")
    prototype = bpy.data.objects.new("Shared Mesh", cube.data)
    originals.objects.link(prototype)
    for i, x in enumerate((-3, -6)):
        obj = bpy.data.objects.new("Repeat " + str(i), None)
        obj.instance_type = "COLLECTION"
        obj.instance_collection = originals
        obj.location = (x, 0, 0)
        scene.collection.objects.link(obj)
scene.frame_set(2)
bpy.ops.wm.save_as_mainfile(filepath=dest)
"""
CHECK_ANIMATION = """
from pxr import Sdf, Usd, UsdGeom
import bpy, pathlib, sys
path, animated = sys.argv[sys.argv.index("--")+1:]
shot = Usd.Stage.Open(str(pathlib.Path(path).with_name("shot.usda")), load=Usd.Stage.LoadNone)
root = shot.GetDefaultPrim()
assert root.HasPayload() and not root.IsLoaded()
root.Load()
assert root.IsLoaded() and not shot.GetCompositionErrors()
options = root.GetVariantSets().GetVariantSet("content")
assert options.GetVariantSelection() == "full"
shot.SetEditTarget(shot.GetSessionLayer())
for mode, visible in (("terrain", (False,True,True)), ("entities", (True,False,False)),
                      ("foreground", (True,True,False)), ("background", (True,False,True)),
                      ("full", (True,True,True))):
    assert options.SetVariantSelection(mode)
    actual = tuple(UsdGeom.Imageable(root.GetChild(name)).ComputeVisibility() != "invisible"
                   for name in ("Actor", "Animatic_Studio_Foreground", "Animatic_Studio_Background"))
    assert actual == visible, (mode, actual)
root.Unload()
assert not root.IsLoaded()
stage = Usd.Stage.Open(path)
actor = stage.GetPrimAtPath("/Geonexis/Actor")
gear = stage.GetPrimAtPath("/Geonexis/Actor/Equipment")
assert actor and gear
if animated == "yes":
    for frame, x in ((1, 3.25), (2, 4.25), (3, 5.25)):
        coord = UsdGeom.XformCache(frame).GetLocalToWorldTransform(gear).ExtractTranslation()
        assert tuple(coord) == (x, -3.5, 2.75), (frame, coord)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    assert bpy.ops.wm.usd_import(filepath=path, set_frame_range=True) == {"FINISHED"}
    actor = bpy.context.scene.objects["Actor"]
    equipment, = [child for child in actor.children if child.type == "MESH"]
    for frame, x in ((1, 3.25), (2, 4.25), (3, 5.25)):
        bpy.context.scene.frame_set(frame)
        obj = equipment.evaluated_get(bpy.context.evaluated_depsgraph_get())
        coord = tuple(obj.matrix_world.translation)
        assert all(abs(a - b) < 1e-5 for a, b in zip(coord, (x, -3.5, 2.75))), (frame, coord)
else:
    coord = UsdGeom.XformCache(Usd.TimeCode.Default()).GetLocalToWorldTransform(gear).ExtractTranslation()
    assert tuple(coord) == (4.25, -3.5, 2.75), coord
"""

CHECK_WINDOWS_PUBLISH = """
import os, pathlib, runpy, sys
from unittest.mock import patch
script, root = sys.argv[sys.argv.index("--")+1:]
if os.name == "nt":
    module = runpy.run_path(script)
    class LockedStage:
        tries = 0
        def rename(self, target):
            self.tries += 1
            if self.tries < 3:
                error = PermissionError("test temporary sharing violation")
                error.winerror = 32
                raise error
    stage = LockedStage()
    dest = pathlib.Path(root) / "publish"
    with patch.object(module["time"], "sleep") as pause:
        module["publish"](stage, dest)
        assert stage.tries == 3 and pause.call_count == 2
        stage.tries = 0
        dest.mkdir()
        try:
            module["publish"](stage, dest)
        except PermissionError:
            assert stage.tries == 1 and pause.call_count == 2
        else:
            raise AssertionError("an existing destination must stop publication")
"""


@unittest.skipUnless(BLENDER, "requires Blender with OpenUSD")
class UsdTests(unittest.TestCase):
    def run_blender(self, *args, ok=True, cwd=ROOT):
        proc = subprocess.run([BLENDER, *FLAGS, *map(str, args)], cwd=cwd,
                              capture_output=True, encoding="utf-8", errors="replace", timeout=100)
        self.assertEqual(proc.returncode == 0, ok, proc.stdout + proc.stderr)
        return proc.stdout + proc.stderr

    def make_fixture(self, directory, mode):
        src = directory / (mode + ".blend")
        self.run_blender("--python-expr", FIXTURE, "--", src, mode)
        return src

    def export(self, src, dest, animation=False, ok=True, materialx=False):
        args = ["--animation"] if animation else []
        if materialx:
            args.append("--materialx")
        out = self.run_blender("--python", STUDIO / "export_usd.py", "--", src, dest, *args, ok=ok)
        if ok:
            return json.loads(next(line.removeprefix("GEONEXIS_USD ") for line in out.splitlines()
                                   if line.startswith("GEONEXIS_USD ")))
        self.assertNotIn("GEONEXIS_USD ", out)
        return out

    def test_static_and_animated_roundtrip(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            source = self.make_fixture(root, "instances")
            original = hashlib.sha256(source.read_bytes()).hexdigest()
            for animation in (False, True):
                with self.subTest(animation=animation):
                    dest = root / ("animated" if animation else "static")
                    report = self.export(source, dest, animation, materialx=animation)
                    self.assertGreater(report["instances"], 0)
                    self.assertEqual(report["textures"], 1)
                    self.assertEqual(report["animated_prims"] > 0, animation)
                    self.assertEqual(report["materialx"], animation)
                    self.assertEqual(report["materialx_outputs"] > 0, animation)
                    moved = dest.with_name(dest.name + "-relocated")
                    dest.rename(moved)
                    copied, = (moved / "textures").glob("*.png")
                    self.assertEqual(copied.read_bytes(), source.with_suffix(".png").read_bytes())
                    check = self.run_blender("--python", ROOT/"benchmarks/check_usd.py", "--",
                                              moved, "--source", source)
                    data = json.loads(next(line.removeprefix("GX_USD_ROUNDTRIP ")
                                           for line in check.splitlines() if line.startswith("GX_USD_ROUNDTRIP ")))
                    self.assertEqual(data["faces"], 24)
                    self.assertEqual(data["textures"], 1)
                    self.run_blender("--python-expr", CHECK_ANIMATION, "--",
                                     moved / "scene.usdc", "yes" if animation else "no")
            self.assertEqual(hashlib.sha256(source.read_bytes()).hexdigest(), original)

    @unittest.skipUnless(os.name == "nt", "Windows sharing violations")
    def test_windows_publish_retries_without_overwriting(self):
        with tempfile.TemporaryDirectory() as temp:
            self.run_blender("--python-expr", CHECK_WINDOWS_PUBLISH, "--",
                             STUDIO / "export_usd.py", temp)

    def test_simultaneous_exports_publish_once(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            source = self.make_fixture(root, "parallel")
            dest = root / "export"
            args = [BLENDER, *FLAGS, "--python", STUDIO / "export_usd.py", "--", source, dest]
            def attempt():
                return subprocess.run(args, cwd=ROOT, timeout=100, capture_output=True)

            with ThreadPoolExecutor(max_workers=2) as pool:
                results = [job.result() for job in [pool.submit(attempt), pool.submit(attempt)]]
            self.assertEqual(sum(p.returncode == 0 for p in results), 1, results)
            self.assertEqual(sum(b"GEONEXIS_USD " in p.stdout for p in results), 1)
            self.assertTrue((dest / "scene.usdc").is_file())
            self.assertTrue((dest / "settings.json").is_file())
            self.assertFalse(list(root.glob(".gx-usd-*")))

    def test_rejects_external_resources_existing_path_and_large_timeline(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            source = self.make_fixture(root, "external")
            dest = root / "export"
            self.assertIn("PNG embarquées", self.export(source, dest, ok=False))
            self.assertFalse(dest.exists())
            dest.mkdir()
            marker = dest / "keep.txt"
            marker.write_text("unchanged", encoding="utf8")
            self.export(source, dest, ok=False)
            self.assertEqual(list(dest.iterdir()), [marker])
            self.assertEqual(marker.read_text(encoding="utf8"), "unchanged")
            protected = root / "world"
            protected.mkdir()
            (protected / "level.dat").touch()
            self.assertIn("hors de la sauvegarde", self.export(source, protected / "export", ok=False))
            long_source = self.make_fixture(root, "long")
            self.assertIn("Réduis la durée", self.export(long_source, root / "long-output", True, ok=False))
            self.assertFalse((root / "long-output").exists())
            dense = self.make_fixture(root, "face-budget")
            self.assertIn("Réduis la durée", self.export(dense, root / "dense-output", True, ok=False))
            self.assertFalse((root / "dense-output").exists())
            self.assertFalse(list(root.glob(".gx-usd-*")))
