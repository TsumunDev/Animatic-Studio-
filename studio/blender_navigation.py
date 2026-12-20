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


bpy.utils.register_class(GX_OT_navigate)
bpy.ops.wm.geonexis_navigate("INVOKE_DEFAULT")
