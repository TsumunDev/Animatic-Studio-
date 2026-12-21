"""Independently verify the 1.8.0 two-shot rehearsal after Blender reopens it."""
import json
import sys
from pathlib import Path

import bpy
from mathutils import Vector


def interpolate(points, frame):
    for (a, start), (b, end) in zip(points, points[1:]):
        if a <= frame <= b:
            return [x + (y - x) * ((frame - a) / (b - a)) for x, y in zip(start, end)]
    raise ValueError("Frame outside rehearsal keys")


def delta(x, y):
    return Vector((x[0] - y[0], y[2] - x[2], x[1] - y[1]))


def verify(project):
    scene = bpy.context.scene
    doc = json.loads(next(project.glob("storyboard-*.json")).read_bytes())
    first, second = doc["cut"]["shots"]
    assert first["tracking"]["mode"] == "travel" and first["interpolation"] == "linear"
    assert second["tracking"]["mode"] == "aim" and second["tracking"]["lead"] == 2
    actor = next(a for a in doc["cut"]["cast"]["items"] if a["id"] == 2)
    positions = [(k["at"], k["pos"]) for k in actor["keys"]]
    eyes = [(0, first["camera"]["view"]["eye"]), (16, first["path"][0]["camera"]["view"]["eye"]),
            (31, first["end"]["view"]["eye"])]
    cameras = {m.frame: m.camera for m in scene.timeline_markers if m.camera}
    assert sorted(cameras) == [1, 33] and scene.frame_end == 58
    scene.frame_set(1)
    start = cameras[1].matrix_world.translation.copy()
    motion = aim = 0.
    for frame in range(58):
        scene.frame_set(frame + 1)
        if frame < 32:
            expected = delta(interpolate(eyes, frame), eyes[0][1])
            expected += delta(interpolate(positions, frame), positions[0][1])
            motion = max(motion, (cameras[1].matrix_world.translation - start - expected).length)
        else:
            target = interpolate(positions, min(frame + 2, 57))
            target[1] += second["tracking"]["height"] * actor["scale"]
            direction = delta(target, second["camera"]["view"]["eye"]).normalized()
            forward = cameras[33].matrix_world.to_quaternion() @ Vector((0, 0, -1))
            aim = max(aim, (direction - forward).length)
    print("GX_TRACKING", motion, aim, flush=True)
    assert motion < .0001 and aim < .00001


if __name__ == "__main__":
    verify(Path(sys.argv[sys.argv.index("--") + 1]))
