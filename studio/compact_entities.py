"""Opt-in saved anchors. No arbitrary NBT values or executable scene data."""
import json
import math
import os
import re
import subprocess
import tempfile
import time


def read_anchors(a, scratch, check_active):
    x0, z0, x1, z1 = a.bounds
    bounds = a.xz_range or (16*x0, 16*z0, 16*x1+15, 16*z1+15)
    y0, y1 = map(int, a.y_range.split(",")) if a.y_range else (-2048, 2047)
    low, high = (bounds[0], y0, bounds[1]), (bounds[2], y1, bounds[3])
    types = a.entity_types.split(",")
    if len(types) > 17 or any(not re.fullmatch("[a-z_]{1,32}", t) for t in types):
        raise ValueError("Liste de types d’entités invalide.")
    cmd = [a.engine, "entities", a.world, *low, *high, a.entity_types]
    if a.entity_models:
        cmd.append("--models")
    flags = subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0
    with tempfile.TemporaryFile(dir=scratch) as out, tempfile.TemporaryFile(dir=scratch) as err:
        deadline = time.monotonic() + 120
        with subprocess.Popen(list(map(str, cmd)), stdin=subprocess.DEVNULL, stdout=out,
                              stderr=err, creationflags=flags) as worker:
            try:
                while worker.poll() is None:
                    check_active(a.watch)
                    if time.monotonic() >= deadline:
                        raise TimeoutError("Lecture des entités trop longue. Réduis le cadre.")
                    time.sleep(0.05)
            finally:
                if worker.poll() is None:
                    worker.kill()
        if worker.returncode:
            err.seek(0)
            raise ValueError("Lecture des entités impossible · " + err.read(512).decode("utf8", "replace"))
        out.seek(0)
        raw = out.read(12 * 1024**2 + 1)
        if len(raw) > 12 * 1024**2:
            raise ValueError("Rapport d’entités trop grand.")
        values = json.loads(raw)
    if not isinstance(values, list) or len(values) > (1024 if a.entity_models else 4096):
        raise ValueError("Nombre de repères invalide.")
    allowed = {"minecraft:" + t for t in types}
    slots = {"item", "feet", "legs", "chest", "head", "mainhand", "offhand"}
    for row in values:
        if a.entity_models and isinstance(row, dict):
            validate_model(row.get("model"))
        keys = {"id", "pos", "rotation", "items", "pose", "visual", "frame_turns"}
        if a.entity_models:
            keys.add("model")
        if not isinstance(row, dict) or set(row) != keys or row["id"] not in allowed:
            raise ValueError("Type d’entité imprévu.")
        pos, angles, items = row["pos"], row["rotation"], row["items"]
        if (not isinstance(pos, list) or len(pos) != 3 or not isinstance(angles, list) or len(angles) != 2
                or any(type(v) not in (int, float) or not math.isfinite(v) for v in pos + angles)
                or any(abs(v) > 1e7 for v in angles)
                or any(not lo <= v < hi + 1 for v, lo, hi in zip(pos, low, high))):
            raise ValueError("Position ou rotation d’entité invalide.")
        if (not isinstance(items, dict) or not items.keys() <= slots
                or any(not isinstance(v, str) or len(v) > 170
                       or not valid_resource(v) for v in items.values())):
            raise ValueError("Équipement invalide.")
        pose, visual, turns = row["pose"], row["visual"], row["frame_turns"]
        if (not isinstance(pose, dict) or not pose.keys() <= {"head", "body", "left_arm", "right_arm",
                                                              "left_leg", "right_leg"}
                or any(not isinstance(v, list) or len(v) != 3 or
                       any(type(n) not in (int, float) or not math.isfinite(n) or abs(n) > 1e7 for n in v)
                       for v in pose.values())):
            raise ValueError("Pose de porte-armure invalide.")
        if visual is not None and not valid_resource(visual):
            raise ValueError("Identifiant visuel invalide.")
        if turns is not None and (type(turns) is not int or not 0 <= turns <= 7):
            raise ValueError("Rotation du cadre invalide.")
    return values


def valid_resource(value):
    return (isinstance(value, str) and len(value) <= 170
            and re.fullmatch(r"[a-z0-9._-]+:[a-z0-9._/-]+", value)
            and all(part not in ("", ".", "..") for part in value.replace(":", "/").split("/")))


def validate_model(model):
    if not isinstance(model, dict) or set(model) - {"trims","mob"} != {"flags", "state", "transform", "dyes"}:
        raise ValueError("Rapport des modèles incomplet.")
    mob = model.get("mob", {})
    if (not isinstance(mob, dict) or not mob.keys() <= {"baby","variant","color","sheared"}
            or any(type(mob[k]) is not bool for k in ("baby","sheared") if k in mob)
            or "variant" in mob and not valid_resource(mob["variant"])
            or "color" in mob and (type(mob["color"]) is not int or not 0 <= mob["color"] <= 15)):
        raise ValueError("Caractéristiques de créature invalides.")
    trims = model.get("trims", {})
    if (not isinstance(trims, dict) or not trims.keys() <= {"head", "chest", "legs", "feet"}
            or any(not isinstance(pair, list) or len(pair) != 2 or not all(map(valid_resource, pair))
                   for pair in trims.values())):
        raise ValueError("Ornement d’armure invalide.")
    dyes = model["dyes"]
    if (not isinstance(dyes, dict) or not dyes.keys() <= {"item","head","chest","legs","feet","mainhand","offhand"}
            or any(type(v) is not int or not 0 <= v <= 0xffffff for v in dyes.values())):
        raise ValueError("Couleur d’équipement invalide.")
    flags, state = model["flags"], model["state"]
    if (not isinstance(flags, dict) or not flags.keys() <= {"small","invisible","no_base_plate","show_arms","marker"}
            or any(type(v) is not bool for v in flags.values())
            or not isinstance(state, dict) or len(state) > 16 or
            any(not isinstance(s, str) or not re.fullmatch("[a-z0-9_-]{1,48}", s)
                for pair in state.items() for s in pair)):
        raise ValueError("État du modèle invalide.")
    tr = model["transform"]
    if tr is None:
        return
    sizes = {"matrix": (16,4096), "translation": (3,4096), "scale": (3,256),
             "left_rotation": (4,2), "right_rotation": (4,2)}
    if not isinstance(tr, dict) or tr.keys() != sizes.keys():
        raise ValueError("Composants de transformation invalides.")
    for key, (size, limit) in sizes.items():
        value = tr[key]
        if value is not None and (not isinstance(value, list) or len(value) != size or
                any(type(v) not in (int,float) or not math.isfinite(v) or abs(v) > limit for v in value)):
            raise ValueError("Transformation d’affichage invalide.")


def display_matrix(tr):
    from mathutils import Matrix, Quaternion
    def rotation(values):
        x,y,z,w = values or (0,0,0,1)
        q = Quaternion((w,x,y,z))
        if q.magnitude < 1e-6:
            raise ValueError("Quaternion d’affichage nul.")
        return q.normalized().to_matrix().to_4x4()
    if tr["matrix"] is not None:
        raw = tr["matrix"]
        if raw[12:] != [0,0,0,1] or any(abs(raw[i]) > 256 for i in (0,1,2,4,5,6,8,9,10)):
            raise ValueError("Matrice d’affichage non affine ou trop grande.")
        matrix = Matrix([raw[i:i+4] for i in range(0,16,4)])
    else:
        matrix = (Matrix.Translation(tr["translation"] or (0,0,0)) @ rotation(tr["left_rotation"])
                  @ Matrix.Diagonal([*(tr["scale"] or (1,1,1)),1]) @ rotation(tr["right_rotation"]))
    axes = Matrix(((1,0,0,0),(0,0,-1,0),(0,1,0,0),(0,0,0,1)))
    return axes @ matrix @ axes.transposed()


def add_anchors(a, scene, anchors, position, check_active, pack, folder, result):
    import bpy
    import entity_motion
    result["entity_anchors"] = len(anchors)
    scene["geonexis_entity_types"] = a.entity_types
    scene["geonexis_entity_anchors"] = len(anchors)
    if a.entity_models:
        result.update(entity_models=0, entity_fallbacks=0, moving_entities=0)
        scene["geonexis_entity_models"] = 0
    if not anchors:
        return
    entity_motion.budget(a, anchors)
    group = bpy.data.collections.new("Animatic Studio Entities")
    scene.collection.children.link(group)
    if a.entity_models:
        from entity_models import Models
        models = Models(pack, folder, group)
    for i, row in enumerate(anchors):
        if i % 8 == 0:
            check_active(a.watch)
        obj = bpy.data.objects.new(f"GX {row['id'][10:]} {i+1:04d}", None)
        obj.location = position(row["pos"], a.origin)
        # Local +Z points along Minecraft's look vector in Blender space.
        yaw, pitch = map(math.radians, row["rotation"])
        obj.rotation_euler = (math.pi / 2 + pitch, 0, -yaw)
        obj.empty_display_type = "SINGLE_ARROW"
        obj.empty_display_size = 0.6
        obj.show_in_front = True
        obj.hide_render = True
        obj["gx_entity_id"] = row["id"]
        obj["gx_entity_pos"] = row["pos"]
        obj["gx_entity_rotation"] = row["rotation"]
        for key, value in row["items"].items():
            obj["gx_equipment_" + key] = value
        for key, value in row["pose"].items():
            obj["gx_pose_" + key] = value
        if row["visual"] is not None:
            obj["gx_visual_id"] = row["visual"]
        if row["frame_turns"] is not None:
            obj["gx_frame_eighth_turns"] = row["frame_turns"]
        group.objects.link(obj)
        if a.entity_models:
            obj.empty_display_type = "PLAIN_AXES"
            obj.empty_display_size = 0.09
            obj.show_in_front = obj.hide_render = False
            obj.rotation_euler = (pitch, 0, -yaw)
            row.update(row.pop("model"))
            root = obj
            if row["transform"] is not None:
                root = bpy.data.objects.new("GX Display Transform", None)
                group.objects.link(root)
                root.parent = obj
                # Preserve affine shear without decomposing into object TRS.
                root.matrix_parent_inverse = display_matrix(row["transform"])
                root.empty_display_size = 0.06
            joints = models.build(row, root)
            result["moving_entities"] += entity_motion.animate(a, row, obj, joints)
            result["entity_models"] += 1
            result["entity_fallbacks"] += int(bool(root.get("gx_entity_fallback")))
    if a.entity_models:
        for key in ("entity_models", "entity_fallbacks", "moving_entities"):
            scene["geonexis_" + key] = result[key]
