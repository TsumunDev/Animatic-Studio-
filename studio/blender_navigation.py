"""Trusted Animatic Studio launcher only. Never embedded in, or saved to, the scene."""
import bpy
import math
import sys
import time


def view_footprint(scene):
    """Local X/Y center and width/depth in blocks, including the final block."""
    chunks = tuple(scene["geonexis_bounds_chunks"])
    x, z, ex, ez = chunks
    bounds = (x*16, z*16, ex*16+15, ez*16+15)
    crop = scene.get("geonexis_bounds_blocks_xz")
    if (crop is not None and hasattr(crop, "__len__") and len(crop) == 4
            and all(type(v) is int for v in crop)
            and crop[0] <= crop[2] and crop[1] <= crop[3]
            and tuple(v // 16 for v in crop) == chunks):
        bounds = crop
    x, z, ex, ez = bounds
    ox, _, oz = scene["geonexis_world_origin_xyz"]
    return (x+ex+1)/2-ox, oz-(z+ez+1)/2, ex-x+1, ez-z+1


def available_ram():
    if sys.platform != "win32":
        return None
    import ctypes
    # MEMORYSTATUSEX starts with two DWORDs followed by seven DWORDLONGs.
    class Status(ctypes.Structure):
        _fields_ = [("length", ctypes.c_uint32), ("load", ctypes.c_uint32),
                    ("total", ctypes.c_uint64), ("free", ctypes.c_uint64),
                    ("remaining", ctypes.c_uint64 * 5)]

    state = Status()
    state.length = ctypes.sizeof(state)
    kernel = ctypes.WinDLL("kernel32", winmode=0x800)
    if kernel.GlobalMemoryStatusEx(ctypes.byref(state)):
        return state.free
    return None


def next_batch(count, done, free, costs):
    # The first draw warms the caches. Keep headroom for Windows and the
    # GPU driver. This is a forecast, never a hard cap on Blender itself.
    limit = 1 if done == 0 else 3 if done == 1 else 2 if count > 16 else 4
    if free is None:
        return min(1, count - done)
    room = free - 3 * 1024**3
    for i, cost in enumerate(costs[done:done+limit]):
        room -= cost
        if room < 0:
            return i
    return min(limit, count-done)


class GX_OT_navigate(bpy.types.Operator):
    bl_idname = "wm.geonexis_navigate"
    bl_label = "Charger la carte par zones"

    def invoke(self, context, event):
        scene = context.scene
        bg = (scene.collection.children.get("Animatic Studio Background")
              or scene.collection.children.get("Geonexis Background"))
        area = next((a for a in context.screen.areas if a.type == "VIEW_3D"), None)
        if not (area and bg and scene.get("geonexis_compact") == 1 and scene.get("geonexis_focus")
                and 0 < len(bg.children) == scene.get("geonexis_zones") <= 128
                and all(z.name.startswith("Zone X ") and not z.hide_render for z in bg.children)):
            self.report({"INFO"}, "Ouverture normale · aucune zone Animatic Studio compatible")
            return {"CANCELLED"}
        self.zones = sorted(bg.children, key=lambda z: z.name)
        if any(not z.hide_viewport for z in self.zones) or bg.hide_viewport:
            self.report({"INFO"}, "Visibilité personnalisée conservée")
            return {"CANCELLED"}
        cx,cy,width,depth = view_footprint(scene)
        oy = scene["geonexis_world_origin_xyz"][1]
        y0,y1 = scene.get("geonexis_y_range", (-64,319))
        rv = area.spaces.active.region_3d
        rv.view_location = (cx, cy, (y0+y1+1)/2-oy)
        rv.view_distance = 1.1 * math.hypot(width, depth, y1-y0+1)
        if globals().get("GX_NEAR", False):
            rv.view_location.z = max(y0, min(80, y1))-oy
            rv.view_distance = 160.0
            rv.view_perspective = "ORTHO"
        self.area, self.scene = area, scene
        faces = scene.get("geonexis_quads")
        if type(faces) is not int or not 0 < faces <= 48_000_000:
            return {"CANCELLED"}
        average = faces // len(self.zones)
        self.costs = []
        for zone in self.zones:
            estimate = zone.get("geonexis_quads", average)
            if type(estimate) is not int or not 0 <= estimate <= faces:
                return {"CANCELLED"}
            self.costs.append(max(64*1024**2, estimate * 320))
        self.n = 0
        self.draws = 0
        self.end = time.monotonic()+180
        self.handle = bpy.types.SpaceView3D.draw_handler_add(self.count_draw, (), "WINDOW", "POST_PIXEL")
        self.timer = context.window_manager.event_timer_add(0.06, window=context.window)
        context.window_manager.modal_handler_add(self)
        area.tag_redraw()
        return {"RUNNING_MODAL"}

    def count_draw(self):
        if bpy.context.area == self.area:
            self.draws += 1

    def modal(self, context, event):
        if (event.type == "ESC" or context.scene != self.scene or time.monotonic() > self.end
                or self.area not in list(context.screen.areas)):
            self.cancel(context)
            return {"CANCELLED"}
        if event.type != "TIMER":
            return {"PASS_THROUGH"}
        try:
            if any(zone.hide_viewport != (i >= self.n) for i,zone in enumerate(self.zones)):
                self.cancel(context)
                return {"CANCELLED"}
            if self.draws >= (3 if self.n else 5):
                if self.n == len(self.zones):
                    self.cancel(context)
                    return {"FINISHED"}
                # Bound each dependency-graph update, and wait for actual redraws.
                stride = next_batch(len(self.zones), self.n, available_ram(), self.costs)
                if not stride:
                    self.report({"WARNING"}, f"RAM disponible insuffisante · {self.n}/{len(self.zones)} zones chargées. Le fond reste complet au rendu.")
                    self.cancel(context)
                    return {"CANCELLED"}
                end = self.n + stride
                for zone in self.zones[self.n:end]:
                    zone.hide_viewport = False
                self.n = end
                self.draws = 0
                context.workspace.status_text_set(f"Animatic Studio · {self.n}/{len(self.zones)} zones · Échap pour interrompre")
            self.area.tag_redraw()
        except ReferenceError:
            self.cancel(context)
            return {"CANCELLED"}
        return {"RUNNING_MODAL"}

    def cancel(self, context):
        if getattr(self, "handle", None) is not None:
            bpy.types.SpaceView3D.draw_handler_remove(self.handle, "WINDOW")
            self.handle = None
            context.window_manager.event_timer_remove(self.timer)
            context.workspace.status_text_set(None)


class GX_OT_follow(bpy.types.Operator):
    bl_idname = "wm.geonexis_follow"
    bl_label = "Suivre la vue Animatic Studio"

    def invoke(self, context, event):
        from mathutils import Vector
        self.scene = scene = context.scene
        self.area = next((a for a in context.screen.areas if a.type == "VIEW_3D"), None)
        bg = (scene.collection.children.get("Animatic Studio Background")
              or scene.collection.children.get("Geonexis Background"))
        fg = (scene.collection.children.get("Animatic Studio Foreground")
              or scene.collection.children.get("Geonexis Foreground"))
        if not (self.area and bg and fg and scene.get("geonexis_focus")
                and 0 < len(bg.children) == scene.get("geonexis_zones") <= 128
                and all(z.name.startswith("Zone X ") and z.hide_viewport and not z.hide_render for z in bg.children)):
            self.report({"WARNING"}, "Scène incompatible ou visibilité personnalisée")
            return {"CANCELLED"}
        self.zones = list(bg.children)
        self.boxes = {}
        for group in [fg, *self.zones]:
            for tile in group.children:
                if not tile.objects:
                    continue
                if tile.hide_viewport or tile.hide_render or not tile.name.startswith("Tile ") or "gx_min" not in tile or "gx_max" not in tile:
                    self.report({"WARNING"}, "Réexporte avec les limites de visibilité et le premier plan")
                    return {"CANCELLED"}
                lo, hi = Vector(tile["gx_min"]), Vector(tile["gx_max"])
                if len(lo)!=3 or len(hi)!=3 or not all(math.isfinite(a) and math.isfinite(b) and a<=b for a,b in zip(lo,hi)):
                    return {"CANCELLED"}
                self.boxes[tile] = ((lo+hi)*0.5, (hi-lo)*0.5)
        if not 0 < len(self.boxes) <= 1024:
            return {"CANCELLED"}
        # Prefer actual object bounds. Older files only have tile bounds.
        self.tiles = dict(self.boxes)
        self.members = {t: list(t.objects) for t in self.tiles}
        items = [o for group in self.members.values() for o in group]
        self.by_object = False
        if len(items)<=16384 and all("gx_min" in o and "gx_max" in o for o in items):
            self.by_object = True
            self.boxes.clear()
            for obj in items:
                lo, hi = Vector(obj["gx_min"]), Vector(obj["gx_max"])
                if (obj.hide_viewport or obj.hide_render or len(lo)!=3 or len(hi)!=3
                        or not all(math.isfinite(a) and math.isfinite(b) and a<=b for a,b in zip(lo,hi))):
                    self.report({"WARNING"}, "Visibilité personnalisée ou limites invalides")
                    return {"CANCELLED"}
                self.boxes[obj] = ((lo+hi)*0.5, (hi-lo)*0.5)
            self.members = {t: set(objects) for t,objects in self.members.items()}
        else:
            self.members = {t: {t} for t in self.tiles}
        import numpy as np
        self.centers, self.extents = (np.array(p, dtype=np.float64) for p in zip(*self.boxes.values()))
        self.objects = list(self.boxes)
        self.enabled = np.zeros(len(self.objects), dtype=bool)
        self.prepared = False
        if not len(self.objects):
            return {"CANCELLED"}
        self.rv = self.area.spaces.active.region_3d
        cx,cy,_,_ = view_footprint(scene)
        oy = scene["geonexis_world_origin_xyz"][1]
        y0,y1 = scene.get("geonexis_y_range", (-64,319))
        self.rv.view_location = (cx, cy, max(y0,min(80,y1))-oy)
        self.rv.view_distance = 160.0
        self.rv.view_perspective = "ORTHO"
        self.rv.update()
        self.live = set()
        self.stopping = False
        self.update_visible(context)
        # Space out initial uploads to avoid a second copy of the entire
        # draw cache in GPU staging buffers. Empty zones cost no realization.
        self.zones.sort(key=lambda z: sum(not self.members[t].isdisjoint(self.live) for t in z.children if t in self.members))
        self.remaining = self.zones.copy()
        self.draws = 0
        self.handle = bpy.types.SpaceView3D.draw_handler_add(self.count_draw, (), "WINDOW", "POST_PIXEL")
        self.timer = context.window_manager.event_timer_add(0.035, window=context.window)
        # Saving via the menus must also restore the authored visibility.
        self.before_save = lambda *_: self.restore()
        bpy.app.handlers.save_pre.append(self.before_save)
        context.window_manager.modal_handler_add(self)
        self.area.tag_redraw()
        return {"RUNNING_MODAL"}

    def count_draw(self):
        if bpy.context.area == self.area:
            self.draws += 1

    def update_visible(self, context):
        matrix = self.rv.perspective_matrix.copy()
        if self.live and matrix == self.matrix:
            return
        self.matrix = matrix
        # Four homogeneous side planes against all object boxes. Radius
        # along each normal is the exact support of its axis-aligned box.
        from mathutils import Matrix, Vector
        import numpy as np
        def inside(view, padding):
            m = np.asarray(view, dtype=np.float64)
            planes = m[3] * padding + np.array([m[0], -m[0], m[1], -m[1]])
            return ((self.centers @ planes[:, :3].T + planes[:, 3]
                     + self.extents @ np.abs(planes[:, :3]).T) >= -0.01).all(axis=1)
        center = self.rv.view_location.copy()
        distance = self.rv.view_distance
        pitch = (self.rv.view_rotation @ Vector((0,0,1))).z
        if (self.live and (center-self.anchor).length < self.radius*0.34
                and self.radius*0.65 < distance < self.radius*1.1 and abs(pitch-self.pitch)<0.09
                and not (inside(matrix,1.08) & ~self.enabled).any()):
            return
        jump = self.prepared and ((center-self.anchor).length > self.radius
                                   or distance > self.radius * 1.5)
        self.anchor, self.radius, self.pitch = center, distance, pitch
        active = inside(matrix,1.18)
        pivot = matrix @ Matrix.Translation(center)
        shift = Matrix.Translation(-center)
        # A long translation invalidates the rotational prediction. Keep
        # nearby turns ready, then expand when the user actually orbits.
        span = 2 if jump else 8
        for i in range(-span, span+1):
            if i:
                active |= inside(pivot @ Matrix.Rotation(i*math.tau/36,4,'Z') @ shift,1.18)
        # Release obsolete caches first. Avoid a dependency-graph rebuild
        # when only the view matrix changed, common during small pans.
        for i in np.flatnonzero(~active if not self.prepared else self.enabled & ~active):
            self.objects[i].hide_viewport = True
        if jump and (self.enabled & ~active).any():
            # Drop the old evaluated sectors before realising the next set.
            # Do not draw the intermediate state.
            retained = {self.objects[i] for i in np.flatnonzero(self.enabled & active)}
            if self.by_object:
                for tile, objects in self.members.items():
                    if not tile.hide_viewport and objects.isdisjoint(retained):
                        tile.hide_viewport = True
            context.view_layer.update()
        for i in np.flatnonzero(active & ~self.enabled):
            self.objects[i].hide_viewport = False
        changed = not self.prepared or not np.array_equal(active, self.enabled)
        self.prepared = True
        if not changed:
            return
        self.enabled = active
        self.live = {self.objects[i] for i in np.flatnonzero(active)}
        n = 0
        for tile, objects in self.members.items():
            empty = objects.isdisjoint(self.live)
            if self.by_object and tile.hide_viewport != empty:
                tile.hide_viewport = empty
            n += not empty
        context.workspace.status_text_set(f"Animatic Studio · exploration · {n}/{len(self.tiles)} secteurs · Échap pour restaurer avant édition")

    def modal(self, context, event):
        try:
            if (self.stopping or event.type == "ESC" or context.scene != self.scene
                    or self.area not in list(context.screen.areas) or self.area.type != "VIEW_3D"):
                self.cancel(context)
                return {"CANCELLED"}
            if event.type == "TIMER":
                self.update_visible(context)
                if self.remaining:
                    if self.draws >= 5:
                        free = available_ram()
                        if free is not None and free < 3*1024**3:
                            self.report({"WARNING"}, "Exploration arrêtée · moins de 3 Gio libres")
                            self.cancel(context)
                            return {"CANCELLED"}
                        budget = 5
                        while self.remaining and budget > 0:
                            zone = self.remaining.pop()
                            zone.hide_viewport = False
                            budget -= max(1, sum(not self.members[t].isdisjoint(self.live) for t in zone.children if t in self.members))
                        self.draws = 0
                        if not self.remaining:
                            bpy.types.SpaceView3D.draw_handler_remove(self.handle, "WINDOW")
                            self.handle = None
                    self.area.tag_redraw()
        except ReferenceError:
            self.cancel(context)
            return {"CANCELLED"}
        return {"PASS_THROUGH"}

    def cancel(self, context):
        context.window_manager.event_timer_remove(self.timer)
        context.workspace.status_text_set(None)
        if self.handle is not None:
            bpy.types.SpaceView3D.draw_handler_remove(self.handle, "WINDOW")
            self.handle = None
        if self.before_save in bpy.app.handlers.save_pre:
            bpy.app.handlers.save_pre.remove(self.before_save)
        self.restore()

    def restore(self):
        if self.stopping:
            return
        self.stopping = True
        for item, hidden in [(z, True) for z in self.zones] + [(t,False) for t in self.boxes] + [(t,False) for t in self.tiles if self.by_object]:
            try:
                item.hide_viewport = hidden
            except ReferenceError:
                pass


if __name__ == "__main__" and globals().get("GX_FOLLOW", False):
    bpy.utils.register_class(GX_OT_follow)
    bpy.ops.wm.geonexis_follow("INVOKE_DEFAULT")
elif __name__ == "__main__":
    bpy.utils.register_class(GX_OT_navigate)
    bpy.ops.wm.geonexis_navigate("INVOKE_DEFAULT")
