"""Scene cut cameras are snapshots, independent from the editable stage registry."""


def import_shots(scene, snapshot):
    shots = snapshot.get("shots", [])
    if not shots:
        return
    if len(shots) > 160:
        raise ValueError("Too many storyboard shots")
    group = bpy.data.collections.new("Geonexis · Montage")
    scene.collection.children.link(group)
    active = None
    cursor = 0
    for shot in shots:
        name = f"P{shot['id']:02} · {shot['name']}"
        length = shot["frames"]
        views = shot["views"]
        if not (1 <= length <= snapshot["frames"] and len(views) in (1, length)):
            raise ValueError("Invalid shot samples")
        data = bpy.data.cameras.new(name)
        data.type = "ORTHO" if views[0]["ortho"] else "PERSP"
        data.sensor_fit = "VERTICAL"
        data.clip_start, data.clip_end = 0.05, 5000
        obj = bpy.data.objects.new(name, data)
        group.objects.link(obj)
        obj.rotation_mode = "QUATERNION"
        obj["gx_shot"] = str(shot["id"])
        obj["gx_camera"] = str(shot["camera"])
        obj["gx_revision"] = str(shot["revision"])
        obj["gx_aspect"] = views[0]["aspect"]
        marker = scene.timeline_markers.new(name, frame=cursor + 1)
        marker.camera = obj
        previous = None
        for index, view in enumerate(views):
            p, q = transform(view["eye"], view["yaw"], view["pitch"], snapshot["origin"])
            if previous is not None and q.dot(previous) < 0:
                q.negate()
            previous = q
            obj.location = p
            obj.rotation_quaternion = q
            data.angle = math.radians(view["fov"])
            data.ortho_scale = view["scale"]
            if len(views) > 1:
                frame = cursor + index + 1
                obj.keyframe_insert("location", frame=frame)
                obj.keyframe_insert("rotation_quaternion", frame=frame)
                data.keyframe_insert("ortho_scale" if view["ortho"] else "lens", frame=frame)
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
    for shot in snapshot.get("shots", []):
        camera = markers.get(cursor + 1)
        if not camera or camera.get("gx_shot") != str(shot["id"]):
            raise ValueError("Missing linked shot camera")
        views = shot["views"]
        if len(views) > 1 and not (camera.animation_data and camera.animation_data.action):
            raise ValueError("Missing camera motion")
        cursor += shot["frames"]
