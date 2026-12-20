"""Portable replay identity tests and an opt-in Blender publication failure."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch
import zipfile

STUDIO = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(STUDIO))
import compact_recovery as recovery


class RecoveryTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        engine = root / "engine"
        engine.write_bytes(b"engine")
        self.archive = root / "client.jar"
        self.write_archive(b"client")
        self.pack = root / "pack"
        self.model = self.pack / "assets/example/models/block/a.json"
        self.model.parent.mkdir(parents=True)
        self.model.write_bytes(b"123")
        self.args = SimpleNamespace(geonexis=engine, assets=self.archive, pack=[self.pack],
                                    origin=[0, 0, 0], scene_preset="raw", focus=False,
                                    foreground=[], rules=None, y_range=None, bounds=[-1, 0, 0, 0],
                                    xz_range=None,
                                    side=1, no_fusion=False, no_fusion_texture=[])

    def write_archive(self, data):
        with zipfile.ZipFile(self.archive, "w") as archive:
            archive.writestr("version.json", data)

    def key(self):
        return recovery.recovery_context(self.args, lambda: None)

    def test_content_and_names_not_timestamps(self):
        before = self.key()
        old = self.model.stat()
        self.model.write_bytes(b"456")
        os.utime(self.model, ns=(old.st_atime_ns, old.st_mtime_ns))
        self.assertNotEqual(before, self.key())
        self.model.write_bytes(b"123")
        (self.pack / "notes.txt").write_bytes(b"unrelated")
        self.assertEqual(before, self.key())
        other = self.model.rename(self.model.with_name("b.json"))
        self.assertNotEqual(before, self.key())
        other.unlink()
        self.assertNotEqual(before, self.key())

    def test_archive_pack_order_and_fusion(self):
        before = self.key()
        self.write_archive(b"change")
        self.assertNotEqual(before, self.key())
        self.args.pack.append(self.archive)
        ordered = self.key()
        self.args.pack.reverse()
        self.assertNotEqual(ordered, self.key())
        self.args.pack.reverse()
        self.args.no_fusion_texture = ["minecraft:block/stone"]
        self.assertNotEqual(ordered, self.key())

    def test_biome_overrides_invalidate_replay(self):
        before = self.key()
        data = self.pack / "data/demo/worldgen"
        data.mkdir(parents=True)
        (data / "other.json").write_text("{}")
        self.assertEqual(self.key(), before)
        file = data / "biome/river.json"
        file.parent.mkdir()
        file.write_text('{"effects":{"water_color":"#408020"}}')
        changed = self.key()
        self.assertNotEqual(changed, before)
        file.write_text('{"effects":{"water_color":"#204080"}}')
        self.assertNotEqual(changed, self.key())

    def test_bounds_and_cancellation(self):
        with patch.object(recovery, "MAX_ARCHIVE_ENTRIES", 2), self.assertRaises(ValueError):
            self.key()
        with patch.object(recovery, "MAX_ARCHIVE_BYTES", 512), self.assertRaises(ValueError):
            self.model.write_bytes(bytes(513))
            self.key()

        def cancel():
            raise InterruptedError

        with self.assertRaises(InterruptedError):
            recovery.recovery_context(self.args, cancel)

    def test_exact_bounds_are_part_of_recovery_identity(self):
        uncropped = self.key()
        self.args.xz_range = [-2, 0, 1, 2]
        cropped = self.key()
        self.assertNotEqual(cropped, uncropped)
        self.args.xz_range = [-1, 0, 1, 2]
        self.assertNotEqual(self.key(), cropped)
        self.args.xz_range = [-2, 0, 1, 2]
        self.assertEqual(self.key(), cropped)
        self.args.xz_range = None
        self.assertEqual(self.key(), uncropped)

    def test_no_following_directory_links(self):
        link = self.pack / "assets/loop"
        if os.name == "nt":
            # Junctions exercise the reparse-point guard without admin rights.
            import _winapi
            _winapi.CreateJunction(str(self.pack), str(link))
            self.addCleanup(link.rmdir)
        else:
            link.symlink_to(self.pack, target_is_directory=True)
        with self.assertRaises(ValueError):
            self.key()


class BlenderRecoveryTests(unittest.TestCase):
    @unittest.skipUnless(all(os.getenv(k) for k in (
        "GEONEXIS_BLENDER", "GEONEXIS_BIN", "GEONEXIS_TEST_CLIENT_JAR")),
        "requires Blender, the engine and a Minecraft client JAR")
    def test_disk_full_at_publication_then_resume_all(self):
        # Inject ENOSPC only in the final rename/link of the disposable scene.
        # The real engine, pack resolver, save, reopen and retry are unchanged.
        fail_publish = """
import errno, os, runpy, sys
from pathlib import Path
from unittest.mock import patch
bridge = Path(sys.argv[sys.argv.index('--') - 1])
sys.path.insert(0, str(bridge.parent))
import pipeline
publish = pipeline.publish
def fail(source, target):
    assert source.is_file() and source.stat().st_size
    with patch.object(os, 'rename' if os.name == 'nt' else 'link',
                      side_effect=OSError(errno.ENOSPC, 'simulated full volume')):
        publish(source, target)
pipeline.publish = fail
runpy.run_path(str(bridge), run_name='__main__')
"""
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            world, work, scene = root / "world", root / "work", root / "out.blend"
            work.mkdir()
            subprocess.run([sys.executable, str(STUDIO.parent / "fixtures/generate_demo.py"),
                            str(world)], check=True, timeout=30)
            prefix = [os.environ["GEONEXIS_BLENDER"], "-b", "--factory-startup",
                      "--disable-autoexec", "--offline-mode", "--python-exit-code", "1"]
            bridge = str(STUDIO / "blender_compact.py")
            args = ["--", str(world), str(scene), "-1", "-1", "0", "0", "--side", "1",
                    "--geonexis", os.environ["GEONEXIS_BIN"], "--work", str(work),
                    "--assets", os.environ["GEONEXIS_TEST_CLIENT_JAR"]]
            failed = subprocess.run([*prefix, "--python-expr", fail_publish, bridge, *args],
                                    capture_output=True, timeout=120)
            self.assertNotEqual(failed.returncode, 0)
            self.assertIn(b"GX_STORAGE_FULL", failed.stdout.splitlines(), failed.stderr[-1024:])
            self.assertFalse(scene.exists())
            self.assertFalse(list(root.glob(".gx-*")))
            self.assertEqual(len(list(work.glob("gx2-*/*.mesh"))), 4)
            retry = subprocess.run([*prefix, "--python", bridge, *args],
                                   capture_output=True, check=True, timeout=120)
            report = next(json.loads(line.split(b" ", 1)[1]) for line in retry.stdout.splitlines()
                          if line.startswith(b"GEONEXIS_COMPACT "))
            self.assertEqual(report["resumed"], 4)
            self.assertTrue(scene.is_file())
            self.assertEqual(list(work.iterdir()), [])
