"""Trusted Geonexis launcher only. Never embedded in, or saved to, the scene."""
import bpy
import math
import sys
import time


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
        bg = scene.collection.children.get("Geonexis Background")
        area = next((a for a in context.screen.areas if a.type == "VIEW_3D"), None)
        if not (area and bg and scene.get("geonexis_compact") == 1 and scene.get("geonexis_focus")
                and 0 < len(bg.children) == scene.get("geonexis_zones") <= 128
                and all(z.name.startswith("Zone X ") and not z.hide_render for z in bg.children)):
            self.report({"INFO"}, "Ouverture normale · aucune zone Geonexis compatible")
            return {"CANCELLED"}
        self.zones = sorted(bg.children, key=lambda z: z.name)
        if any(not z.hide_viewport for z in self.zones) or bg.hide_viewport:
            self.report({"INFO"}, "Visibilité personnalisée conservée")
            return {"CANCELLED"}
        x0,z0,x1,z1 = scene["geonexis_bounds_chunks"]
        ox,oy,oz = scene["geonexis_world_origin_xyz"]
        y0,y1 = scene.get("geonexis_y_range", (-64,319))
        rv = area.spaces.active.region_3d
        rv.view_location = ((x0+x1+1)*8-ox, oz-(z0+z1+1)*8, (y0+y1+1)/2-oy)
        rv.view_distance = 1.1 * math.hypot((x1-x0+1)*16, (z1-z0+1)*16, y1-y0+1)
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
            if self.draws >= 5:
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
                context.workspace.status_text_set(f"Geonexis · {self.n}/{len(self.zones)} zones · Échap pour interrompre")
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


def intersects(matrix, box, padding=1.0):
    # Reject only when the entire box is outside one homogeneous side plane.
    # No division by w, no near/far rejection. Safe for perspective as well.
    center, radius = box
    for axis in (0, 1):
        for sign in (-1, 1):
            plane = matrix[3]*padding + matrix[axis]*sign
            if (plane.w + plane.xyz.dot(center)
                    + sum(abs(plane[i])*radius[i] for i in range(3))) < -0.01:
                return False
    return True


class GX_OT_follow(bpy.types.Operator):
    bl_idname = "wm.geonexis_follow"
    bl_label = "Suivre la vue Geonexis"

    def invoke(self, context, event):
        from mathutils import Vector
        self.scene = scene = context.scene
        self.area = next((a for a in context.screen.areas if a.type == "VIEW_3D"), None)
        bg = scene.collection.children.get("Geonexis Background")
        fg = scene.collection.children.get("Geonexis Foreground")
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
        self.rv = self.area.spaces.active.region_3d
        x0,z0,x1,z1 = scene["geonexis_bounds_chunks"]
        ox,oy,oz = scene["geonexis_world_origin_xyz"]
        y0,y1 = scene.get("geonexis_y_range", (-64,319))
        self.rv.view_location = ((x0+x1+1)*8-ox, oz-(z0+z1+1)*8, max(y0,min(80,y1))-oy)
        self.rv.view_distance = 160.0
        self.rv.view_perspective = "ORTHO"
        self.rv.update()
        self.live = set()
        self.stopping = False
        self.update_visible(context)
        # Space out initial uploads to avoid a second copy of the entire
        # draw cache in GPU staging buffers. Empty zones cost no realization.
        self.zones.sort(key=lambda z: sum(t in self.live for t in z.children))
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
        # Load the orbit at this elevation once, instead of rebuilding GN
        # on each change of azimuth. The actual matrix always takes priority.
        from mathutils import Matrix, Vector
        center = self.rv.view_location.copy()
        distance = self.rv.view_distance
        pitch = (self.rv.view_rotation @ Vector((0,0,1))).z
        if (self.live and (center-self.anchor).length < self.radius*0.25
                and self.radius*0.65 < distance < self.radius*1.1 and abs(pitch-self.pitch)<0.09
                and not any(t not in self.live and intersects(matrix,b,1.08) for t,b in self.boxes.items())):
            return
        self.anchor, self.radius, self.pitch = center, distance, pitch
        views = [matrix @ Matrix.Translation(center) @ Matrix.Rotation(i*math.tau/24,4,'Z')
                 @ Matrix.Translation(-center) for i in range(24)]
        visible = {t for t,b in self.boxes.items() if any(intersects(v,b,1.25) for v in views)}

        for tile in self.boxes:
            hide = tile not in visible
            if tile.hide_viewport != hide:
                tile.hide_viewport = hide
        self.live = visible
        context.workspace.status_text_set(f"Geonexis · exploration · {len(visible)}/{len(self.boxes)} secteurs · Échap pour restaurer avant édition")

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
                        budget = 8
                        while self.remaining and budget > 0:
                            zone = self.remaining.pop()
                            zone.hide_viewport = False
                            budget -= sum(t in self.live for t in zone.children)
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
        for item, hidden in [(z, True) for z in self.zones] + [(t,False) for t in self.boxes]:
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
