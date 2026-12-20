"""Measure skinning, surface UVs and texture bindings before and after USD reimport."""
import argparse
from collections import Counter, deque
import hashlib
import json
import math
from pathlib import Path
import sys

import bpy
import numpy as np
from mathutils.kdtree import KDTree
from pxr import Usd, UsdGeom, UsdSkel, UsdUtils


FRAMES = tuple(range(1, 50, 6))
POSITION_TOLERANCE = 0.001
UV_TOLERANCE = 0.00002
MAX_SKINNED_FACES = 20_000
MAX_SAMPLES = 160_000
MAX_MATCH_CANDIDATES = 2_000_000


def skin_target(obj):
    for modifier in obj.modifiers:
        if modifier.type == "ARMATURE" and modifier.object and modifier.show_viewport:
            return modifier.object
    return None


def image_signature(image, texture_root):
    packed = image.packed_file
    if packed:
        if packed.size > 64 * 1024**2:
            raise ValueError(f"Oversized packed mob image {image.name!r}")
        digest = hashlib.sha256(packed.data).hexdigest()
    else:
        path = Path(bpy.path.abspath(image.filepath)).resolve(strict=True)
        if texture_root is not None and not path.is_relative_to(texture_root):
            raise ValueError(f"Imported image outside the USD package: {image.name!r}")
        if path.stat().st_size > 64 * 1024**2:
            raise ValueError(f"Oversized mob image {image.name!r}")
        with path.open("rb") as file:
            digest = hashlib.file_digest(file, "sha256").hexdigest()
    size = tuple(image.size)
    if not all(size):
        raise ValueError(f"Image has no readable pixels: {image.name!r}")
    return digest, size


def material_signatures(mesh, texture_root, image_cache, image_errors):
    materials = []
    for material in mesh.materials:
        signatures = set()
        if material is not None and material.node_tree is not None:
            for node in material.node_tree.nodes:
                if node.type == "TEX_IMAGE" and node.image and any(o.is_linked for o in node.outputs):
                    if node.image not in image_cache:
                        try:
                            image_cache[node.image] = image_signature(node.image, texture_root)
                        except (OSError, RuntimeError, ValueError) as error:
                            image_errors.append(str(error))
                            image_cache[node.image] = None
                    signature = image_cache[node.image]
                    if signature is not None:
                        signatures.add(signature)
        materials.append(tuple(sorted(signatures)))
    return materials


def mesh_arrays(mesh, world):
    coords = np.empty((len(mesh.vertices), 3), dtype=np.float32)
    mesh.vertices.foreach_get("co", coords.ravel())
    matrix = np.asarray(world, dtype=np.float64)
    coords = coords.astype(np.float64) @ matrix[:3, :3].T + matrix[:3, 3]
    loop_vertices = np.empty(len(mesh.loops), dtype=np.int32)
    mesh.loops.foreach_get("vertex_index", loop_vertices)
    if mesh.uv_layers.active:
        uv = np.empty((len(mesh.loops), 2), dtype=np.float32)
        mesh.uv_layers.active.uv.foreach_get("vector", uv.ravel())
    else:
        uv = np.full((len(mesh.loops), 2), np.nan, dtype=np.float32)
    return coords, loop_vertices, uv


def attachment_parent(obj, containers):
    child = obj
    while child.parent is not None:
        parent = child.parent
        if (parent.type == "ARMATURE" and child.parent_type == "BONE") or parent in containers:
            return parent
        child = parent
    return None


def capture(texture_root=None, attachments=False):
    scene = bpy.context.scene
    containers = {
        obj.parent for obj in scene.objects if obj.type == "ARMATURE" and obj.parent is not None
    } if attachments and texture_root else set()
    actors = []
    for obj in scene.objects:
        if obj.type != "MESH" or obj.hide_render:
            continue
        skeleton = skin_target(obj)
        if attachments:
            # Blender imports bone-parented USD equipment as ordinary Xforms
            # around the skeleton. Match mesh trajectories within that branch.
            if skeleton is None and (parent := attachment_parent(obj, containers)):
                actors.append((obj, parent))
        elif skeleton:
            actors.append((obj, skeleton))
    skeletons = {skeleton for _, skeleton in actors}
    pose_frames = []
    corner_frames = []
    uv_frames = []
    image_cache = {}
    image_errors = []
    bindings = []
    total_faces = 0
    shapes = Counter()
    for frame_index, frame in enumerate(FRAMES):
        scene.frame_set(frame)
        depsgraph = bpy.context.evaluated_depsgraph_get()
        vertices = []
        corners = []
        uvs = []
        faces = 0
        for obj, _ in actors:
            evaluated = obj.evaluated_get(depsgraph)
            mesh = evaluated.to_mesh()
            try:
                faces += len(mesh.polygons)
                if faces > MAX_SKINNED_FACES:
                    raise ValueError(f"Skin probe exceeds {MAX_SKINNED_FACES} faces at frame {frame}")
                coords, loop_vertices, uv = mesh_arrays(mesh, evaluated.matrix_world)
                vertices.append(coords)
                corners.append(coords[loop_vertices])
                uvs.append(uv)
                if frame_index == 0:
                    shapes.update((len(face.loop_indices) for face in mesh.polygons))
                    materials = material_signatures(mesh, texture_root, image_cache, image_errors)
                    corner_bindings = [tuple()] * len(mesh.loops)
                    for face in mesh.polygons:
                        sig = materials[face.material_index] if face.material_index < len(materials) else tuple()
                        for loop_index in face.loop_indices:
                            corner_bindings[loop_index] = sig
                    bindings.extend(corner_bindings)
            finally:
                evaluated.to_mesh_clear()
        if frame_index == 0:
            total_faces = faces
        if total_faces != faces:
            raise ValueError(f"Skinned mesh topology changes at frame {frame}")
        counts = sum(map(len, vertices)), sum(map(len, corners))
        if max(counts) > MAX_SAMPLES:
            raise ValueError(f"Skin probe exceeds {MAX_SAMPLES} samples at frame {frame}")
        pose_frames.append(np.concatenate(vertices) if vertices else np.empty((0, 3)))
        corner_frames.append(np.concatenate(corners) if corners else np.empty((0, 3)))
        uv_frames.append(np.concatenate(uvs) if uvs else np.empty((0, 2)))
    return {
        "skeletons": len(skeletons), "rigged_meshes": len(actors), "faces": total_faces,
        "shapes": dict(sorted(shapes.items())), "images": set(image_cache.values()) - {None},
        "image_errors": image_errors,
        "vertices": np.stack(pose_frames), "corners": np.stack(corner_frames),
        "uv": np.stack(uv_frames), "bindings": bindings,
        "timeline": [scene.frame_start, scene.frame_end, scene.render.fps / scene.render.fps_base],
    }


def tree_for(points):
    tree = KDTree(len(points))
    for index, co in enumerate(points):
        tree.insert(co, index)
    tree.balance()
    return tree


def choose_matches(candidates, dest_count):
    """Bipartite matching permits duplicates and independent object/vertex ordering."""
    origin_by_dest = [-1] * dest_count
    dest_by_origin = [-1] * len(candidates)
    for start in range(len(candidates)):
        if not candidates[start]:
            continue
        queue = deque([start])
        visit = {start}
        previous = {}
        while queue:
            origin = queue.popleft()
            for dest in candidates[origin]:
                if dest in previous:
                    continue
                previous[dest] = origin
                owner = origin_by_dest[dest]
                if owner < 0:
                    cursor = dest
                    while cursor >= 0:
                        source = previous[cursor]
                        prior = dest_by_origin[source]
                        origin_by_dest[cursor] = source
                        dest_by_origin[source] = cursor
                        cursor = prior
                    queue.clear()
                    break
                if owner not in visit:
                    visit.add(owner)
                    queue.append(owner)
    return np.asarray(dest_by_origin, dtype=np.int32)


def compare_trajectories(source, imported, source_uv=None, imported_uv=None, source_bindings=None, imported_bindings=None):
    if not np.isfinite(source).all() or not np.isfinite(imported).all():
        raise ValueError("Non-finite skinned vertex positions")
    source_count, imported_count = source.shape[1], imported.shape[1]
    matches = np.full(source_count, -1, dtype=np.int32)
    match_errors = None
    if source_count and imported_count:
        first_tree = tree_for(imported[0])
        candidates = []
        pair_count = 0
        for i, initial in enumerate(source[0]):
            near = first_tree.find_range(initial, POSITION_TOLERANCE * 1.01)
            pair_count += len(near)
            if pair_count > MAX_MATCH_CANDIDATES:
                raise ValueError("Too many coincident surface points for the skin probe")
            order = sorted((index for _, index, _ in near))
            if order:
                distances = np.linalg.norm(imported[:, order] - source[:, i:i+1], axis=2)
                candidates_for_point = np.max(distances, axis=0) <= POSITION_TOLERANCE
                if source_uv is not None:
                    uv_expected = source_uv[:, i:i+1]
                    uv_candidate = imported_uv[:, order]
                    equal_uv = np.isclose(uv_expected, uv_candidate, atol=UV_TOLERANCE, rtol=0.0, equal_nan=True)
                    candidates_for_point &= equal_uv.all(axis=(0, 2))
                if source_bindings is not None:
                    candidates_for_point &= [source_bindings[i] == imported_bindings[j] for j in order]
                order = [index for index, accepted in zip(order, candidates_for_point) if accepted]
            candidates.append(order)
        matches = choose_matches(candidates, imported_count)
        matched = matches >= 0
        if matched.any():
            match_errors = float(np.linalg.norm(source[:, matched] - imported[:, matches[matched]], axis=2).max())
    count = int((matches >= 0).sum())
    return {
        "input": source_count, "reimport": imported_count, "matched": count,
        "max_matched_error_m": match_errors, "equal": source_count == count == imported_count,
    }


def symmetric_errors(source, imported):
    if not source.shape[1] or not imported.shape[1]:
        return []
    reports = []
    for frame, a, b in zip(FRAMES, source, imported):
        near_a, near_b = tree_for(a), tree_for(b)
        distances = [near_b.find(co)[2] for co in a] + [near_a.find(co)[2] for co in b]
        reports.append({
            "frame": frame, "max_m": max(distances), "rms_m": math.sqrt(np.mean(np.square(distances))),
            "outside_tolerance": sum(distance > POSITION_TOLERANCE for distance in distances),
        })
    return reports


def report_side(snapshot):
    keys = ("skeletons", "rigged_meshes", "faces", "shapes", "timeline")
    return {
        **{key: snapshot[key] for key in keys},
        "images": len(snapshot["images"]), "image_errors": snapshot["image_errors"],
    }


def check_attachments(source, target):
    positions = compare_trajectories(source["vertices"], target["vertices"])
    corners = compare_trajectories(source["corners"], target["corners"], source["uv"], target["uv"])
    bindings = compare_trajectories(
        source["corners"], target["corners"], source["uv"], target["uv"], source["bindings"], target["bindings"],
    )
    match = (
        source["rigged_meshes"] == target["rigged_meshes"]
        and source["shapes"] == target["shapes"] and source["images"] == target["images"]
        and not source["image_errors"] and not target["image_errors"]
        and positions["equal"] and corners["equal"] and bindings["equal"]
    )
    return {
        "equal": match, "source_meshes": source["rigged_meshes"], "target_meshes": target["rigged_meshes"],
        "source_faces": source["faces"], "target_faces": target["faces"],
        "positions": positions, "corners_and_uv": corners, "texture_bindings": bindings,
        "texture_missing": len(source["images"] - target["images"]),
        "texture_unexpected": len(target["images"] - source["images"]),
        "frame_errors": symmetric_errors(source["vertices"], target["vertices"]),
    }


def check_shot(path, expected, timeline):
    # This layer is optional in pre-composition benchmark outputs.
    shot_path = path.with_name("shot.usda")
    if not shot_path.exists():
        return None
    layers, assets, payloads = UsdUtils.ExtractExternalReferences(str(shot_path))
    assert not layers and not assets and list(payloads) == ["./scene.usdc"]
    shot = Usd.Stage.Open(str(shot_path), load=Usd.Stage.LoadNone)
    root = shot.GetDefaultPrim()
    assert root.HasPayload() and not root.IsLoaded()
    root.Load()
    assert [shot.GetStartTimeCode(), shot.GetEndTimeCode(), shot.GetTimeCodesPerSecond()] == timeline
    assert not shot.GetCompositionErrors()
    shot.SetEditTarget(shot.GetSessionLayer())
    choices = root.GetVariantSets().GetVariantSet("content")
    assert choices.GetVariantSelection() == "full"
    counts = {}
    for mode in ("full", "terrain", "entities", "foreground", "background"):
        assert choices.SetVariantSelection(mode)
        visible = [p for p in root.GetChildren() if p.HasAttribute("geonexis:gx_entity_id")
                   and UsdGeom.Imageable(p).ComputeVisibility() != "invisible"]
        terrain = [p for p in root.GetChildren() if p.GetName() in ("Geonexis_Foreground","Geonexis_Background")
                   and UsdGeom.Imageable(p).ComputeVisibility() != "invisible"]
        assert len(visible) == (0 if mode=="terrain" else expected)
        assert len(terrain) == {"entities":0,"foreground":1,"background":1}.get(mode,2)
        counts[mode] = (len(visible),len(terrain))
    root.Unload()
    assert not root.IsLoaded()
    return counts


def check(path, fixture=False):
    source = capture()
    source_equipment = capture(attachments=True)
    stage = Usd.Stage.Open(str(path), load=Usd.Stage.LoadNone)
    if not stage or stage.GetCompositionErrors():
        raise ValueError("The USD stage does not compose")
    usd_skeletons = [prim for prim in stage.Traverse() if prim.IsA(UsdSkel.Skeleton)]
    usd_animations = [prim for prim in stage.Traverse() if prim.IsA(UsdSkel.Animation)]
    stage_info = {
        "skeletons": len(usd_skeletons), "animations": len(usd_animations),
        "up": str(UsdGeom.GetStageUpAxis(stage)), "meters_per_unit": UsdGeom.GetStageMetersPerUnit(stage),
        "timeline": [stage.GetStartTimeCode(), stage.GetEndTimeCode(), stage.GetTimeCodesPerSecond()],
    }
    stage_info["composition"] = check_shot(path, source["skeletons"], stage_info["timeline"])
    if fixture:
        assert stage_info["composition"] and source["skeletons"] == 22
        scales = [p.GetAttribute("inputs:scale").Get() for p in stage.Traverse()
                  if p.GetAttribute("info:id").Get()=="UsdUVTexture" and "sheep_wool" in str(p.GetPath())]
        srgb = np.array([58,179,218])/255.0
        expected = ((srgb+.055)/1.055)**2.4
        assert any(scale is not None and np.allclose(scale[:3], expected, atol=1e-5) for scale in scales)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    imported = bpy.ops.wm.usd_import(
        filepath=str(path), set_frame_range=True, import_skeletons=True, import_visible_only=False,
        apply_unit_conversion_scale=True, import_textures_mode="IMPORT_PACK", create_world_material=False,
    )
    if "FINISHED" not in imported:
        raise ValueError("Blender refused the USD stage")
    target = capture(path.parent / "textures")
    equipment = check_attachments(source_equipment, capture(path.parent / "textures", attachments=True))
    vertex_matches = compare_trajectories(source["vertices"], target["vertices"])
    corner_uv_matches = compare_trajectories(source["corners"], target["corners"], source["uv"], target["uv"])
    binding_matches = compare_trajectories(
        source["corners"], target["corners"], source["uv"], target["uv"],
        source["bindings"], target["bindings"],
    )
    movement = np.linalg.norm(source["vertices"] - source["vertices"][:1], axis=2)
    moved_vertices = int((movement.max(axis=0) > POSITION_TOLERANCE).sum())
    expected_timeline = [1, 49, 24]
    problems = []
    tests = {
        "source has animated skinned geometry": source["skeletons"] > 0 and moved_vertices > 0,
        "source has UVs and images": np.isfinite(source["uv"]).all() and bool(source["images"]),
        "all armatures and skinned meshes return": (
            source["skeletons"], source["rigged_meshes"]
        ) == (target["skeletons"], target["rigged_meshes"]),
        "polygon counts and arities match": source["shapes"] == target["shapes"],
        "world vertex trajectories match": vertex_matches["equal"],
        "world corner trajectories and UVs match": corner_uv_matches["equal"],
        "texture bytes and dimensions match": source["images"] == target["images"],
        "all material images are readable locally": not source["image_errors"] and not target["image_errors"],
        "corner texture bindings match": binding_matches["equal"],
        "bone-attached equipment trajectories and UVs match": equipment["equal"],
        "all skeletons and animation schemas are present in USD": (
            stage_info["skeletons"] == source["skeletons"] and stage_info["animations"] > 0
        ),
        "timeline and axes match": (
            source["timeline"] == target["timeline"] == stage_info["timeline"] == expected_timeline
            and stage_info["up"] == "Z" and stage_info["meters_per_unit"] == 1
        ),
    }
    problems.extend(label for label, ok in tests.items() if not ok)
    return {
        "pass": not problems, "failures": problems, "source": report_side(source),
        "reimport": report_side(target), "stage": stage_info,
        "positions": vertex_matches, "corners_and_uv": corner_uv_matches, "texture_bindings": binding_matches,
        "bone_attachments": equipment,
        "source_moving_vertices": moved_vertices, "frames": FRAMES,
        "texture_missing": len(source["images"] - target["images"]),
        "texture_unexpected": len(target["images"] - source["images"]),
        "frame_errors": symmetric_errors(source["vertices"], target["vertices"]),
        "position_tolerance_m": POSITION_TOLERANCE, "uv_tolerance": UV_TOLERANCE,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("usd", type=Path)
    parser.add_argument("--fixture", action="store_true", help="Require the 22-mob fixture with blue wool")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    report = check(args.usd.resolve(strict=True), args.fixture)
    print("GX_MOB_USD", json.dumps(report, allow_nan=False, sort_keys=True), flush=True)
    if not report["pass"]:
        raise RuntimeError("USD skinning round trip diverges; inspect the GX_MOB_USD report.")
