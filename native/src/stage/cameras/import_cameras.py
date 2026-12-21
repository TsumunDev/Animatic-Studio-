"""Import a Animatic Studio camera registry into the matching Blender take in memory.

Open a copy of the take and select the registry for the same world and location.
Use Blender's Text Editor or pass the registry after the CLI '--' separator.
Save the copy in Blender to retain the cameras.
"""

import json
import math
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector


def bounded(value, minimum, maximum):
    if type(value) not in (int, float) or not minimum <= value <= maximum:
        raise ValueError("Camera value outside the supported range")
    return value


def transform(eye, yaw, pitch, origin):
    """Return the Blender position and rotation from absolute Java coordinates."""
    dx, dy, dz = (world - base for world, base in zip(eye, origin))
    yaw, pitch = map(math.radians, (yaw, pitch))
    sin_yaw, cos_yaw = math.sin(yaw), math.cos(yaw)
    sin_pitch, cos_pitch = math.sin(pitch), math.cos(pitch)
    # Java (x, y, z) maps to Blender (x, -z, y).
    forward = Vector((-sin_yaw * cos_pitch, -cos_yaw * cos_pitch, -sin_pitch))
    right = Vector((-cos_yaw, sin_yaw, 0.0))
    up = right.cross(forward)
    rotation = Matrix((right, up, -forward)).transposed().to_quaternion()
    return (dx, -dz, dy), rotation


def import_cameras(scene, registry):
    # Validate the origin and all records before adding Blender objects.
    origin = list(scene.get("geonexis_world_origin_xyz", []))
    if scene.get("geonexis_compact") != 1 or len(origin) != 3:
        raise ValueError("Open the matching compact Animatic Studio take")
    if any(type(value) is not int for value in origin):
        raise ValueError("Invalid Animatic Studio origin")
    with Path(registry).open("rb") as file:
        payload = file.read(256 * 1024 + 1)
    if len(payload) > 256 * 1024:
        raise ValueError("Camera registry exceeds 256 KiB")
    record = json.loads(payload)
    if record.get("version") != 1:
        raise ValueError("Unsupported camera registry version")
    cameras = record["cameras"]
    if not isinstance(cameras, list) or not 1 <= len(cameras) <= 96:
        raise ValueError("Expected 1 to 96 saved cameras")
    checked = {}
    for camera in cameras:
        ident = camera["id"]
        revision = camera["revision"]
        if type(ident) is not int or not 1 <= ident < (1 << 64) or ident in checked:
            raise ValueError("Invalid or repeated camera ID")
        if type(revision) is not int or not 1 <= revision < (1 << 64):
            raise ValueError("Invalid camera revision")
        name = camera["name"]
        if not isinstance(name, str) or not name.strip() or len(name.encode()) > 96:
            raise ValueError("Invalid camera name")
        view = camera["view"]
        x, y, z = view["eye"]
        bounded(x, -30100000, 30100000)
        bounded(y, -4096, 4096)
        bounded(z, -30100000, 30100000)
        bounded(view["yaw"], -360, 360)
        bounded(view["pitch"], -90, 90)
        bounded(view["fov"], 5, 150)
        bounded(view["scale"], 0.05, 4096)
        bounded(view["aspect"], 0.2, 6)
        if type(view["ortho"]) is not bool or type(camera["locked"]) is not bool:
            raise ValueError("Invalid camera options")
        checked[ident] = camera
    active = record["selected"]
    if active is not None and (type(active) is not int or active not in checked):
        raise ValueError("The active camera is absent")

    collection = bpy.data.collections.new("Animatic Studio · Caméras")
    scene.collection.children.link(collection)
    result = {}
    for ident, camera in checked.items():
        view = camera["view"]
        location, rotation = transform(view["eye"], view["yaw"], view["pitch"], origin)
        data = bpy.data.cameras.new(camera["name"])
        data.sensor_fit = "VERTICAL"
        data.type = "ORTHO" if view["ortho"] else "PERSP"
        data.angle = math.radians(view["fov"])
        data.ortho_scale = view["scale"]
        data.clip_start = 0.05
        data.clip_end = 5000.0
        obj = bpy.data.objects.new(camera["name"], data)
        obj.location = location
        obj.rotation_mode = "QUATERNION"
        obj.rotation_quaternion = rotation
        obj.lock_location = (camera["locked"],) * 3
        obj.lock_rotation = (camera["locked"],) * 3
        obj["geonexis_camera_id"] = str(ident)
        obj["geonexis_camera_revision"] = str(camera["revision"])
        obj["geonexis_camera_aspect"] = view["aspect"]
        collection.objects.link(obj)
        result[ident] = obj
    if active is not None:
        aspect = checked[active]["view"]["aspect"]
        height = scene.render.resolution_y
        width = round(height * aspect)
        scene.render.resolution_x = width
        # Preserve the ratio even when it does not yield an integer image width.
        pixel_ratio = aspect * height / scene.render.resolution_x
        scene.render.pixel_aspect_x = max(1.0, pixel_ratio)
        scene.render.pixel_aspect_y = max(1.0, 1.0 / pixel_ratio)
        scene.camera = result[active]
    return result


if __name__ == "__main__":
    if "--" not in sys.argv or len(sys.argv[sys.argv.index("--") + 1:]) != 1:
        raise SystemExit("Pass the Animatic Studio registry after --")
    cameras = import_cameras(bpy.context.scene, sys.argv[-1])
    print(f"GX_CAMERAS_IMPORTED {len(cameras)}", flush=True)
