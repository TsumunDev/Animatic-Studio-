"""A reviewed camera update is always a sibling .blend. Never save the input."""
import hashlib
import json
from pathlib import Path

_PRODUCTION = "gx_production_v1"
_PROD_LIMIT = 2 << 20


def _prod_bytes(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, allow_nan=False,
                      separators=(",", ":")).encode()


def _prod_hash(value):
    return hashlib.sha256(_prod_bytes(value)).hexdigest()


def _prod_read(path, limit=_PROD_LIMIT):
    if path.resolve(strict=True) != path or not path.is_file():
        raise ValueError("Fichier de production absent ou redirigé")
    with path.open("rb") as stream:
        raw = stream.read(limit + 1)
    if len(raw) > limit:
        raise ValueError("Fichier de production trop volumineux")
    return json.loads(raw)


def _prod_write(path, value, limit=_PROD_LIMIT):
    raw = _prod_bytes(value)
    if len(raw) > limit:
        raise ValueError("Manifeste trop volumineux")
    with path.open("xb") as stream:
        stream.write(raw)


def _prod_action(owner, obj):
    animation = owner.animation_data
    if not animation:
        return None
    if animation.drivers or animation.nla_tracks:
        raise ValueError("Pilote ou piste NLA sur la caméra")
    action = animation.action
    if not action:
        return None
    if (action.users != len(action.slots) or action.library or not 1 <= len(action.slots) <= 2
            or len(action.layers) != 1 or any(len(s.users()) != 1 or s.users()[0] not in (obj, obj.data)
                                             for s in action.slots)):
        raise ValueError("Action de caméra partagée ou complexe")
    layer = action.layers[0]
    if len(layer.strips) != 1 or layer.strips[0].type != 'KEYFRAME':
        raise ValueError("Action de caméra non prise en charge")
    bag = layer.strips[0].channelbag(animation.action_slot)
    if not bag:
        raise ValueError("Piste de caméra introuvable")
    if len(bag.fcurves) > 12:
        raise ValueError("Courbes supplémentaires sur la caméra")
    result = []
    for curve in bag.fcurves:
        if curve.modifiers or curve.sampled_points or len(curve.keyframe_points) > 4096:
            raise ValueError("Courbe modifiée sur la caméra")
        result.append([curve.data_path, curve.array_index, curve.mute, curve.lock, curve.extrapolation,
                       [[list(k.co), k.interpolation, k.easing, k.handle_left_type,
                         k.handle_right_type, list(k.handle_left), list(k.handle_right)]
                        for k in curve.keyframe_points]])
    return _prod_hash(result)


def _prod_camera(obj):
    data = obj.data
    if (obj.type != "CAMERA" or obj.constraints or obj.parent or obj.library or data.library
            or data.users != 1 or obj.rotation_mode != "QUATERNION" or len(obj.users_scene) != 1):
        raise ValueError("Caméra liée, partagée, contrainte ou reparentée")
    return {
        "identity": [obj.get("gx_shot"), obj.get("gx_camera"), obj.get("gx_revision")],
        "projection": [data.type, data.sensor_fit, data.sensor_width, data.sensor_height,
                       data.shift_x, data.shift_y, obj["gx_aspect"]],
        "transform": [list(obj.location), list(obj.rotation_quaternion), list(obj.scale),
                      list(obj.delta_location), list(obj.delta_rotation_quaternion), list(obj.delta_scale)],
        "lens": [data.lens, data.ortho_scale],
        "motion": _prod_action(obj,obj), "lens_curve": _prod_action(data,obj),
        "stops": list(obj.get("gx_camera_keys", [])),
    }


def _prod_index(scene, snapshot):
    if (scene.frame_start != 1 or scene.frame_end != snapshot["frames"] or scene.render.fps != 24
            or scene.render.fps_base != 1 or list(scene["geonexis_world_origin_xyz"]) != snapshot["origin"]):
        raise ValueError("Cadence, origine ou durée de production différente")
    objects, actors = {}, {}
    for obj in scene.objects:
        for tag, container in (("gx_shot", objects), ("geonexis_performance_id", actors)):
            if tag in obj:
                key = obj[tag]
                if not isinstance(key, str) or key in container:
                    raise ValueError("Identifiant Animatic Studio absent ou en double")
                container[key] = obj
    shots = snapshot["shots"]
    if (not 1 <= len(shots) <= 160 or len(shots) != len(objects)
            or set(objects) != {str(s["id"]) for s in shots}
            or set(actors) != {str(i["id"]) for i in snapshot["items"]}):
        raise ValueError("Caméra ou acteur absent de la production")
    cursor = 1
    markers = sorted([(m.frame, m.camera) for m in scene.timeline_markers if m.camera],
                     key=lambda row: row[0])
    if len(markers) != len(shots):
        raise ValueError("Marqueurs de montage ambigus")
    for shot, marker in zip(shots, markers):
        obj = objects[str(shot["id"])]
        if (marker != (cursor, obj) or obj.type != "CAMERA"
                or obj.get("gx_camera") != str(shot["camera"])
                or obj.get("gx_revision") != str(shot["revision"])):
            raise ValueError("Marqueur ou caméra de plan incompatible")
        cursor += shot["frames"]
    if cursor != snapshot["frames"] + 1:
        raise ValueError("Montage incomplet")
    return objects, actors


def _prod_native(snapshot):
    cursor = 0
    shots = []
    for s in snapshot["shots"]:
        view = s["views"][0]
        shots.append({"id": s["id"], "camera": s["camera"], "revision": s["revision"],
                      "native_start": cursor, "blender_start": cursor + 1, "frames": s["frames"],
                      "aspect": view["aspect"], "lens": view["fov"], "ortho": view["ortho"],
                      "framing": _prod_hash([s["views"], s.get("camera_keys", [])])})
        cursor += s["frames"]
    actors = {str(i["id"]): {"model": i["model"], "rig": _prod_hash([i["bones"], i["cubes"]]),
                             "material": _prod_hash([i.get("faces"), i.get("images")]),
                             "motion": _prod_hash(i["samples"]),
                             "attachment": _prod_hash(i.get("attachment"))} for i in snapshot["items"]}
    return {"frames": snapshot["frames"], "origin": snapshot["origin"], "fps": 24,
            "shots": shots, "actors": actors, "snapshot": _prod_hash(snapshot)}


def _prod_art(scene, actors):
    # Compare values again after save/reopen, independently of Blender object names.
    if len(scene.objects) > 200000 or len(bpy.data.materials) > 8192:
        raise ValueError("Production trop grande pour la vérification")
    lights = sorted(_prod_hash([list(o.location), list(o.data.color), o.data.energy, o.data.type])
                    for o in scene.objects if o.type == "LIGHT")
    materials = []
    for mat in bpy.data.materials:
        inputs = []
        if mat.node_tree:
            if len(mat.node_tree.nodes) > 1024:
                raise ValueError("Matériau trop complexe pour la vérification")
            for node in mat.node_tree.nodes:
                for socket in node.inputs:
                    v = getattr(socket, "default_value", None)
                    if isinstance(v, (int, float, str)):
                        inputs.append(v)
                    elif v is not None and hasattr(v, "__len__") and socket.type in {"RGBA", "VECTOR"}:
                        inputs.append(list(v))
        materials.append(_prod_hash([list(mat.diffuse_color), inputs]))
    rigs = {}
    for key, obj in actors.items():
        if obj.type != "ARMATURE" or len(obj.pose.bones) > 512:
            raise ValueError("Armature absente ou inattendue")
        rigs[key] = _prod_hash([[b.name, [list(row) for row in b.matrix_basis],
                                 [c.type for c in b.constraints]] for b in obj.pose.bones])
    if sum(len(obj.pose.bones) for obj in actors.values()) > 8192:
        raise ValueError("Nombre d’os excessif")
    times = {1,scene.frame_end}
    for marker in scene.timeline_markers:
        if marker.camera:
            times.update((marker.frame, max(1,marker.frame-1)))
    times = sorted(times)
    if len(times) > 16:
        times = [times[i*(len(times)-1)//15] for i in range(16)]
    samples = {}
    try:
        for t in times:
            scene.frame_set(t)
            graph = bpy.context.evaluated_depsgraph_get()
            for key, obj in actors.items():
                rig = obj.evaluated_get(graph)
                sample = [[round(v,5) for row in bone.matrix for v in row] for bone in rig.pose.bones]
                samples.setdefault(key, []).append([t, _prod_hash(sample)])
    finally:
        scene.frame_set(1)
    return {"lights": _prod_hash(lights), "materials": _prod_hash(sorted(materials)),
            "pose_samples":samples,
            "rigs": rigs, "collections": len(bpy.data.collections),
            "libraries": sorted(lib.filepath.replace("\\", "/") for lib in bpy.data.libraries)}


def _prod_seal(scene, directory, snapshot, context, prior=None, keep=None, preserved=None):
    cameras, actors = _prod_index(scene, snapshot)
    original = scene.frame_current
    try:
        scene.frame_set(1)
        signatures = {k: keep[k] if keep and k in keep else _prod_camera(obj)
                      for k, obj in cameras.items()}
        record = {"version": 1, "context": context, "prior": prior, "preserved": preserved or {},
                  "native": _prod_native(snapshot), "cameras": signatures,
                  "blender": _prod_art(scene, actors), "file": "Cameras.blend",
                  "registry": _prod_hash(_prod_read(directory / "cameras.json", 256 << 10))}
        scene[_PRODUCTION] = _prod_hash(record)
        _prod_write(directory / "production.json", record)
        return record
    finally:
        scene.frame_set(original)


def _prod_load(scene, directory):
    record = _prod_read(directory / "production.json")
    snapshot = _prod_read(directory / "performance.json", 64 << 20)
    if (record.get("version") != 1 or scene.get(_PRODUCTION) != _prod_hash(record)
            or record["native"]["snapshot"] != _prod_hash(snapshot)
            or record["registry"] != _prod_hash(_prod_read(directory / "cameras.json", 256 << 10))):
        raise ValueError("Manifeste différent de la production. Conserve Blender ou livre une nouvelle copie.")
    cameras, actors = _prod_index(scene, snapshot)
    return record, snapshot, cameras, actors


def _prod_deltas(record, current, key, camera, art, cameras=None):
    old = record["native"]
    new = _prod_native(current)
    rows = []
    if (old["origin"] != new["origin"] or old["frames"] != new["frames"]
            or [(s["id"], s["frames"]) for s in old["shots"]] !=
               [(s["id"], s["frames"]) for s in new["shots"]]):
        raise ValueError("Origine, ordre ou durée modifiés. Nouvelle copie complète requise.")
    found = False
    choices = []
    for a, b in zip(old["shots"], new["shots"]):
        if a != b:
            chosen = str(a["id"]) == key
            if chosen:
                found = True
            reason = "disponible · revoir les rendus"
            if cameras is not None:
                token = str(a["id"])
                try:
                    actual = _prod_camera(cameras[token])
                    changed = [field for field, value in actual.items()
                               if record["cameras"][token].get(field) != value]
                    if changed:
                        reason = "conflit Blender · conserver la caméra retouchée"
                    else:
                        choices.append(a["id"])
                except ValueError as error:
                    reason = f"conflit Blender · {error}"
            rows.append("P%02d · caméra %s → %s · %.2f° → %.2f° · format %.3f → %.3f · %s" %
                        (a["id"], a["camera"], b["camera"], a["lens"], b["lens"], a["aspect"], b["aspect"],
                         reason))
    for actor in sorted(set(old["actors"]) | set(new["actors"])):
        for field, label in (("rig", "squelette"), ("motion", "animation"),
                             ("material", "matière"), ("attachment", "attache")):
            if old["actors"].get(actor, {}).get(field) != new["actors"].get(actor, {}).get(field):
                rows.append(f"Acteur {actor} · {label} du plateau différente · Blender conservé")
    for field, label in (("lights", "Éclairage"), ("materials", "Matériaux"),
                         ("rigs", "Armatures"), ("pose_samples","Poses aux coupes"),
                         ("collections", "Collections"), ("libraries", "Liens")):
        if art[field] != record["blender"][field]:
            rows.append(f"{label} · modification Blender conservée")
    try:
        actual = _prod_camera(camera)
        differences = [field for field, value in actual.items() if record["cameras"][key].get(field) != value]
        if differences:
            names = {"identity":"identité","projection":"projection","transform":"position ou rotation",
                     "lens":"focale","motion":"courbe de mouvement","lens_curve":"courbe de focale",
                     "stops":"jalons"}
            rows.append("Conflit caméra Blender · " + ", ".join(names[d] for d in differences))
            return rows, choices if cameras is not None else False
    except ValueError as error:
        rows.append("Conflit caméra Blender · " + str(error))
        return rows, choices if cameras is not None else False
    if not found:
        rows.append("Caméra du plan inchangée · aucune mise à jour nécessaire.")
    return rows, choices if cameras is not None else found


def _prod_validate_camera(scene, obj, shot, offset, origin):
    views = shot["views"]
    if obj["gx_aspect"] != views[0]["aspect"] and not math.isclose(
            obj["gx_aspect"], views[0]["aspect"], rel_tol=1e-6):
        raise ValueError("Format non conservé")
    frames = shot["frames"]
    sample = sorted({0, frames - 1, frames // 2, *shot.get("camera_keys", [])})
    for at in sample:
        scene.frame_set(offset + at + 1)
        actual = obj.evaluated_get(bpy.context.evaluated_depsgraph_get())
        view = views[at if len(views) > 1 else 0]
        p, q = transform(view["eye"], view["yaw"], view["pitch"], origin)
        lens = actual.data.ortho_scale if view["ortho"] else math.degrees(actual.data.angle_y)
        if (any(not math.isclose(a, b, rel_tol=2e-7, abs_tol=0.0002)
                for a, b in zip(actual.matrix_world.translation, p))
                or not math.isclose(abs(actual.matrix_world.to_quaternion().dot(q)), 1, abs_tol=2e-6)
                or not math.isclose(lens, view["scale"] if view["ortho"] else view["fov"],
                                    rel_tol=2e-6, abs_tol=0.0001)):
            raise ValueError("Caméra différente après réouverture")


def _prod_ground(scene, folder, destination=None):
    """Keep the original viewport mesh separately from Blender-side artist edits."""
    import array
    objects = [o for o in scene.objects if "gx_terrain_edit" in o]
    source = folder / "terrain.gx"
    if not objects and not source.exists():
        return None
    if len(objects) != 1 or objects[0].type != "MESH":
        raise ValueError("Calque de terrain absent ou dupliqué")
    obj = objects[0]
    mesh = obj.data
    if not (0 < len(mesh.vertices) <= 3600000 and mesh.uv_layers.active and mesh.polygons):
        raise ValueError("Terrain de production incomplet")
    if not source.is_file() or source.resolve(strict=True) != source or source.stat().st_size > 160 << 20:
        raise ValueError("terrain.gx absent ou invalide. Rétablis le fichier du plateau d’origine.")
    digest = hashlib.sha256()
    with source.open("rb") as stream:
        remaining = (160 << 20) + 1
        while chunk := stream.read(min(remaining, 1 << 20)):
            remaining -= len(chunk)
            digest.update(chunk)
        if not remaining or digest.hexdigest() != obj["gx_terrain_edit"]:
            raise ValueError("terrain.gx différent du sol de production")
        if destination is not None:
            stream.seek(0)
            with (destination / "terrain.gx").open("xb") as output:
                for _ in range(160):
                    chunk = stream.read(1 << 20)
                    if not chunk:
                        break
                    output.write(chunk)
    points = array.array("f", [0.0]) * (3 * len(mesh.vertices))
    mesh.vertices.foreach_get("co", points)
    return {"source": digest.hexdigest(), "points": hashlib.sha256(points).hexdigest(),
            "faces": len(mesh.polygons), "materials": len(mesh.materials),
            "visible": [not obj.hide_viewport, not obj.hide_render]}


def _prod_run(work, digest, directory, key, mode, project, origin, selected=None):
    if directory.parent != work.parent.parent or not _CANDIDATE_HEX.fullmatch(digest):
        raise ValueError("Projet de production invalide")
    _candidate_check_sha(work, digest, {"bytes": work.stat().st_size})
    _work_dependencies(work, origin)
    scene = _work_open(work)
    record, prior, cameras, actors = _prod_load(scene, work.parent)
    if record["context"]["project"] != project or record["native"]["origin"] != origin:
        raise ValueError("Projet ou origine différents")
    scene.frame_set(1)
    camera = cameras[key]
    art = _prod_art(scene, actors)
    ground = _prod_ground(scene, work.parent)
    index = next(i for i, s in enumerate(prior["shots"]) if str(s["id"]) == key)
    shot = prior["shots"][index]
    start = record["native"]["shots"][index]["native_start"]
    if mode == "verify":
        if record["prior"].get("ground") != ground:
            raise ValueError("Sol modifié à la réouverture")
        if art != record["blender"]:
            raise ValueError("La caméra ou les retouches ont changé à la réouverture")
        requested = record["prior"].get("shots", [shot["id"]])
        if selected is not None and selected != requested:
            raise ValueError("Sélection différente à la réouverture")
        if set(cameras) - set(record["preserved"]) != {str(k) for k in requested}:
            raise ValueError("Liste de caméras incomplète à la réouverture")
        for token in requested:
            if _prod_camera(cameras[str(token)]) != record["cameras"][str(token)]:
                raise ValueError(f"P{token} · caméra différente à la réouverture")
        for other, signature in record["preserved"].items():
            if _prod_camera(cameras[other]) != signature:
                raise ValueError("Caméra hors sélection modifiée")
        for saved, meta in zip(prior["shots"], record["native"]["shots"]):
            if saved["id"] in requested:
                _prod_validate_camera(scene, cameras[str(saved["id"])], saved,
                                      meta["native_start"], origin)
        return
    current = _prod_read(directory / "request.json", 64 << 20)
    if not start <= current["head"] < start + shot["frames"]:
        raise ValueError("Le curseur a changé de plan")
    rows, choices = _prod_deltas(record, current, key, camera, art, cameras)
    if mode == "inspect":
        if ground:
            rows.append(f"Sol de production conservé · {ground['faces']} faces · terrain.gx vérifié")
        _prod_write(directory / "review.json", {
            "rows": rows, "eligible": shot["id"] in choices, "choices": choices, "revision": prior["revision"],
            "camera": shot["camera"], "version": shot["revision"],
            "start": start, "total": prior["frames"], "aspect": camera["gx_aspect"]})
        return
    if selected is None:
        selected = [shot["id"]]
    if (mode != "trial" or not isinstance(selected, list) or not selected
            or len(selected) > len(choices)
            or any(type(k) is not int or k not in choices for k in selected)
            or len(set(selected)) != len(selected)):
        raise ValueError("Mise à jour refusée. Relance la comparaison.")
    if any(img.source in {"FILE", "MOVIE", "SEQUENCE", "TILED"} and not img.packed_file
           and not img.library for img in bpy.data.images):
        raise ValueError("Image externe non incorporée. Incorpore les médias avant la copie.")
    if (bpy.data.movieclips or bpy.data.sounds or bpy.data.cache_files or bpy.data.volumes
            or any(s.sequence_editor and len(s.sequence_editor.strips) for s in bpy.data.scenes)):
        raise ValueError("Dépendance externe non prise en charge. Conserve la production existante.")
    target = directory / ".Cameras.partial.blend"
    if target.exists() or directory == work.parent:
        raise ValueError("Destination occupée")
    if _prod_ground(scene, work.parent, directory) != ground:
        raise ValueError("Le terrain a changé pendant l’examen")
    _prod_write(directory / "delivery.json", record["context"])
    tokens = {str(k) for k in selected}
    others = {k: _prod_camera(obj) for k, obj in cameras.items() if k not in tokens}
    for i, replacement in enumerate(current["shots"]):
        if replacement["id"] not in selected:
            continue
        prior["shots"][i] = replacement
        obj = cameras[str(replacement["id"])]
        obj.animation_data_clear()
        obj.data.animation_data_clear()
        bake_shot_camera(obj, replacement, record["native"]["shots"][i]["native_start"], origin)
    scene.frame_set(1)
    _prod_write(directory / "performance.json", prior, 64 << 20)
    keep = {k: v for k, v in record["cameras"].items() if k not in tokens}
    parent = {"folder": work.parent.name, "sha256": digest, "shot": key,
              "shots": selected, "ground": ground, "native_revision": current["revision"]}
    updated = _prod_seal(scene, directory, prior, record["context"], parent, keep, others)
    if updated["blender"] != art:
        raise ValueError("Les retouches ont changé pendant le transfert")
    scene.frame_set(current["head"] + 1)
    _work_save(target)


def production_main():
    work, digest, folder, key, mode, project, origin, *extra = sys.argv[sys.argv.index("--") + 1:]
    _prod_run(Path(work), digest, Path(folder), key, mode, project, json.loads(origin),
              json.loads(extra[0]) if extra else None)
    print("GX_PRODUCTION_OK", flush=True)
