"""Scene cut cameras are snapshots, independent from the editable stage registry."""


def bake_shot_camera(obj, shot, cursor, origin):
    data = obj.data
    views = shot["views"]
    keys = shot.get("camera_keys", [])
    data.type = "ORTHO" if views[0]["ortho"] else "PERSP"
    if "gx_camera_keys" in obj:
        del obj["gx_camera_keys"]
    obj["gx_shot"] = str(shot["id"])
    obj["gx_camera"] = str(shot["camera"])
    obj["gx_revision"] = str(shot["revision"])
    obj["gx_aspect"] = views[0]["aspect"]
    if keys:
        obj["gx_camera_keys"] = [cursor + t + 1 for t in keys]
    previous = None
    for index, view in enumerate(views):
        p, q = transform(view["eye"], view["yaw"], view["pitch"], origin)
        if previous is not None and q.dot(previous) < 0:
            q.negate()
        previous = q
        obj.location = p
        obj.rotation_quaternion = q
        data.angle_y = math.radians(view["fov"])
        data.ortho_scale = view["scale"]
        if len(views) > 1:
            frame = cursor + index + 1
            obj.keyframe_insert("location", frame=frame)
            obj.keyframe_insert("rotation_quaternion", frame=frame)
            data.keyframe_insert("ortho_scale" if view["ortho"] else "lens", frame=frame)


def import_shots(scene, snapshot):
    shots = snapshot.get("shots", [])
    if not shots:
        return
    if len(shots) > 160:
        raise ValueError("Too many storyboard shots")
    group = bpy.data.collections.new("Animatic Studio · Montage")
    scene.collection.children.link(group)
    active = None
    cursor = 0
    for shot in shots:
        name = f"P{shot['id']:02} · {shot['name']}"
        length = shot["frames"]
        views = shot["views"]
        if not (1 <= length <= snapshot["frames"] and len(views) in (1, length)):
            raise ValueError("Invalid shot samples")
        keys = shot.get("camera_keys", [])
        if (not isinstance(keys, list) or len(keys) > 16
                or any(type(t) is not int or not 0 < t < length - 1 for t in keys)
                or keys != sorted(set(keys)) or (keys and len(views) != length)):
            raise ValueError("Invalid intermediate camera frames")
        data = bpy.data.cameras.new(name)
        data.type = "ORTHO" if views[0]["ortho"] else "PERSP"
        data.sensor_fit = "VERTICAL"
        data.clip_start, data.clip_end = 0.05, 5000
        obj = bpy.data.objects.new(name, data)
        group.objects.link(obj)
        obj.rotation_mode = "QUATERNION"
        bake_shot_camera(obj, shot, cursor, snapshot["origin"])
        marker = scene.timeline_markers.new(name, frame=cursor + 1)
        marker.camera = obj
        if cursor <= snapshot["head"] < cursor + length:
            active = obj
        cursor += length
    if cursor != snapshot["frames"] or active is None:
        raise ValueError("Invalid camera edit")
    scene.camera = active
    aspect = active["gx_aspect"]
    scene.render.resolution_x = round(aspect * scene.render.resolution_y)
    ratio = aspect * scene.render.resolution_y / scene.render.resolution_x
    scene.render.pixel_aspect_x = max(1.0, ratio)
    scene.render.pixel_aspect_y = max(1.0, 1.0 / ratio)
    scene.frame_set(snapshot["head"] + 1)


def verify_shots(scene, snapshot):
    markers = {m.frame: m.camera for m in scene.timeline_markers if m.camera and "gx_shot" in m.camera}
    cursor = 0
    checks = []
    for shot in snapshot.get("shots", []):
        camera = markers.get(cursor + 1)
        if not camera or camera.get("gx_shot") != str(shot["id"]):
            raise ValueError("Missing linked shot camera")
        views = shot["views"]
        if len(views) > 1 and not (camera.animation_data and camera.animation_data.action):
            raise ValueError("Missing camera motion")
        if len(views) > 1:
            if not (camera.data.animation_data and camera.data.animation_data.action):
                raise ValueError("Missing animated camera lens")
            stops = [0, *shot.get("camera_keys", []), len(views) - 1]
            for i, t in enumerate(stops):
                if i and t - stops[i - 1] > 1:
                    mid = (stops[i - 1] + t) // 2
                    checks.append((camera, cursor + mid + 1, views[mid]))
                checks.append((camera, cursor + t + 1, views[t]))
        cursor += shot["frames"]

    # Sample endpoints, interior keys and easing after reopening. Bound expensive
    # dependency graph updates independently of terrain and sequence length.
    if len(checks) > 16:
        checks = [checks[i * (len(checks) - 1) // 15] for i in range(16)]
    try:
        for camera, frame, view in checks:
            scene.frame_set(frame)
            actual = camera.evaluated_get(bpy.context.evaluated_depsgraph_get())
            position, rotation = transform(view["eye"], view["yaw"], view["pitch"], snapshot["origin"])
            if any(not math.isclose(a, b, rel_tol=2e-7, abs_tol=0.0002)
                   for a, b in zip(actual.matrix_world.translation, position)):
                raise ValueError("Camera position differs at frame %d" % frame)
            if not math.isclose(abs(actual.matrix_world.to_quaternion().dot(rotation)), 1.0, abs_tol=2e-6):
                raise ValueError("Camera rotation differs at frame %d" % frame)
            lens = actual.data.ortho_scale if view["ortho"] else math.degrees(actual.data.angle_y)
            expected = view["scale"] if view["ortho"] else view["fov"]
            if not math.isclose(lens, expected, rel_tol=2e-6, abs_tol=0.0001):
                raise ValueError("Camera framing differs at frame %d" % frame)
    finally:
        if checks:
            scene.frame_set(snapshot["head"] + 1)
