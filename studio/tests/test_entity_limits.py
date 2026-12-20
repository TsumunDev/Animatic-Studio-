"""Contract tests independent of the installed Blender and Java client."""
import sys
import unittest
from pathlib import Path
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import compact_entities
import entity_motion


class Limits(unittest.TestCase):
    def test_bad_data(self):
        blank = dict(flags={}, state={}, transform=None, dyes={})
        compact_entities.validate_model(blank)
        tr = dict(matrix=None, left_rotation=None, right_rotation=None,
                  translation=None, scale=None)
        for field in [dict(mob={"baby": 1}), dict(mob={"variant": "minecraft:../bad"}),
                      dict(mob={"color": True}), dict(mob={"color": 16}),
                      dict(mob={"sheared": "false"}), dict(mob={"name": "unfiltered"}),
                      dict(flags={"small": 1}), dict(state={"facing": "../bad"}),
                      dict(state={str(k): "x" for k in range(17)}),
                      dict(trims={"head": ["minecraft:../x", "minecraft:gold"]}),
                      dict(trims={"bad": ["minecraft:sentry", "minecraft:gold"]}),
                      dict(dyes={"head": True}), dict(dyes={"legs": 0x1000000}),
                      dict(transform=dict(tr, scale=[1, 257, 1])),
                      dict(transform=dict(tr, matrix=[float("nan")] * 16))]:
            with self.subTest(field=field), self.assertRaises(ValueError):
                compact_entities.validate_model({**blank, **field})

    def test_motion_budget(self):
        a = SimpleNamespace(entity_models=True, entity_types="item,armor_stand",
                            motion="item,armor_stand", timeline=[1, 97, 24])
        entity_motion.validate(a)
        row = dict(id="minecraft:armor_stand")
        entity_motion.budget(a, [row] * 642)
        with self.assertRaises(ValueError):
            entity_motion.budget(a, [row] * 643)
        for name, timeline in (("item,item", [1, 20, 1]), ("item", [1, 1, 24]),
                               ("plants", [0, 100, 24]), ("item", [1, 2, 121]),
                               ("armor_stand", [1, 24001, 30]), ("unknown", [1, 97, 24])):
            a.motion, a.timeline = name, timeline
            with self.subTest(name=name, timeline=timeline), self.assertRaises(ValueError):
                entity_motion.validate(a)

    def test_rig_budgets_and_modes(self):
        a = SimpleNamespace(entity_models=True, entity_types="cow,spider",
                            motion=None, timeline=None)
        entity_motion.validate(a)
        row = dict(id="minecraft:spider")
        entity_motion.budget(a, [row] * 256)
        with self.assertRaises(ValueError):
            entity_motion.budget(a, [row] * 257)
        for mode, span in (("walk,idle",49), ("walk",2), ("idle,idle",49)):
            a.motion, a.timeline = mode, (1,span,24)
            with self.assertRaises(ValueError):
                entity_motion.validate(a)
        a.motion, a.timeline = "walk", (1,49,24)
        entity_motion.validate(a)
        entity_motion.budget(a, [row] * 145)
        with self.assertRaises(ValueError):
            entity_motion.budget(a, [row] * 146)
        a.entity_types, a.motion = "item", "idle"
        with self.assertRaises(ValueError):
            entity_motion.validate(a)
