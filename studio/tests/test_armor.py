"""Check geometry independently of lighting, Blender and the selected client."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import entity_armor as armor


class Equipment(unittest.TestCase):
    def test_six_sides_and_symmetry(self):
        for slot, (_, parts) in armor.SLOTS.items():
            for part, _, size, net in parts:
                with self.subTest(slot=slot, part=part):
                    basic = list(armor.shell(size, net, False, None, None, 0))
                    mirror = list(armor.shell(size, net, True, None, None, 0))
                    self.assertEqual(len(basic), 6)
                    self.assertEqual(len(mirror), 6)
                    for (left, uv, _), (right, flipped, _) in zip(basic, mirror):
                        self.assertEqual(tuple((-x,y,z) for x,y,z in left), right[::-1])
                        self.assertEqual(uv, flipped[::-1])
                        self.assertTrue(all(0 <= n <= 1 for pair in uv for n in pair))
                        self.assertEqual(len(set(uv)), 4)

    def test_cutout_is_geometry(self):
        _, _, size, net = armor.SLOTS["head"][1][0]
        self.assertFalse(list(armor.shell(size, net, False, None, set(), 0)))
        # Two adjacent cells form one continuous front and six exposed edges.
        mask = {(8,8), (9,8)}
        faces = list(armor.shell(size, net, False, None, mask, 0))
        self.assertEqual(len(faces), 7)
        self.assertEqual(sum(len(set(uv)) == 1 for _,uv,_ in faces), 6)
        self.assertTrue(all(z > 0 for points,_,_ in faces for _,_,z in points))
        overlay = list(armor.shell(size, net, False, None, mask, 1))
        self.assertEqual(len(overlay), 1)
        self.assertLess(overlay[0][0][0][1], faces[0][0][0][1])

    def test_no_rim_along_shared_panel_edge(self):
        _, _, size, net = armor.SLOTS["head"][1][0]
        faces = list(armor.shell(size, net, False, None, {(7,8), (8,8)}, 0))
        self.assertEqual(len(faces), 8)
        self.assertTrue(all(len(set(points)) == 4 for points,_,_ in faces))
