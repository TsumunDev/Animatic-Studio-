"""Non-destructive scene framing and daylight defaults for Animatic Studio .blend files."""

from itertools import product
from math import isfinite, radians
from mathutils import Vector

_ID = "geonexis_render_rig"
_PRESETS = {
    # Camera back vector, resolution (100%), output scale, samples, padding.
    "preview": ((0.0, -0.75, 1.0), (1280, 720), 70, 12, 1.10),
    "isometric": ((1.0, -1.0, 1.0), (1440, 1080), 75, 24, 1.14),
}


def _mesh_bounds(scene):
    """Scan only eight transformed local bounding corners per renderable mesh."""
    low, high = [float("inf")] * 3, [-float("inf")] * 3
    for obj in scene.objects:
        if obj.type != "MESH" or obj.hide_render or not obj.data.polygons:
            continue
        matrix = obj.matrix_world
        for corner in obj.bound_box:
            point = matrix @ Vector(corner)
            if not all(isfinite(x) for x in point):
                raise ValueError("Impossible de cadrer un maillage aux coordonnées non finies.")
            for i, value in enumerate(point):
                low[i] = min(low[i], value)
                high[i] = max(high[i], value)
    if not isfinite(low[0]):
        raise ValueError("Le préréglage d’éclairage nécessite un maillage visible.")
    return Vector(low), Vector(high)


def _rig_collection(bpy, scene):
    for col in scene.collection.children:
        if col.get(_ID) == "collection":
            return col
    col = bpy.data.collections.new("Animatic Studio | Caméra et lumière")
    col[_ID] = "collection"
    scene.collection.children.link(col)
    return col


def _rig_object(bpy, col, role, name, data_factory, kind):
    for obj in col.objects:
        if obj.get(_ID) == role and obj.type == kind:
            return obj
    obj = bpy.data.objects.new(name, data_factory(name))
    obj[_ID] = role
    col.objects.link(obj)
    return obj


def _camera(bpy, col, scene, low, high, direction, padding):
    center = (low + high) * 0.5
    back = Vector(direction).normalized()
    rotation = back.to_track_quat("Z", "Y")
    inverse = rotation.inverted()
    projected = [inverse @ (Vector(p) - center) for p in product(*zip(low, high))]
    size = [max(p[i] for p in projected) - min(p[i] for p in projected) for i in range(3)]
    depth = max(p[2] for p in projected)
    aspect = scene.render.resolution_x / scene.render.resolution_y
    width = max(size[0], size[1] * aspect, 1.0) * padding
    distance = depth + max(8.0, size[2] * 0.40, width * 0.60)
    camera = _rig_object(bpy, col, "camera", "Animatic Studio | Caméra", bpy.data.cameras.new, "CAMERA")
    camera.location = center + back * distance
    camera.rotation_mode = "QUATERNION"
    camera.rotation_quaternion = rotation
    camera.data.type = "ORTHO"
    # Both presets are landscape. Explicit horizontal fit makes width stable.
    camera.data.sensor_fit = "HORIZONTAL"
    camera.data.shift_x = camera.data.shift_y = 0.0
    camera.data.ortho_scale = width
    camera.data.clip_start = 0.1
    camera.data.clip_end = max(100.0, distance - min(p[2] for p in projected) + width)
    scene.camera = camera
    return center, width


def _sun(bpy, col, role, label, center, width, direction, color, energy, angle, shadows):
    sun = _rig_object(bpy, col, role, label, lambda name: bpy.data.lights.new(name, "SUN"), "LIGHT")
    back = Vector(direction).normalized()
    sun.location = center + back * max(10.0, width * 0.35)
    sun.rotation_mode = "QUATERNION"
    sun.rotation_quaternion = back.to_track_quat("Z", "Y")
    sun.data.color = color
    sun.data.energy = energy
    sun.data.angle = radians(angle)
    sun.data.use_shadow = shadows


def _daylight(bpy, scene, col, center, width, mode):
    hero = mode == "isometric"
    _sun(bpy, col, "key", "Animatic Studio | Soleil", center, width, (0.90, -0.55, 1.40),
         (1.0, 0.89, 0.73), 2.15 if hero else 1.90, 6 if hero else 8, True)
    _sun(bpy, col, "fill", "Animatic Studio | Remplissage", center, width, (-0.85, 0.70, 0.95),
         (0.63, 0.79, 1.0), 0.52 if hero else 0.70, 18, False)
    world = scene.world
    if world is None or world.get(_ID) != "world" or world.users > 1:
        world = bpy.data.worlds.new("Animatic Studio | Ciel clair")
        world[_ID] = "world"
        scene.world = world
    world.use_nodes = True
    nodes = world.node_tree.nodes
    bg = next((node for node in nodes if node.type == "BACKGROUND"), None)
    if bg is None:
        bg = nodes.new("ShaderNodeBackground")
        output = next((node for node in nodes if node.type == "OUTPUT_WORLD"), None)
        if output is None:
            output = nodes.new("ShaderNodeOutputWorld")
        world.node_tree.links.new(bg.outputs["Background"], output.inputs["Surface"])
    bg.inputs["Color"].default_value = (0.16, 0.25, 0.40, 1) if hero else (0.17, 0.23, 0.30, 1)
    bg.inputs["Strength"].default_value = 0.70


def _fast_render(scene, resolution, scale, samples):
    # Blender 4.x labels the new renderer "EEVEE Next"; Blender 5.3 uses "EEVEE".
    try:
        scene.render.engine = "BLENDER_EEVEE_NEXT"
    except TypeError:
        scene.render.engine = "BLENDER_EEVEE"
    scene.render.resolution_x, scene.render.resolution_y = resolution
    scene.render.resolution_percentage = scale
    scene.render.pixel_aspect_x = scene.render.pixel_aspect_y = 1.0
    scene.render.film_transparent = False
    scene.render.use_border = False
    eevee = getattr(scene, "eevee", None)
    if eevee is not None:
        if hasattr(eevee, "taa_render_samples"):
            eevee.taa_render_samples = samples
        if hasattr(eevee, "use_raytracing"):
            eevee.use_raytracing = False
        if hasattr(eevee, "use_shadow_jitter_viewport"):
            eevee.use_shadow_jitter_viewport = False
    if hasattr(scene.render, "use_motion_blur"):
        scene.render.use_motion_blur = False
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.exposure = 0.0
    scene.view_settings.gamma = 1.0


def apply_scene_preset(bpy, mode, bounds=None):
    """Apply raw, daylight preview, or isometric daylight to bpy.context.scene.

    'raw' is strictly a no-op. Creative presets adjust render settings, world,
    and active camera, not mesh, materials, animation or user-specified output path.
    Reapplying reuses this scene's preset objects rather than duplicating them.
    """
    if mode == "raw":
        return
    if mode not in _PRESETS:
        raise ValueError(f"Préréglage de scène inconnu : {mode!r}")
    scene = bpy.context.scene
    bpy.context.view_layer.update()
    low, high = bounds if bounds is not None else _mesh_bounds(scene)
    direction, resolution, scale, samples, padding = _PRESETS[mode]
    _fast_render(scene, resolution, scale, samples)
    col = _rig_collection(bpy, scene)
    center, width = _camera(bpy, col, scene, low, high, direction, padding)
    _daylight(bpy, scene, col, center, width, mode)
    scene["geonexis_scene_preset"] = mode
    bpy.context.view_layer.update()
