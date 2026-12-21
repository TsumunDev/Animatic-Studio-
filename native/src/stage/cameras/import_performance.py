"""Transfer a staged performance to the open compact take, in memory only."""

import json
import math
from array import array
from itertools import product
from pathlib import Path

import bpy
from mathutils import Matrix, Vector


_PERFORMANCE = "geonexis_performance"
_PERFORMANCE_ID = "geonexis_performance_id"
_PERFORMANCE_REVISION = "geonexis_performance_revision"
_PERFORMANCE_FPS = 24
_PERFORMANCE_COLLECTIONS = {False: "Animatic Studio · Décors", True: "Animatic Studio · Acteurs"}
_PERFORMANCE_AXES = Matrix(((1, 0, 0), (0, 0, -1), (0, 1, 0)))


def _performance_require(condition, message):
    if not condition:
        raise ValueError(message)


def _performance_number(value, minimum, maximum):
    return type(value) in (int, float) and minimum <= value <= maximum


def _performance_vector(value, limits):
    return isinstance(value, list) and len(value) == 3 and all(
        _performance_number(component, *limit) for component, limit in zip(value, limits)
    )


def _performance_text(value, byte_limit):
    return (
        isinstance(value, str) and value.strip() and "\0" not in value
        and len(value.encode("utf-8")) <= byte_limit
    )


def _performance_check_joint(joint):
    _performance_require(
        _performance_vector(joint["p"], ((-30101000, 30101000), (-8192, 8192), (-30101000, 30101000))),
        "Invalid performance position",
    )
    axes = joint["axes"]
    _performance_require(
        isinstance(axes, list) and len(axes) == 3
        and all(_performance_vector(axis, ((-4096, 4096),) * 3) for axis in axes),
        "Invalid performance axes",
    )
    x, y, z = (Vector(axis) for axis in axes)
    _performance_require(
        all(0.0001 <= axis.length <= 4096 for axis in (x, y, z))
        and x.cross(y).dot(z) > 1e-12,
        "Expected a right-handed performance joint",
    )


def _performance_check_model(bones, cubes):
    _performance_require(isinstance(bones, list) and 1 <= len(bones) <= 128, "Invalid bone count")
    names = set()
    for bone in bones:
        name, parent = bone["name"], bone["parent"]
        _performance_require(_performance_text(name, 63) and name not in names, "Invalid bone name")
        _performance_require(
            parent is None or type(parent) is int and 0 <= parent < len(bones), "Invalid bone parent"
        )
        _performance_require(
            _performance_vector(bone["pivot"], ((-4096, 4096),) * 3), "Invalid bone pivot"
        )
        names.add(name)
    for index in range(len(bones)):
        chain = set()
        while index is not None:
            _performance_require(index not in chain, "Cyclic bone parents")
            chain.add(index)
            index = bones[index]["parent"]
    _performance_require(isinstance(cubes, list) and len(cubes) <= 512, "Invalid cube count")
    for cube in cubes:
        _performance_require(
            type(cube["bone"]) is int and 0 <= cube["bone"] < len(bones)
            and _performance_vector(cube["center"], ((-4096, 4096),) * 3)
            and _performance_vector(cube["size"], ((0.00001, 4096),) * 3)
            and isinstance(cube["color"], list) and len(cube["color"]) == 3
            and all(type(channel) is int and 0 <= channel <= 255 for channel in cube["color"]),
            "Invalid performance cube",
        )


def _performance_read(scene, path):
    limit = 64 * 1024**2
    with Path(path).open("rb") as file:
        payload = file.read(limit + 1)
    _performance_require(len(payload) <= limit, "Performance data exceeds 64 MiB")
    record = json.loads(payload)
    _performance_require(
        type(record.get("version")) is int and record["version"] == 1, "Unsupported performance version"
    )
    revision = record.get("revision")
    _performance_require(
        revision is None or type(revision) is int and 0 <= revision < (1 << 64), "Invalid performance revision"
    )
    origin = record["origin"]
    _performance_require(
        scene.get("geonexis_compact") == 1 and isinstance(origin, list) and len(origin) == 3
        and all(type(component) is int for component in origin)
        and origin == list(scene.get("geonexis_world_origin_xyz", [])),
        "Open the matching compact Animatic Studio take",
    )
    frames, head, items = record["frames"], record["head"], record["items"]
    _performance_require(
        type(frames) is int and 1 <= frames <= 4096 and type(head) is int and 0 <= head < frames,
        "Invalid performance timeline",
    )
    _performance_require(isinstance(items, list) and len(items) <= 96, "Invalid performance item count")
    by_id, joint_count = {}, 0
    for item in items:
        ident, bones, cubes, samples = (item[key] for key in ("id", "bones", "cubes", "samples"))
        _performance_require(
            type(ident) is int and 1 <= ident < (1 << 64) and ident not in by_id
            and type(item["actor"]) is bool and _performance_text(item["name"], 1024)
            and _performance_text(item["model"], 1024),
            "Invalid or repeated performance item",
        )
        by_id[ident] = item
        _performance_check_model(bones, cubes)
        _performance_require(
            isinstance(samples, list) and len(samples) in (1, frames), "Invalid pose sample count"
        )
        joint_count += len(samples) * len(bones)
        _performance_require(joint_count <= 170000, "Performance exceeds 170,000 sampled joints")
        for index, sample in enumerate(samples):
            frame, joints = sample["frame"], sample["joints"]
            _performance_require(
                type(frame) is int and 0 <= frame < frames and (len(samples) == 1 or frame == index)
                and isinstance(joints, list) and len(joints) == len(bones),
                "Invalid performance sample",
            )
            for joint in joints:
                _performance_check_joint(joint)
    for item in items:
        link = item.get("attachment")
        if link is not None:
            target, bone = link["target"], link["bone"]
            _performance_require(
                not item["actor"] and type(target) is int and target in by_id and by_id[target]["actor"]
                and type(bone) is int and 0 <= bone < len(by_id[target]["bones"])
                and ("offset" not in link or _performance_vector(link["offset"], ((-32, 32),) * 3))
                and (len(by_id[target]["samples"]) == 1 or len(item["samples"]) == frames),
                "Invalid performance attachment",
            )
    return record


def _performance_position(point, origin):
    # Subtract at Python precision before passing coordinates to Blender floats.
    x, y, z = (world - base for world, base in zip(point, origin))
    return Vector((x, -z, y))


def _performance_matrix(joint, origin):
    # Input axes are columns. Change basis in both domain and range because
    # the rest mesh and bones are already expressed in Blender coordinates.
    axes = _PERFORMANCE_AXES
    rotation_scale = axes @ Matrix(joint["axes"]).transposed() @ axes.transposed()
    matrix = rotation_scale.to_4x4()
    matrix.translation = _performance_position(joint["p"], origin)
    return matrix


def _performance_root(item):
    root = next(index for index, bone in enumerate(item["bones"]) if bone["parent"] is None)
    return item["samples"][0]["joints"][root]["p"]


def _performance_armature(collection, item, view_layer):
    label = item["name"]
    data = bpy.data.armatures.new(label)
    data.display_type = "STICK"
    rig = bpy.data.objects.new(label, data)
    collection.objects.link(rig)
    rig[_PERFORMANCE_ID] = str(item["id"])
    rig["geonexis_source_model"] = item["model"]
    rig["geonexis_source_name"] = label
    view_layer.objects.active = rig
    rig.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")
    try:
        edits = []
        for bone in item["bones"]:
            edit = data.edit_bones.new(bone["name"])
            edit.head = _PERFORMANCE_AXES @ Vector(bone["pivot"])
            # +Y bones align their local frame to the converted model axes.
            edit.tail = edit.head + Vector((0, 0.125, 0))
            edits.append(edit)
        for edit, source in zip(edits, item["bones"]):
            if source["parent"] is not None:
                edit.parent = edits[source["parent"]]
    finally:
        bpy.ops.object.mode_set(mode="OBJECT")
        rig.select_set(False)
    return rig


def _performance_material(color):
    rgb = [channel / 255 for channel in color]
    linear = tuple(value / 12.92 if value <= 0.04045 else ((value + 0.055) / 1.055)**2.4 for value in rgb)
    material = bpy.data.materials.new("GX #{:02X}{:02X}{:02X}".format(*color))
    material.diffuse_color = (*linear, 1.0)
    material.use_nodes = True
    shader = next(node for node in material.node_tree.nodes if node.type == "BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = material.diffuse_color
    return material


def _performance_skin(source, materials):
    import base64
    import hashlib
    w, h = source["width"], source["height"]
    _performance_require(type(w) is int and type(h) is int and 1 <= w <= 512 and 1 <= h <= 512
                         and len(source["rgba"]) <= 1400000, "Invalid texture dimensions")
    pixels = base64.b64decode(source["rgba"], validate=True)
    _performance_require(len(pixels) == w * h * 4, "Missing texture data")
    key = (w, h, hashlib.sha256(pixels).digest())
    if key not in materials:
        label = "GX · " + key[2].hex()[:12]
        image = bpy.data.images.new(label, width=w, height=h, alpha=True)
        image.alpha_mode = "STRAIGHT"
        # Blender's generated byte buffer is addressed bottom to top in linear space.
        linear = [(v / 255 / 12.92 if v <= 10 else ((v / 255 + 0.055) / 1.055) ** 2.4) for v in range(256)]
        values = array("f")
        for y in reversed(range(h)):
            for offset in range(y*w*4, (y+1)*w*4, 4):
                r, g, b, a = pixels[offset:offset+4]
                values.extend((linear[r], linear[g], linear[b], a/255))
        image.pixels.foreach_set(values)
        image.update()
        image.pack()
        mat = _performance_material([255, 255, 255])
        mat.name = label
        nodes = mat.node_tree.nodes
        shader = next(n for n in nodes if n.type == "BSDF_PRINCIPLED")
        tex = nodes.new("ShaderNodeTexImage")
        tex.image = image
        tex.interpolation = "Closest"
        tex.location = (-350, 250)
        mat.node_tree.links.new(tex.outputs["Color"], shader.inputs["Base Color"])
        mat.node_tree.links.new(tex.outputs["Alpha"], shader.inputs["Alpha"])
        materials[key] = mat
    return materials[key]


def _performance_faces(item, data, materials, groups):
    images = item["images"]
    _performance_require(len(images) <= 8 and len(item["faces"]) <= 1000, "Too many surfaces")
    for image in images:
        data.materials.append(_performance_skin(image, materials))
    vertices, faces, uvs, slots, palette = [], [], [], [], {}
    for face in item["faces"]:
        bone = face["bone"]
        points, coords = face["positions"], face["uv"]
        _performance_require(type(bone) is int and 0 <= bone < len(item["bones"])
            and len(points) == len(coords) == 4
            and all(_performance_vector(p, ((-4096, 4096),) * 3) for p in points)
            and all(len(uv) == 2 and all(isinstance(n, (int, float)) and -4 <= n <= 4 for n in uv) for uv in coords),
            "Invalid face")
        index = face["texture"]
        if index is None:
            color = tuple(face["color"])
            _performance_require(len(color)==3 and all(type(v) is int and 0 <= v <= 255 for v in color), "Invalid tint")
            if color not in palette:
                if color not in materials:
                    materials[color] = _performance_material(color)
                palette[color] = len(data.materials)
                data.materials.append(materials[color])
            index = palette[color]
        else:
            _performance_require(type(index) is int and 0 <= index < len(images), "Invalid texture index")
        count = 3 if points[2] == points[3] else 4
        first = len(vertices)
        vertices.extend(_PERFORMANCE_AXES @ Vector(v) for v in points[:count])
        faces.append(tuple(range(first, first+count)))
        groups.setdefault(bone, []).extend(faces[-1])
        uvs.extend((u, 1-v) for u, v in coords[:count])
        slots.append(index)
    data.from_pydata(vertices, [], faces)
    data.polygons.foreach_set("material_index", slots)
    layer = data.uv_layers.new(name="UVMap")
    layer.uv.foreach_set("vector", array("f", (n for uv in uvs for n in uv)))


def _performance_mesh(collection, rig, item, materials):
    if not item["cubes"] and not item.get("faces"):
        return
    label = item["name"] + " · Mesh"
    data = bpy.data.meshes.new(label)
    obj = bpy.data.objects.new(label, data)
    collection.objects.link(obj)
    obj.parent = rig
    vertices, faces, slots, face_materials, groups = [], [], {}, [], {}
    if item.get("faces"):
        _performance_faces(item, data, materials, groups)
    else:
        corners = tuple(product((-0.5, 0.5), repeat=3))
        sides = ((0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3))
        for cube in item["cubes"]:
            color = tuple(cube["color"])
            if color not in slots:
                if color not in materials:
                    materials[color] = _performance_material(color)
                slots[color] = len(data.materials)
                data.materials.append(materials[color])
            first = len(vertices)
            for corner in corners:
                point = [center + direction * size for center, direction, size in zip(cube["center"], corner, cube["size"])]
                vertices.append(_PERFORMANCE_AXES @ Vector(point))
            faces.extend(tuple(first + index for index in side) for side in sides)
            face_materials.extend([slots[color]] * len(sides))
            groups.setdefault(cube["bone"], []).extend(range(first, first + len(corners)))
        data.from_pydata(vertices, [], faces)
        data.polygons.foreach_set("material_index", face_materials)
    data.update()
    for index, members in groups.items():
        group = obj.vertex_groups.new(name=item["bones"][index]["name"])
        group.add(members, 1.0, "REPLACE")
    obj.modifiers.new("GX rigid parts", "ARMATURE").object = rig


def _performance_pose(rig, item, target):
    sources, samples = item["bones"], item["samples"]
    bones = [rig.pose.bones[source["name"]] for source in sources]
    properties = ("location", "rotation_quaternion", "scale")
    for bone in bones:
        bone.rotation_mode = "QUATERNION"
    offsets = []
    for bone in bones:
        rest = bone.bone.matrix_local
        parent = bone.parent
        offsets.append(rest.inverted() @ parent.bone.matrix_local if parent else rest.inverted())

    channels = [[array("f") for _ in range(10)] for bone in bones]
    previous_rotations = [None] * len(bones)
    anchor = _performance_root(item)
    for sample in samples:
        if target is None:
            matrices = [_performance_matrix(joint, anchor) for joint in sample["joints"]]
        else:
            target_samples = target["samples"]
            target_sample = target_samples[0 if len(target_samples) == 1 else sample["frame"]]
            carrier = target_sample["joints"][item["attachment"]["bone"]]
            pivot = carrier["p"]
            inverse = _performance_matrix(carrier, pivot).inverted()
            matrices = [inverse @ _performance_matrix(joint, pivot) for joint in sample["joints"]]
        for index, (bone, source, pose) in enumerate(zip(bones, sources, matrices)):
            parent = source["parent"]
            pose_relative = matrices[parent].inverted() @ pose if parent is not None else pose
            position, rotation, scale = (offsets[index] @ pose_relative).decompose()
            if len(samples) == 1:
                bone.location, bone.rotation_quaternion, bone.scale = position, rotation, scale
                continue
            # Q and -Q are the same pose. Keep their signs continuous for scrubbing.
            previous = previous_rotations[index]
            if previous is not None:
                rotation.make_compatible(previous)
            previous_rotations[index] = rotation
            for values, value in zip(channels[index], (*position, *rotation, *scale)):
                values.extend((sample["frame"] + 1, value))
    if len(samples) == 1:
        return
    action = bpy.data.actions.new(item["name"] + " · Performance")
    rig.animation_data_create().action = action
    for bone, curves in zip(bones, channels):
        indexes = ((0, 3), (3, 7), (7, 10))
        for prop, (start, end) in zip(properties, indexes):
            for index, values in enumerate(curves[start:end]):
                path = bone.path_from_id(prop)
                curve = action.fcurve_ensure_for_datablock(rig, path, index=index, group_name=bone.name)
                points = curve.keyframe_points
                points.add(len(samples))
                points.foreach_set("co", values)
                for point in points:
                    point.interpolation = "LINEAR"
                curve.update()


def import_performance(scene, path):
    """Build editable props and actors in the current scene from a validated snapshot."""
    snapshot = _performance_read(scene, path)
    context = bpy.context
    _performance_require(context.scene == scene and context.mode == "OBJECT", "Expected an open object-mode take")
    _performance_require(_PERFORMANCE not in scene, "Performance already imported")
    collections = {}
    # Keep compact terrain roots and the take's render rig as named by their readers.
    for actor, label in _PERFORMANCE_COLLECTIONS.items():
        group = bpy.data.collections.new(label)
        group[_PERFORMANCE] = "actor" if actor else "prop"
        scene.collection.children.link(group)
        collections[actor] = group
    selection, active = list(context.selected_objects), context.view_layer.objects.active
    materials = {}
    items = {item["id"]: item for item in snapshot["items"]}
    rigs = {}
    for obj in selection:
        obj.select_set(False)
    try:
        for item in snapshot["items"]:
            group = collections[item["actor"]]
            rig = _performance_armature(group, item, context.view_layer)
            rigs[item["id"]] = rig
            _performance_mesh(group, rig, item, materials)
        for ident, item in items.items():
            rig, link = rigs[ident], item.get("attachment")
            target = None
            if link is None:
                rig.location = _performance_position(_performance_root(item), snapshot["origin"])
            else:
                target = items[link["target"]]
                bone = target["bones"][link["bone"]]["name"]
                rig.parent = rigs[link["target"]]
                rig.parent_type, rig.parent_bone = "BONE", bone
                # Bone parenting uses the tail. Place the new rig at the joint pivot.
                length = rig.parent.data.bones[bone].length
                rig.matrix_parent_inverse = Matrix.Translation((0, -length, 0))
                if "offset" in link:
                    rig["geonexis_source_attachment_offset_xyz"] = link["offset"]
            _performance_pose(rig, item, target)
    finally:
        for obj in selection:
            obj.select_set(True)
        context.view_layer.objects.active = active
    scene[_PERFORMANCE] = 1
    if snapshot.get("revision") is not None:
        scene[_PERFORMANCE_REVISION] = str(snapshot["revision"])
    scene.frame_start, scene.frame_end = 1, snapshot["frames"]
    scene.render.fps, scene.render.fps_base = _PERFORMANCE_FPS, 1.0
    scene.frame_set(snapshot["head"] + 1)


def verify_performance(scene, path):
    """Reject a reopened copy with missing objects, bindings, or sampled poses."""
    snapshot = _performance_read(scene, path)
    _performance_require(
        scene[_PERFORMANCE] == 1 and scene.frame_start == 1 and scene.frame_end == snapshot["frames"]
        and scene.frame_current == snapshot["head"] + 1
        and scene.render.fps == _PERFORMANCE_FPS and scene.render.fps_base == 1,
        "Performance timeline did not survive",
    )
    if snapshot.get("revision") is not None:
        _performance_require(
            scene.get(_PERFORMANCE_REVISION) == str(snapshot["revision"]), "Performance revision did not survive"
        )
    groups = {col[_PERFORMANCE]: col for col in scene.collection.children if _PERFORMANCE in col}
    _performance_require(set(groups) == {"actor", "prop"}, "Missing performance collections")
    rigs = {obj[_PERFORMANCE_ID]: obj for group in groups.values() for obj in group.objects if _PERFORMANCE_ID in obj}
    _performance_require(set(rigs) == {str(item["id"]) for item in snapshot["items"]}, "Missing performance rigs")
    items = {item["id"]: item for item in snapshot["items"]}
    for item in snapshot["items"]:
        rig = rigs[str(item["id"])]
        group = groups["actor" if item["actor"] else "prop"]
        _performance_require(
            rig.name in group.objects and rig.type == "ARMATURE" and len(rig.data.bones) == len(item["bones"])
            and rig["geonexis_source_model"] == item["model"] and rig["geonexis_source_name"] == item["name"],
            "Performance rig did not survive",
        )
        link = item.get("attachment")
        if link is not None:
            target = link["target"]
            _performance_require(
                rig.parent == rigs[str(target)] and rig.parent_type == "BONE"
                and rig.parent_bone == items[target]["bones"][link["bone"]]["name"],
                "Performance attachment did not survive",
            )
        for source in item["bones"]:
            bone = rig.data.bones[source["name"]]
            parent = source["parent"]
            _performance_require(
                (bone.parent.name if bone.parent else None) == (item["bones"][parent]["name"] if parent is not None else None)
                and (bone.head_local - _PERFORMANCE_AXES @ Vector(source["pivot"])).length < 0.0002,
                "Performance bone hierarchy or pivot did not survive",
            )
        if item["cubes"] or item.get("faces"):
            children = [obj for obj in group.objects if obj.type == "MESH" and obj.parent == rig]
            _performance_require(
                len(children) == 1 and len(children[0].data.polygons) == (len(item.get("faces", [])) or 6 * len(item["cubes"]))
                and any(mod.type == "ARMATURE" and mod.object == rig for mod in children[0].modifiers),
                "Performance mesh binding did not survive",
            )
            if item.get("faces"):
                mesh = children[0].data
                _performance_require(mesh.uv_layers.active and all(
                    any(n.type == "TEX_IMAGE" and n.image and n.image.packed_file for n in mesh.materials[i].node_tree.nodes)
                    for i in range(len(item["images"]))), "Missing packed textures")
        if len(item["samples"]) > 1:
            _performance_require(
                rig.animation_data and rig.animation_data.action
                and tuple(rig.animation_data.action.curve_frame_range) == (1, snapshot["frames"]),
                "Performance action did not survive",
            )
    # A few representative frames prove the reopened depsgraph evaluates the Action.
    # Avoid updating a potentially large terrain at every baked frame.
    try:
        for frame in sorted({0, snapshot["head"], snapshot["frames"] - 1}):
            scene.frame_set(frame + 1)
            graph = bpy.context.evaluated_depsgraph_get()
            for item in snapshot["items"]:
                rig = rigs[str(item["id"])].evaluated_get(graph)
                samples = item["samples"]
                joints = samples[0 if len(samples) == 1 else frame]["joints"]
                for bone, joint in zip(item["bones"], joints):
                    actual = rig.matrix_world @ rig.pose.bones[bone["name"]].matrix
                    expected = _performance_matrix(joint, snapshot["origin"])
                    _performance_require(
                        all(abs(a - e) <= 0.0002 + abs(e) * 2e-7 for r, s in zip(actual, expected) for a, e in zip(r, s)),
                        "Performance pose did not survive",
                    )
    finally:
        scene.frame_set(snapshot["head"] + 1)
