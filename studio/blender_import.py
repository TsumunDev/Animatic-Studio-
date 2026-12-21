"""Blender-side OBJ import, intended for a factory-started background process."""

import argparse
import json
from pathlib import Path
import sys

import bpy
from mathutils import Vector


def frame_mesh(obj):
    points = [obj.matrix_world @ Vector(point) for point in obj.bound_box]
    lo = Vector(tuple(min(c[i] for c in points) for i in range(3)))
    hi = Vector(tuple(max(c[i] for c in points) for i in range(3)))
    center = (lo + hi) / 2
    distance = max(20.0, (hi - lo).length * 1.65)
    rotation = Vector((0.95, -1.20, 0.90)).to_track_quat("Z", "Y")
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type != "VIEW_3D":
                continue
            view = area.spaces.active
            view.clip_end = max(view.clip_end, distance * 10)
            region = view.region_3d
            region.view_distance = distance
            region.view_location = center
            region.view_rotation = rotation
            region.view_perspective = "ORTHO"
            view.shading.show_cavity = True
            view.shading.cavity_type = "BOTH"


def main(args):
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("obj", type=Path)
    p.add_argument("blend", type=Path)
    p.add_argument("expected_quads", type=int)
    p.add_argument("anchor_x", type=int)
    p.add_argument("anchor_z", type=int)
    p.add_argument("--scene-preset", choices=("raw", "preview", "isometric"), default="raw")
    a = p.parse_args(args)
    if a.blend.exists() or a.blend.is_symlink():
        raise ValueError(f"Temporary Blender output already exists: {a.blend}")
    if not hasattr(bpy.ops.wm, "obj_import"):
        raise RuntimeError("Cette version de Blender ne propose pas l’importeur OBJ natif wm.obj_import.")
    bpy.ops.wm.read_factory_settings(use_empty=True)
    status = bpy.ops.wm.obj_import(
        filepath=str(a.obj), forward_axis="NEGATIVE_Z", up_axis="Y", global_scale=1.0,
        use_split_objects=True, use_split_groups=False, validate_meshes=True,
    )
    if "FINISHED" not in status:
        raise RuntimeError(f"L'import OBJ n'a pas abouti : {status}")
    scene = bpy.context.scene
    meshes = [obj for obj in scene.objects if obj.type == "MESH"]
    if len(meshes) != 1 or len(meshes[0].data.polygons) != a.expected_quads or a.expected_quads < 1:
        raise ValueError("Nombre de maillages ou de quads importés inattendu.")
    mesh = meshes[0]
    mesh.name = "Animatic Studio | Terrain proxy"
    scene.name = "Animatic Studio"
    scene["geonexis_world_origin_xz"] = [a.anchor_x, a.anchor_z]
    scene["geonexis_axes"] = "Blender XYZ = (Minecraft X - anchor X, -(Minecraft Z - anchor Z), Minecraft Y)"
    scene["geonexis_representation"] = "Voxel geometry only; no Minecraft textures or block models."
    bpy.context.view_layer.objects.active = mesh
    mesh.select_set(True)
    frame_mesh(mesh)
    if a.scene_preset != "raw":
        sys.path.insert(0, str(Path(__file__).resolve().parent))
        from blender_scene_preset import apply_scene_preset
        apply_scene_preset(bpy, a.scene_preset)
    saved = bpy.ops.wm.save_as_mainfile(filepath=str(a.blend), check_existing=False, compress=False)
    if "FINISHED" not in saved:
        raise RuntimeError(f"L'enregistrement n'a pas abouti : {saved}")
    print("GEONEXIS_STUDIO " + json.dumps({
        "meshes": len(meshes), "quads": len(mesh.data.polygons),
        "vertices": len(mesh.data.vertices), "blender_version": bpy.app.version_string,
        "scene_preset": a.scene_preset,
    }), flush=True)


if __name__ == "__main__":
    main(sys.argv[sys.argv.index("--") + 1:])
