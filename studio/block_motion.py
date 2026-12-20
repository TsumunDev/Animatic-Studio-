"""Bake wind motion on individually exported small plants in Blender 5.x."""
from math import hypot, radians, sin, tau

import bpy
from mathutils import Matrix, Vector


PLANTS = frozenset(
    "minecraft:" + name
    for name in (
        "short_grass", "grass", "fern", "dandelion", "poppy", "blue_orchid", "allium",
        "azure_bluet", "red_tulip", "orange_tulip", "white_tulip", "pink_tulip",
        "oxeye_daisy", "cornflower", "lily_of_the_valley", "wither_rose", "torchflower",
    )
)
MAX_PLANTS = 1024
MAX_KEYS = 131_072


def _phase(x, y, z):
    # Mix integer block coordinates with fixed constants. Python's hash can
    # change between runs. The phase stays fixed across crops and origins.
    code = (x * 0x8DA6B343 ^ y * 0xD8163841 ^ z * 0xCB1AB31F) & 0xFFFFFFFF
    code = ((code ^ (code >> 16)) * 0x45D9F3B) & 0xFFFFFFFF
    return (code ^ (code >> 16)) * tau / (1 << 32)


def _pivot_and_bounds(obj):
    corners = [Vector(corner) for corner in obj.bound_box]
    low = [min(v[i] for v in corners) for i in range(3)]
    high = [max(v[i] for v in corners) for i in range(3)]
    # The compact bridge places the rest origin at the voxel centre. Use the
    # model centre in X/Y so that plants with a horizontal offset still sway
    # about their own stem. The floor is the bottom of the voxel.
    pivot = Vector(((low[0] + high[0]) / 2, (low[1] + high[1]) / 2, -0.5))
    radius = max(hypot(*(v - pivot)) for v in corners)
    padding = radius * radians(12) + 1e-5
    world_low = [obj.location[i] + low[i] - padding for i in range(3)]
    world_high = [obj.location[i] + high[i] + padding for i in range(3)]
    if obj.data.users > 1:
        obj.data = obj.data.copy()
    obj.data.transform(Matrix.Translation(-pivot))
    obj.location += pivot
    obj["gx_min"], obj["gx_max"] = world_low, world_high
    for collection in obj.users_collection:
        if "gx_min" in collection and "gx_max" in collection:
            collection["gx_min"] = [min(a, b) for a, b in zip(collection["gx_min"], world_low)]
            collection["gx_max"] = [max(a, b) for a, b in zip(collection["gx_max"], world_high)]


def _bake(obj, frames, phase, speed, loop, start):
    action = bpy.data.actions.new(f"{obj.name} · Oscillation")
    slot = action.slots.new(obj.id_type, obj.name)
    strip = action.layers.new("Wind").strips.new(type="KEYFRAME")
    curves = strip.channelbag(slot, ensure=True).fcurves
    data = obj.animation_data_create()
    data.action = action
    data.action_slot = slot
    for index, (axis_phase, amplitude) in enumerate(((phase, radians(8)), (phase + tau / 4, radians(4)))):
        curve = curves.new("rotation_euler", index=index)
        points = curve.keyframe_points
        points.add(len(frames))
        rest = amplitude * sin(axis_phase)
        values = []
        for frame in frames:
            angle = rest if loop and frame == frames[-1] else amplitude * sin(axis_phase + speed * (frame - start))
            values.extend((frame, angle))
        points.foreach_set("co", values)
        for point in points:
            point.interpolation = "LINEAR"
        curve.update()
        obj.rotation_euler[index] = rest


def animate(scene, start, end, fps, *, check_active=lambda: None):
    """Animate only allowed block meshes emitted with individual-object metadata."""
    if (any(type(n) is not int for n in (start, end, fps))
            or not 1 <= start < end <= 24000 or not 1 <= fps <= 120):
        raise ValueError("Animation des blocs · images de 1 à 24 000 en ordre croissant et cadence de 1 à 120.")
    frames = range(start, end, max(1, fps // 12))
    keys_per_object = 2 * (len(frames) + 1)
    plants = []
    for i, obj in enumerate(scene.objects):
        if i % 256 == 0:
            check_active()
        name = obj.get("geonexis_block_id")
        if obj.type != "MESH" or not isinstance(name, str) or name not in PLANTS or "geonexis_xyz" not in obj:
            continue
        if len(plants) >= MAX_PLANTS or (len(plants) + 1) * keys_per_object > MAX_KEYS:
            raise ValueError("Animation des blocs · réduis la plage d’images ou le nombre de végétaux séparés.")
        if (obj.animation_data or obj.parent or obj.data.shape_keys or obj.rotation_mode != "XYZ"
                or any(obj.rotation_euler) or tuple(obj.scale) != (1, 1, 1)):
            raise ValueError("Animation des blocs · un végétal a déjà une transformation ou une animation.")
        x, y, z = obj["geonexis_xyz"]
        plants.append((obj, _phase(x, y, z)))
    if not plants:
        return 0
    frames = [*frames, end]
    span = end - start
    frequency = min(0.55, fps / 5)
    cycles = round(frequency * span / fps)
    loop = len(frames) >= 5 and cycles > 0
    speed = tau * cycles / span if loop else tau * frequency / fps
    for obj, phase in plants:
        check_active()
        _pivot_and_bounds(obj)
        _bake(obj, frames, phase, speed, loop, start)
    return len(plants)
