"""Reproducible, editable transform keys. No physics, scripts or drivers."""
import math
import mob_motion
from mob_shapes import SPECIES


def validate(a):
    types = (a.entity_types or "").split(",")
    if a.entity_models and not a.entity_types:
        raise ValueError("Choisis les types d’entités à afficher.")
    if a.motion is None and a.timeline is None:
        a.motion = ()
        return
    names = (a.motion or "").split(",")
    if (not a.timeline or len(names) != len(set(names)) or
            not set(names) <= {"armor_stand", "item", "plants", "idle", "walk"}
            or {"walk","idle"} <= set(names)):
        raise ValueError("Mouvements ou plage d’animation invalides.")
    for kind in names:
        enabled = any(t in SPECIES for t in types) if kind in ("walk","idle") else kind in types
        if kind != "plants" and (not a.entity_models or not enabled):
            raise ValueError("Le mouvement nécessite un modèle d’entité sélectionné.")
    start, end, fps = a.timeline
    if not (1 <= start < end <= 24000 and 1 <= fps <= 120):
        raise ValueError("Animation limitée aux images 1 à 24 000 et à 1–120 images/s.")
    if {"walk", "idle"}.intersection(names) and end-start < 2:
        raise ValueError("Prévois au moins trois images pour une boucle de créature.")
    a.motion = names


def budget(a, rows):
    mob_keys = mob_motion.cost(a, rows)
    if not a.motion:
        return
    start, end, fps = a.timeline
    # At most sixteen sample times every four seconds, plus the endpoint.
    steps = math.ceil((end-start)*4/fps)+1
    count = sum(6 if row["id"] == "minecraft:armor_stand" else 2
                for row in rows if row["id"][10:] in a.motion)
    if steps*count+mob_keys > 65536:
        raise ValueError("Plus de 65 536 clés d’entités. Réduis le cadre ou la durée.")


def animate(a, row, root, joints):
    kind = row["id"][10:]
    if kind in SPECIES:
        return mob_motion.animate(a,row,root,joints)
    if kind not in a.motion:
        return 0
    start, end, fps = a.timeline
    steps = math.ceil((end-start)*4/fps)
    if kind == "armor_stand":
        head, arm = joints["head"], joints["right_arm"]
        head_base = head.rotation_euler.copy()
        arm_base = arm.rotation_euler.copy()
    else:
        height, angle = root.location.z, root.rotation_euler.z
    for n in range(steps+1):
        frame = min(start+n*fps/4, end)
        t = (frame-start)/fps
        if kind == "item":
            root.location.z = height + 0.075 * math.sin(math.pi*t)
            root.rotation_euler.z = angle + math.pi*t/2
            root.keyframe_insert("location", index=2, frame=frame)
            root.keyframe_insert("rotation_euler", index=2, frame=frame)
        else:
            # Start and end each four-second salute at the stored pose.
            phase = t % 4
            u = min(1., phase/1.0, (4-phase)/1.25)
            lift = u*u*(3-2*u)
            wave = math.sin((phase-1)*math.pi*2)*lift
            head.rotation_euler = head_base
            arm.rotation_euler = arm_base
            head.rotation_euler.z += math.radians(14)*lift
            head.rotation_euler.x += math.radians(4)*wave
            # Clear the face with the equipped hand, then wave out to the side.
            arm.rotation_euler.x -= math.radians(8)*lift
            arm.rotation_euler.y += math.radians(116)*lift + math.radians(13)*wave
            head.keyframe_insert("rotation_euler", frame=frame)
            arm.keyframe_insert("rotation_euler", frame=frame)
    root["gx_motion"] = "salute" if kind == "armor_stand" else "spin"
    return 1


def finish(a, scene, result, check_active):
    if not a.motion:
        return
    start, end, fps = a.timeline
    if "plants" in a.motion:
        from block_motion import animate as sway
        result["moving_blocks"] = sway(scene, start, end, fps, check_active=lambda: check_active(a.watch))
        scene["geonexis_moving_blocks"] = result["moving_blocks"]
    scene["geonexis_motion"] = ",".join(a.motion)
    scene.render.fps, scene.render.fps_base = fps, 1
    scene.frame_start, scene.frame_end = start, end
    scene.frame_set(start)
