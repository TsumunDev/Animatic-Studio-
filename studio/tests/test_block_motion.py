"""Verify separately exported plants in Blender and after reopening the scene."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]
BLENDER = os.getenv("GEONEXIS_BLENDER")
ENGINE = os.getenv("GEONEXIS_BIN")
CLIENT = os.getenv("GEONEXIS_TEST_CLIENT_JAR")


def _check_fixture(scene, source):
    import bpy
    from mathutils import Vector
    sys.path.insert(0, str(source / "studio"))
    from block_motion import animate

    def plant(name, ident, xyz, mesh=None):
        if mesh is None:
            mesh = bpy.data.meshes.new(name)
            mesh.from_pydata([(-0.3, 0, -0.5), (0.3, 0, -0.5), (0.15, 0, 0.45), (-0.15, 0, 0.45)],
                             [], [(0, 1, 2, 3)])
        ob = bpy.data.objects.new(name, mesh)
        ob.location = (xyz[0]+0.5, 0.5-xyz[2], xyz[1]+0.5)
        scene.collection.objects.link(ob)
        if ident:
            ob["geonexis_block_id"] = ident
            ob["geonexis_xyz"] = xyz
        return ob

    a = plant("Fern A", "minecraft:fern", [-1, 0, 0])
    b = plant("Fern B", "minecraft:fern", [0, 0, -1], a.data)
    undecorated = plant("Terrain", None, [2, 0, 0], a.data)
    stone = plant("Stone", "minecraft:stone", [3, 0, 0])
    leaves = plant("Leaves", "minecraft:oak_leaves", [4, 0, 0])
    mod = plant("Fern Mod", "mod:fern", [5, 0, 0])
    bpy.context.view_layer.update()
    mesh = undecorated.data
    for bad in ((0, 96, 24), (1, 1, 24), (1, 24001, 24), (1, 96, 121)):
        try:
            animate(scene, *bad)
        except ValueError:
            pass
        else:
            raise AssertionError("invalid animation settings accepted")
    assert not bpy.data.actions and a.data == mesh and b.data == mesh

    extra = plant("Dense fern", "minecraft:fern", [-2, 0, 0], mesh)
    try:
        animate(scene, 1, 24000, 1)
    except ValueError:
        pass
    else:
        raise AssertionError("key budget exceeded")
    bpy.data.objects.remove(extra, do_unlink=True)
    assert not bpy.data.actions and a.data == mesh and b.data == mesh

    shifted = plant("Fern shifted origin", "minecraft:fern", [-1, 0, 0], mesh)
    shifted.location.x += 32
    assert animate(scene, 1, 97, 24) == 3
    assert a.data != mesh and b.data != mesh and undecorated.data == mesh
    assert all(not ob.animation_data for ob in (undecorated, stone, leaves, mod))
    for ob in (a, b):
        assert ob.data.vertices[0].co.z == 0
        assert ob.location.z == 0
    scene.frame_start, scene.frame_end, scene.render.fps = 1, 97, 24
    scene.render.fps_base = 1
    scene.frame_set(1)
    assert (a.matrix_world @ Vector((0, 0, 0)) - a.location).length < 1e-5
    before = tuple(a.rotation_euler)
    assert tuple(b.rotation_euler) != before
    assert tuple(shifted.rotation_euler) == before
    scene.frame_set(13)
    assert tuple(a.rotation_euler) != before
    assert tuple(shifted.rotation_euler) == tuple(a.rotation_euler)
    for ob in (a, b):
        for vertex in ob.data.vertices:
            world = ob.matrix_world @ vertex.co
            assert all(lo <= n <= hi for n, lo, hi in zip(world, ob["gx_min"], ob["gx_max"]))
    scene.frame_set(97)
    assert tuple(a.rotation_euler) == before
    return before


def _verify(scene, before):
    a, b = [scene.objects[name] for name in ("Fern A", "Fern B")]
    assert a.animation_data.action and b.animation_data.action
    scene.frame_set(1)
    assert all(abs(n-ref) < 1e-7 for n, ref in zip(a.rotation_euler, before))
    scene.frame_set(13)
    assert tuple(a.rotation_euler) != tuple(before) != tuple(b.rotation_euler)


@unittest.skipUnless(BLENDER, "requires Blender")
class BlockMotionTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.temp = Path(tmp.name)
        self.blender = [BLENDER, "-b", "--factory-startup", "--disable-autoexec",
                        "--offline-mode", "--python-exit-code", "1"]

    def blender_run(self, *args):
        p = subprocess.run([*self.blender, *args], capture_output=True,
                           text=True, errors="replace", timeout=120)
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)

    def test_motion_and_reopen(self):
        out = self.temp / "wind.blend"
        script = ["--python", __file__, "--"]
        self.blender_run(*script, "fixture", out)
        self.blender_run(out, *script, "reopen", out)

    @unittest.skipUnless(ENGINE and CLIENT, "requires the compact engine and client assets")
    def test_bakes_real_separate_geometry(self):
        from json import dumps

        # A small custom dimension with both fern and poppy in one chunk.
        fixture = self.temp / "terrain"
        sys.path.insert(0, str(ROOT / "fixtures"))
        try:
            from generate_demo import create_dimension, nlist, nstring, tag
        finally:
            sys.path.pop(0)
        from struct import pack
        from zlib import compress

        def chunk(cx, cz, _):
            names = ("air", "fern", "poppy", "stone")
            palette = nlist(10, [tag(8, "Name", nstring("minecraft:" + k)) + b"\0" for k in names])
            words = [0] * 256
            if (cx, cz) == (0, 0):
                words[0] = 0x321
            values = pack(">i256Q", len(words), *words)
            sec = tag(1, "Y", b"\0") + tag(10, "block_states", tag(9, "palette", palette)
                                             + tag(12, "data", values) + b"\0") + b"\0"
            nbt = tag(3, "DataVersion", pack(">i", 3953)) + tag(3, "xPos", pack(">i", cx)) \
                + tag(3, "zPos", pack(">i", cz)) + tag(9, "sections", nlist(10, [sec])) + b"\0"
            data = compress(tag(10, "", nbt))
            return pack(">I", len(data) + 1) + b"\x02" + data

        create_dimension(fixture / "region", 1, 0, chunk)
        out = self.temp / "terrain.blend"
        self.blender_run("--python", ROOT/"studio/blender_compact.py", "--", fixture, out, "0", "0", "0", "0",
                         "--geonexis", ENGINE, "--assets", CLIENT, "--rules", "split:fern,poppy",
                         "--y-range=0,0")
        # The compact entry point produces the block ID and integer coordinate
        # on each separated mesh. Validate activation against these real objects.
        action = (
            "import bpy,sys; "
            f"sys.path.insert(0,{dumps(str(ROOT / 'studio'))}); "
            "from block_motion import animate; "
            "s=bpy.context.scene; assert animate(s,1,97,24)==2; "
            "assert sorted(o.get('geonexis_block_id') for o in s.objects if o.animation_data)"
            "==['minecraft:fern','minecraft:poppy']; "
            "s.frame_set(5); assert any(abs(o.rotation_euler.x)>1e-6 for o in s.objects if o.animation_data)"
        )
        self.blender_run(out, "--python-expr", action)


if __name__ == "__main__":
    if "bpy" in sys.modules:
        import bpy
        mode, path = sys.argv[sys.argv.index("--") + 1:]
        scene = bpy.context.scene
        if mode == "fixture":
            bpy.ops.wm.read_factory_settings(use_empty=True)
            scene = bpy.context.scene
            scene["rest"] = _check_fixture(scene, ROOT)
            bpy.ops.wm.save_as_mainfile(filepath=path, check_existing=False)
        else:
            _verify(scene, scene["rest"])
    else:
        unittest.main()
