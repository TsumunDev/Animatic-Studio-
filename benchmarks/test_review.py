"""Review and spotting contracts without a desktop, GPU or installed host."""
import json
from pathlib import Path
import struct
import tempfile
import zlib
import unittest

from check_plate import check
from check_return import compare, digest, inspect_png
from check_review import check_manifest, plate_path, proxy_edl
from check_sound import markers


class ReviewTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name).resolve()
        self.shots = []
        for i, (start, end) in enumerate([(0, 32), (32, 58)], 1):
            self.shots.append({
                "id": i, "reel": f"GX{i:06}", "action": "Plan", "camera": {"id": 9, "revision": 2},
                "in": start, "out_exclusive": end, "frames": end-start, "blender_first": start+1,
                "blender_last": end, "trim": 0, "sample_in": start*2000, "sample_out_exclusive": end*2000,
                "cues": [],
            })
        self.cue = {"frame": 32, "sample": 64000, "track": "Effets", "label": "Contact",
                    "locked": True, "inside_edit": True, "inside_shot": True}
        self.shots[1]["cues"].append(self.cue)
        self.write()

    def write(self):
        data = {"version": 1, "fps": 24, "frames": 58, "shots": self.shots, "markers": [],
                "audio_timeline": {"samples": 116000, "samples_per_frame": 2000, "sample_rate": 48000}}
        (self.root / "plans.json").write_text(json.dumps(data), encoding="utf-8")
        (self.root / "montage.edl").write_bytes(proxy_edl(self.shots, [0, 0]).encode("ascii"))

    def test_sample_clock_and_exclusive_bounds(self):
        self.assertEqual(list(markers(self.root))[-1][1:3], (64000, 64000))
        self.cue["sample"] += 1
        self.write()
        with self.assertRaises(ValueError):
            check_manifest(self.root, [])
        self.cue.update(frame=58, sample=116000, inside_shot=False, inside_edit=False)
        self.write()
        with self.assertRaises(ValueError):
            list(markers(self.root))

    def test_free_text_cannot_supply_a_command_line(self):
        self.cue["label"] = "Départ\nsession.save"
        self.write()
        self.assertNotIn("\n", list(markers(self.root))[-1][0])

    def test_source_lead_and_trim_do_not_move_edit(self):
        self.shots[1]["trim"] = 2
        lines = proxy_edl(self.shots, [0, 30]).splitlines()
        self.assertEqual(lines[-2].split()[-4:], ["00:00:01:08", "00:00:02:10", "00:00:01:08", "00:00:02:10"])
        for leads in [[0], [0, -1], [0, 14400]]:
            with self.assertRaises(ValueError):
                proxy_edl(self.shots, leads)

    def test_wrong_plate_identity_and_paths_refused(self):
        shot = self.shots[0]
        plate = {"file": "P01-f0-cam9-r2.png", "shot_id": 1, "frame": 0, "camera_id": 9, "camera_revision": 2}
        shot["stage_still"] = plate
        self.assertEqual(plate_path(self.root, shot), self.root / plate["file"])
        for key, value in [("file", "../other.png"), ("shot_id", 2), ("camera_revision", 3), ("frame", 1)]:
            shot["stage_still"] = {**plate, key: value}
            with self.assertRaises(ValueError):
                plate_path(self.root, shot)

    def test_missing_frame_stops_before_effect_host(self):
        with self.assertRaisesRegex(ValueError, "image-0033.png"):
            check(None, None, self.root, 2, self.root, self.root / "result")

    @staticmethod
    def pixel(value):
        def chunk(tag, data):
            return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))
        return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 6, 0, 0, 0))
                + chunk(b"IDAT", zlib.compress(bytes([0, value, 0, 0, 255]))) + chunk(b"IEND", b""))

    def test_edited_sequence_identity_and_stale_refusal(self):
        manifest = self.root / "plans.json"
        doc = json.loads(manifest.read_bytes())
        doc.update(scope="b" * 64, revision=5, edit_sha256="a" * 64)
        shot = doc["shots"][1]
        shot["to_camera"] = None
        manifest.write_text(json.dumps(doc))
        plate = self.root / "effects"
        source = plate / "frames"
        source.mkdir(parents=True)
        folder = self.root / "returned"
        folder.mkdir()
        images = [self.pixel(i) for i in range(33, 59)]
        for i, data in enumerate(images, 33):
            name = f"image-{i:04}.png"
            (source / name).write_bytes(data)
            (folder / name).write_bytes(self.pixel(255-i))
        stamp = dict(scope=doc["scope"], revision=5, edit_sha256=doc["edit_sha256"],
                     shot=2, first=33, last=58, fps=24, sha256=list(map(digest, images)),
                     camera=shot["camera"], end=None)
        (plate / "plate.json").write_text(json.dumps(stamp))
        args = (self.root, plate, folder, self.root / "receipt.json")
        recorded = compare(*args, record=True)
        self.assertEqual(compare(*args), recorded)
        with self.assertRaises(FileExistsError):
            compare(*args, record=True)
        doc["revision"] += 1
        manifest.write_text(json.dumps(doc))
        with self.assertRaisesRegex(ValueError, "Stale plate"):
            compare(*args)
        doc["revision"] -= 1
        manifest.write_text(json.dumps(doc))
        middle = folder / "image-0042.png"
        middle.write_bytes(self.pixel(17))
        with self.assertRaisesRegex(ValueError, "returned frames changed"):
            compare(*args)
        middle.unlink()
        with self.assertRaisesRegex(ValueError, "Missing return"):
            compare(*args)

    def test_bad_png_chunk_cannot_be_recorded(self):
        path = self.root / "damaged.png"
        path.write_bytes(self.pixel(6)[:-1] + b"X")
        with self.assertRaisesRegex(ValueError, "Invalid PNG chunk"):
            inspect_png(path)

    def test_edited_edl_is_preserved(self):
        path = self.root / "montage.edl"
        path.write_bytes(b"manual")
        with self.assertRaises(ValueError):
            check_manifest(self.root, [])
        self.assertEqual(path.read_bytes(), b"manual")
