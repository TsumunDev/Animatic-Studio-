"""Check the staged Tsumun/Lye focus transition after reopening the Blender copy."""
import json
import math
import sys
from pathlib import Path

import bpy
from bpy_extras.object_utils import world_to_camera_view
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_tracking import delta, interpolate


def verify(project):
    scene = bpy.context.scene
    doc = json.loads(next(project.glob("storyboard-*.json")).read_bytes())
    shot, other = doc["cut"]["shots"]
    assert shot["frames"] == 32 and other["frames"] == 26 and scene.frame_end == 58
    assert shot["interpolation"] == "linear" and shot["tracking"]["mode"] == "aim"
    assert shot["tracking"]["actor"] == 1 and shot["tracking"]["lead"] == 0
    composition = shot["composition"]
    assert composition["second"] == 2 and composition["transition"] == [6, 26]
    assert composition["weight"] == [1, 1] and composition["offset"] == [0, 0, 0]
    actors = {a["id"]: a for a in doc["cut"]["cast"]["items"]}
    start = shot["camera"]["view"]
    eyes = [(0, start["eye"]), (16, shot["path"][0]["camera"]["view"]["eye"]),
            (31, shot["end"]["view"]["eye"])]
    lenses = [(0, [start["fov"]]), (16, [shot["path"][0]["camera"]["view"]["fov"]]),
              (31, [shot["end"]["view"]["fov"]])]
    cameras = {m.frame: m.camera for m in scene.timeline_markers if m.camera}
    assert sorted(cameras) == [1, 33]
    cam = cameras[1]
    scene.frame_set(1)
    origin = cam.matrix_world.translation.copy()
    render = scene.render
    width, height = render.resolution_x, render.resolution_y
    aspect = width * render.pixel_aspect_x / (height * render.pixel_aspect_y)
    assert abs(aspect - start["aspect"]) < .0001, (width, height, aspect, start["aspect"])
    max_pos = max_px = 0.
    for frame in [0, 6, 16, 26, 31, 16, 6, *range(32)]:
        scene.frame_set(frame + 1)
        eye = origin + delta(interpolate(eyes, frame), start["eye"])
        max_pos = max(max_pos, (cam.matrix_world.translation - eye).length)
        heads = []
        for index in (1, 2):
            actor = actors[index]
            keys = [(k["at"], k["pos"]) for k in actor["keys"]]
            pos = interpolate(keys, frame) if len(keys) > 1 else list(keys[0][1])
            pos[1] += shot["tracking"]["height"] * actor["scale"]
            heads.append(origin + delta(pos, start["eye"]))
        target = heads[0].lerp(heads[1], max(0., min(1., (frame - 6) / 20.)))
        forward = (target - eye).normalized()
        right = forward.cross(Vector((0, 0, 1))).normalized()
        up = right.cross(forward)
        fov, = interpolate(lenses, frame)
        assert abs(math.degrees(cam.data.angle_y) - fov) < .0001
        half = math.tan(math.radians(fov) / 2)
        for anchor in [*heads, target]:
            actual = world_to_camera_view(scene, cam, anchor)
            vec = anchor - eye
            depth = vec.dot(forward)
            assert actual.z > 0 and depth > 0
            x = .5 + vec.dot(right) / (2 * depth * half * aspect)
            y = .5 + vec.dot(up) / (2 * depth * half)
            max_px = max(max_px, math.hypot((actual.x-x)*width, (actual.y-y)*height))
    print("GX_TWO_SHOT", width, height, "position", max_pos, "pixels", max_px, flush=True)
    assert max_pos < .0001 and max_px < 1.


if __name__ == "__main__":
    verify(Path(sys.argv[sys.argv.index("--") + 1]))
