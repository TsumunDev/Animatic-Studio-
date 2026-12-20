"""Run inside Blender: blender -b --python-exit-code 1 -P this_script -- OUTPUT_DIR."""

import argparse
from itertools import product
import json
from pathlib import Path
import sys

import bpy
from bpy_extras.object_utils import world_to_camera_view
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from blender_scene_preset import apply_scene_preset


def add_box(name, location, scale, angle, color):
    bpy.ops.mesh.primitive_cube_add(size=2, location=location)
    obj = bpy.context.object
    obj.name = name
    obj.scale = scale
    obj.rotation_euler.z = angle
    mat = bpy.data.materials.new(name)
    mat.diffuse_color = (*color, 1)
    mat.use_nodes = True
    mat.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (*color, 1)
    obj.data.materials.append(mat)
    return obj


def check_preset(mode, out):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    terrain = [
        add_box("Lac", (-20, 6, 0), (32, 7, .8), .4, (.05, .25, .6)),
        add_box("Forêt", (12, -38, 4), (7, 42, 4), -.2, (.10,.49,.11)),
        add_box("Sommet", (31, -15, 25), (2, 4, 25), .2, (.75,.79,.84)),
    ]
    extra = add_box("Ignoré", (700, 0, 23), (1, 1, 1), 0, (.2,.2,.2))
    extra.hide_render = True
    n = len(scene.objects)
    original_engine = scene.render.engine
    apply_scene_preset(bpy, "raw")
    assert scene.camera is None and len(scene.objects) == n and scene.render.engine == original_engine

    apply_scene_preset(bpy, mode)
    camera = scene.camera
    assert scene.render.engine in ("BLENDER_EEVEE_NEXT", "BLENDER_EEVEE") and camera.data.type == "ORTHO"
    assert scene.get("geonexis_scene_preset") == mode
    bounds = [obj.matrix_world @ Vector(corner) for obj in terrain for corner in obj.bound_box]
    for corner in bounds:
        norm = world_to_camera_view(scene, scene.camera, corner)
        assert 0 < norm.x < 1 and 0 < norm.y < 1 and camera.data.clip_start < norm.z < camera.data.clip_end, norm
    lights = [obj for obj in scene.objects if obj.type == "LIGHT"]
    assert len(lights) == 2 and sum(obj.data.use_shadow for obj in lights) == 1
    assert all(obj.data.energy > 0 for obj in lights)
    assert scene.world and scene.world.use_nodes
    assert getattr(getattr(scene, "eevee", None), "taa_render_samples", 24) <= 24 and not getattr(getattr(scene, "eevee", None), "use_raytracing", False)
    apply_scene_preset(bpy, mode)
    assert len(scene.objects) == n + 3 and scene.camera == camera

    target = out / (mode + ".blend")
    bpy.ops.wm.save_as_mainfile(filepath=str(target), check_existing=False)
    bpy.ops.wm.open_mainfile(filepath=str(target), load_ui=False, use_scripts=False)
    scene = bpy.context.scene
    assert scene.camera is not None and scene["geonexis_scene_preset"] == mode
    scene.render.resolution_x = 144
    scene.render.resolution_y = 96
    scene.render.resolution_percentage = 100
    scene.render.filepath = str(out / (mode + ".png"))
    scene.render.image_settings.file_format = "PNG"
    assert "FINISHED" in bpy.ops.render.render(write_still=True)
    img = bpy.data.images.load(scene.render.filepath, check_existing=False)
    assert tuple(img.size) == (144, 96)
    seen = set()
    for i, px in enumerate(img.pixels):
        if i % 4:
            continue
        if 500 < i < 10_000:
            seen.add(round(px, 2))
    assert len(seen) > 10, "Le rendu doit contenir plus qu’un fond uni."
    return {"mode": mode, "objects": len(scene.objects), "render": tuple(img.size), "light_count": 2}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    p = parser.parse_args(sys.argv[sys.argv.index("--")+1:])
    p.out.mkdir(parents=True, exist_ok=True)
    print("GEONEXIS_PRESET_SMOKE " + json.dumps([check_preset(mode, p.out) for mode in ("preview", "isometric")]), flush=True)


if __name__ == "__main__":
    main()
