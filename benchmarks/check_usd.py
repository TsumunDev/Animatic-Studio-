"""Verify a relocated Animatic Studio USD family through OpenUSD and Blender's importer."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import sys

import bpy
from mathutils import Vector
from pxr import Sdf, Usd, UsdGeom, UsdShade, UsdUtils


def scene_bounds(sample, matrices):
    lower = [math.inf] * 3
    upper = [-math.inf] * 3
    for corners, matrix in matrices:
        for corner in corners:
            point = sample(matrix, corner)
            lower = [min(a, b) for a, b in zip(lower, point)]
            upper = [max(a, b) for a, b in zip(upper, point)]
    assert all(map(math.isfinite, lower + upper))
    return lower + upper


def close_coords(a, b):
    return all(math.isclose(x, y, rel_tol=0.0, abs_tol=0.001) for x, y in zip(a, b))


def verify(directory, source=None):
    info = json.loads((directory / "settings.json").read_text(encoding="utf-8"))
    path = directory / info["file"]
    assert info["schema"] == "geonexis-usd-v1" and path.name == "scene.usdc"
    if source is not None:
        with source.open("rb") as stream:
            assert hashlib.file_digest(stream, "sha256").hexdigest() == info["source"]["sha256"]
    assets, textures, missing = UsdUtils.ComputeAllDependencies(Sdf.AssetPath(str(path)))
    assert not missing and len(assets) == 1 and len(set(textures)) == info["textures"]
    texture_root = (directory / "textures").resolve()
    assert all(Path(texture).resolve().parent == texture_root for texture in textures)

    stage = Usd.Stage.Open(str(path))
    assert str(stage.GetDefaultPrim().GetPath()) == "/Geonexis"
    assert UsdGeom.GetStageUpAxis(stage) == "Z"
    assert UsdGeom.GetStageMetersPerUnit(stage) == 1.0
    root = stage.GetDefaultPrim()
    for layer in ("Foreground", "Background"):
        assert root.GetChild(f"Animatic_Studio_{layer}") or root.GetChild(f"Geonexis_{layer}")
    assert sum(prim.IsInstance() for prim in stage.Traverse()) == info["instances"]
    assert sum(prim.IsA(UsdShade.Material) for prim in stage.Traverse()) > 0
    t = Usd.TimeCode(info["timeline"]["start"]) if info["animation"] else Usd.TimeCode.Default()
    if info["animation"]:
        assert (stage.GetStartTimeCode(), stage.GetEndTimeCode()) == (info["timeline"]["start"], info["timeline"]["end"])
        assert abs(stage.GetTimeCodesPerSecond() - info["timeline"]["fps"]) < 1e-5
    bboxes = UsdGeom.BBoxCache(t, [UsdGeom.Tokens.default_])
    prims = Usd.PrimRange.Stage(stage, Usd.TraverseInstanceProxies())
    meshes = [prim for prim in prims if prim.IsA(UsdGeom.Mesh)]
    faces = sum(len(UsdGeom.Mesh(prim).GetFaceVertexCountsAttr().Get(t)) for prim in meshes)
    mesh_bounds = [bboxes.ComputeWorldBound(prim).ComputeAlignedRange() for prim in meshes]
    expected = [min(b.GetMin()[i] for b in mesh_bounds) for i in range(3)] + [
        max(b.GetMax()[i] for b in mesh_bounds) for i in range(3)]

    bpy.ops.wm.read_factory_settings(use_empty=True)
    result = bpy.ops.wm.usd_import(
        filepath=str(path), set_frame_range=True, support_scene_instancing=True,
        import_visible_only=False, apply_unit_conversion_scale=True,
        import_textures_mode="IMPORT_PACK", create_world_material=False,
    )
    assert "FINISHED" in result
    bpy.context.scene.frame_set(info["timeline"]["start"] if info["animation"] else 1)
    depsgraph = bpy.context.evaluated_depsgraph_get()
    num_faces = 0
    corners_and_matrices = []
    for instance in depsgraph.object_instances:
        obj = instance.object
        if obj.type == "MESH":
            num_faces += len(obj.data.polygons)
            corners_and_matrices.append((list(map(Vector, obj.bound_box)), instance.matrix_world.copy()))
    actual = scene_bounds(lambda matrix, corner: matrix @ corner, corners_and_matrices)
    assert faces == num_faces, (faces, num_faces)
    assert close_coords(expected, actual), (expected, actual)
    images = [image for image in bpy.data.images if image.source == "FILE"]
    assert not info["textures"] or images
    assert all(Path(image.filepath).resolve().parent == texture_root and all(image.size) for image in images)
    report = {"faces": faces, "bounds": actual, "textures": len(images),
              "instances": info["instances"], "animated_prims": info["animated_prims"]}
    print("GX_USD_ROUNDTRIP", json.dumps(report), flush=True)
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--source", type=Path)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    verify(args.directory.resolve(strict=True), args.source)
