"""Run in Blender on the saved Cameras.blend. Never save the in-memory inspection."""
import json
import math
from pathlib import Path

import bpy
from bpy_extras.object_utils import world_to_camera_view
from mathutils import Vector


def check():
    scene = bpy.context.scene
    render = scene.render
    registry = Path(bpy.data.filepath).with_name("cameras.json")
    with registry.open("rb") as stream:
        raw = stream.read(256 * 1024 + 1)
    assert len(raw) <= 256 * 1024
    record = json.loads(raw)
    origin = scene["geonexis_world_origin_xyz"]
    objects = {
        int(obj["geonexis_camera_id"]): obj
        for obj in scene.objects
        if obj.type == "CAMERA" and "geonexis_camera_id" in obj
    }
    assert len(objects) == len(record["cameras"]) > 0
    assert scene.camera == objects[record["selected"]]
    active_aspect = (render.resolution_x * render.pixel_aspect_x /
                     (render.resolution_y * render.pixel_aspect_y))
    bpy.context.view_layer.update()
    for entry in record["cameras"]:
        obj = objects[entry["id"]]
        view = entry["view"]
        assert obj["geonexis_camera_revision"] == str(entry["revision"])
        assert tuple(obj.lock_rotation) == tuple(obj.lock_location) == (entry["locked"],) * 3
        assert obj.data.type == ("ORTHO" if view["ortho"] else "PERSP")
        aspect = view["aspect"]
        assert abs(obj["geonexis_camera_aspect"] - aspect) < 1e-5
        if obj == scene.camera:
            assert abs(active_aspect - aspect) < 1e-5
        x, y, z = [a - b for a, b in zip(view["eye"], origin)]
        assert (obj.location - Vector((x, -z, y))).length < 0.001
        yaw, pitch = (math.radians(view[key]) for key in ("yaw", "pitch"))
        ca, sa = math.cos(yaw), math.sin(yaw)
        cb, sb = math.cos(pitch), math.sin(pitch)
        forward = Vector((-sa * cb, -ca * cb, -sb))
        up = Vector((-sa * sb, -ca * sb, cb))
        right = Vector((-ca, sa, 0))
        render.resolution_y = 1600
        render.resolution_x = round(1600 * aspect)
        ratio = aspect * render.resolution_y / render.resolution_x
        render.pixel_aspect_x = max(1.0, ratio)
        render.pixel_aspect_y = max(1.0, 1.0 / ratio)
        error = 0.0
        for depth in (12.0, 65.0):
            height = (view["scale"] if view["ortho"] else
                      2.0 * depth * math.tan(math.radians(view["fov"]) / 2.0))
            for u, v in ((0.5, 0.5), (0.31, 0.82), (0.97, 0.02)):
                point = (obj.location + forward * depth + up * height * (v - 0.5)
                         + right * height * aspect * (u - 0.5))
                ndc = world_to_camera_view(scene, obj, point)
                error = max(error, abs(ndc.x - u), abs(ndc.y - v))
        assert error < 0.0005, (obj.name, error)
        print("GX_CAMERA_PARITY", obj.name, obj.data.type, error, flush=True)


if __name__ == "__main__":
    check()
