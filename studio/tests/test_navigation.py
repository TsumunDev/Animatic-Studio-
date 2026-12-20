"""Exercise the actual embedded launcher with a stand-in for Blender's UI."""
from pathlib import Path
import runpy
import sys
import unittest
from unittest.mock import MagicMock, patch


class NavigationTests(unittest.TestCase):
    def setUp(self):
        bpy = MagicMock()
        bpy.types.Operator = object
        with patch.dict(sys.modules, {"bpy": bpy}):
            self.launch = runpy.run_path(str(Path(__file__).parents[1] / "blender_navigation.py"))

    def test_batch_respects_margin_and_end(self):
        choose = self.launch["next_batch"]
        mib = 1024**2
        costs = [300*mib] * 24
        self.assertEqual(choose(24, 0, 8000*mib, costs), 1)
        self.assertEqual(choose(24, 1, 8000*mib, costs), 3)
        self.assertEqual(choose(24, 4, 8000*mib, costs), 2)
        self.assertEqual(choose(24, 4, 3500*mib, costs), 1)
        self.assertEqual(choose(24, 4, 3300*mib, costs), 0)
        self.assertEqual(choose(24, 4, None, costs), 1)
        self.assertEqual(choose(24, 23, 8000*mib, costs), 1)
        if sys.platform == "win32":
            self.assertGreater(self.launch["available_ram"](), 0)

    def test_escape_and_double_cleanup(self):
        op = self.launch["GX_OT_navigate"]()
        op.handle, op.timer = object(), object()
        context, event = MagicMock(), MagicMock()
        event.type = "ESC"
        self.assertEqual(op.modal(context, event), {"CANCELLED"})
        op.cancel(context)
        context.window_manager.event_timer_remove.assert_called_once_with(op.timer)
