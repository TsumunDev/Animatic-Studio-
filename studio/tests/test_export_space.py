"""Check the compact exporter without filling a real volume."""
import os
import sys
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from compact_recovery import io_path, require_free_space


class ExportSpaceTests(unittest.TestCase):
    @unittest.skipUnless(os.name == "nt", "Windows extended paths")
    def test_long_local_staging_path_is_extended_only_once(self):
        root = Path("C:/scene")
        deep = root / ("a" * 170) / "takes" / ("b" * 64) / "work"
        self.assertEqual(root, io_path(root))
        self.assertEqual(str(io_path(deep)), "\\\\?\\" + str(deep))
        self.assertEqual(io_path(io_path(deep)), io_path(deep))
        self.assertEqual(io_path(Path(deep.name)), Path(deep.name))
        share = Path("//server/share") / ("x" * 200)
        self.assertEqual(io_path(share), share)

    @patch("compact_recovery.shutil.disk_usage")
    def test_scratch_floor_and_inaccessible_output(self, usage):
        for size in (0, 8 * 1024**2 - 1):
            usage.return_value = SimpleNamespace(free=size)
            with self.assertRaisesRegex(ValueError, "8 Mio"):
                require_free_space(Path.cwd())
        usage.return_value = SimpleNamespace(free=8 * 1024**2)
        require_free_space(Path.cwd())
        usage.side_effect = OSError()
        with self.assertRaisesRegex(ValueError, "vérifier"):
            require_free_space(Path.cwd())
