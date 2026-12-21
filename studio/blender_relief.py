"""Temporary solid-view terrain for the hidden background of a focused export."""
import re
import time

import bpy
import numpy as np


STEP = 4
MAX_CELLS = 100_000  # 6,144 chunks at 16 samples per chunk


def background(scene):
    bg = (scene.collection.children.get("Animatic Studio Background")
              or scene.collection.children.get("Geonexis Background"))
    fg = (scene.collection.children.get("Animatic Studio Foreground")
              or scene.collection.children.get("Geonexis Foreground"))
    if not (scene.get("geonexis_compact") and scene.get("geonexis_focus") and fg and bg
            and 0 < len(bg.children) == scene.get("geonexis_zones") <= 128
            and not bg.hide_viewport and not bg.hide_render):
        raise ValueError("Choisis un export compact avec premier plan et fond par zones.")
    x, z, u, v = scene["geonexis_bounds_chunks"]
    side = scene["geonexis_sector_chunks"]
    ox, oy, oz = scene["geonexis_world_origin_xyz"]
    crop = scene.get("geonexis_bounds_blocks_xz", (x*16, z*16, u*16+15, v*16+15))
    if (not all(type(n) is int and abs(n) <= 30_000_000 for n in (x,z,u,v,side,ox,oy,oz,*crop))
            or not 1 <= side <= 8 or u < x or v < z or (u-x+1)*(v-z+1) > 6144
            or tuple(n//16 for n in crop) != (x,z,u,v) or crop[0] > crop[2] or crop[1] > crop[3]):
        raise ValueError("Emprise de scène incorrecte.")
    seen = set()
    objects = 0
    for zone in bg.children:
        if not (zone.hide_viewport and not zone.hide_render and zone.name.startswith("Zone X ")):
            raise ValueError("Rétablis le premier plan avant d’ouvrir le relief.")
        for tile in zone.children:
            match = re.fullmatch(r"Tile ([0-9]{1,4}), ([0-9]{1,4})", tile.name)
            if not match or tile.hide_viewport or tile.hide_render:
                raise ValueError("Secteur incompatible avec le relief.")
            tx, tz = map(int, match.groups())
            a, b = (x + tx*side)*16, (z + tz*side)*16
            objects += len(tile.objects)
            if (a,b) in seen or a > u*16 or b > v*16 or objects > 16384:
                raise ValueError("Découpage de scène hors limites.")
            seen.add((a,b))
            grid = np.full((side*4, side*4), -np.inf, np.float32)
            for obj in tile.objects:
                sample(obj, grid, a-ox, oz-b)
                yield None  # let the modal operator give time back to Blender
            for i,j in zip(*np.where(np.isfinite(grid))):
                west, north = a + int(i)*STEP, b + int(j)*STEP
                left, right = max(west,crop[0]), min(west+STEP,crop[2]+1)
                near, far = max(north,crop[1]), min(north+STEP,crop[3]+1)
                if left < right and near < far:
                    yield (left-ox, oz-near, right-ox, oz-far, float(grid[i,j]))
        yield None


def sample(obj, grid, x0, y0):
    """Use stored coordinates only. Do not evaluate hidden geometry nodes."""
    if (obj.type != "MESH" or obj.hide_render or obj.hide_viewport
            or obj.parent or tuple(obj.scale) != (1,1,1) or any(obj.rotation_euler)):
        raise ValueError("Utilise une scène Animatic Studio sans retouches.")
    mesh = obj.data
    n = len(mesh.vertices)
    if n > 2400000 or len(mesh.loops) > 2400000:
        raise ValueError("Lot de sommets trop grand.")
    xyz = np.empty((n,3), np.float32)
    mesh.vertices.foreach_get("co", xyz.ravel())
    xyz += (obj.location.x-x0, obj.location.y-y0, obj.location.z)
    xyz[:,1] *= -1
    if not np.isfinite(xyz).all() or np.abs(xyz).max(initial=0) > 65536:
        raise ValueError("Coordonnées de relief hors limites.")
    if mesh.attributes.get("gx_model") is not None:
        # A repeated block uses an integer pivot. Approximate its top by one block.
        xy = np.floor((xyz[:,:2]+0.5)/STEP).astype(np.int32)
        ok = ((xy >= 0) & (xy < len(grid))).all(axis=1)
        np.maximum.at(grid, tuple(xy[ok].T), xyz[ok,2]+1)
        return
    if len(mesh.loops) != 4*len(mesh.polygons):
        raise ValueError("Maillage modifié.")
    indices = np.empty(len(mesh.loops), np.int32)
    mesh.loops.foreach_get("vertex_index", indices)
    # A merged rectangle may span a whole sector. Cover its interior as
    # well as its corners, without expanding it into unit faces.
    budget = 2_000_000
    for start in range(0, len(indices), 65536):
        q = xyz[indices[start:start+65536]].reshape((-1,4,3))
        lo, hi = q.min(axis=1), q.max(axis=1)
        first = np.floor(lo[:,:2]/STEP).astype(np.int32)
        last = np.ceil(hi[:,:2]/STEP).astype(np.int32)
        first = first.clip(0,len(grid)-1)
        last = np.maximum(first+1, last.clip(0,len(grid)))
        top = hi[:,2]
        np.maximum.at(grid, tuple(first.T), top)
        sizes = last-first
        counts = sizes[:,0]*sizes[:,1]-1
        budget -= int(counts.sum())
        if budget < 0:
            raise ValueError("Trop de surfaces superposées.")
        if counts.any():
            # Expand spans in bounded groups, skipping the first sample.
            for step in range(0, len(q), 256):
                numbers = counts[step:step+256]
                if not numbers.any():
                    continue
                k = np.repeat(np.arange(len(numbers)), numbers) + step
                offset = np.arange(len(k)) - np.repeat(numbers.cumsum()-numbers, numbers) + 1
                dx, dz = np.divmod(offset, sizes[k,1])
                np.maximum.at(grid, (first[k,0]+dx, first[k,1]+dz), top[k])


def triangles(cells, scene):
    """Shared edge heights avoid cracks between adjacent background sectors."""
    samples = np.asarray(cells, np.float64)
    corners = samples[:,[0,1,0,3,2,3,2,1]].reshape((-1,2))
    # Local XY coordinates are integral. Pack signed values into distinct keys.
    xy = corners.astype(np.int64)
    keys = (xy[:,0] << 32) | (xy[:,1] & 0xffffffff)
    _, index, n = np.unique(keys, return_inverse=True, return_counts=True)
    height = np.bincount(index, weights=np.repeat(samples[:,4],4)) / n
    points = np.column_stack((corners,height[index])).astype(np.float32).reshape((-1,4,3))
    normal = np.cross(points[:,2]-points[:,0], points[:,3]-points[:,1])
    normal /= np.linalg.norm(normal,axis=1)[:,None]
    light = np.clip(normal @ [-0.38,0.44,0.80],0,1)
    rock = np.clip((0.93-normal[:,2])*1.5, 0, 1)[:,None]
    base = (1-rock)*[0.40,0.52,0.38] + rock*[0.43,0.46,0.50]
    rgb = base * (0.50 + 0.55*light[:,None])
    colors = np.ones((len(cells),4), np.float32)
    colors[:,:3] = rgb
    colors = np.repeat(colors,4,axis=0).reshape((-1,4,4))
    # Close only the outer cut of the exported selection. An interior
    # gap may be a foreground tile or an intentional hole in the export.
    x,z,u,v = scene["geonexis_bounds_chunks"]
    ox,_,oz = scene["geonexis_world_origin_xyz"]
    left,north,right,south = scene.get("geonexis_bounds_blocks_xz",(x*16,z*16,u*16+15,v*16+15))
    limits = (left-ox,oz-south-1,right-ox+1,oz-north)
    bg = (scene.collection.children.get("Animatic Studio Background")
          or scene.collection.children["Geonexis Background"])
    floor = min(float(t["gx_min"][2]) for zone in bg.children for t in zone.children if t.objects)
    if not np.isfinite(floor) or abs(floor) > 65536:
        raise ValueError("Limite verticale de relief invalide.")
    parts = [points]
    shades = [colors]
    for i,edge in enumerate(limits):
        on_edge = points[:,i,i%2] == edge
        top = points[on_edge][:,[i,(i+1)%4]]
        wall = top[:,[0,1,1,0]].copy()
        wall[:,2:,2] = floor
        parts.append(wall)
        tone = np.ones((len(wall),4,4), np.float32)
        tone[:,:2,:3] = (0.32,0.34,0.35) if i%2 else (0.25,0.26,0.28)
        tone[:,2:,:3] = (0.15,0.16,0.18)
        shades.append(tone)
    points = np.concatenate(parts)
    colors = np.concatenate(shades)
    indices = (np.arange(len(points),dtype=np.int32)[:,None]*4 + [0,1,2,0,2,3]).astype(np.int32)
    return points.reshape((-1,3)), colors.reshape((-1,4)), indices.reshape((-1,3))


class GX_OT_relief(bpy.types.Operator):
    bl_idname = "wm.geonexis_relief"
    bl_label = "Relief de navigation Animatic Studio"

    def invoke(self, context, event):
        self.area = next((a for a in context.screen.areas if a.type == "VIEW_3D"), None)
        if not self.area:
            return {"CANCELLED"}
        self.scene = context.scene
        self.steps = background(self.scene)
        self.cells = []
        self.handle = None
        self.error = False
        self.timer = context.window_manager.event_timer_add(0.04, window=context.window)
        self.before_load = lambda *_: self.cancel(bpy.context)
        bpy.app.handlers.load_pre.append(self.before_load)
        context.window_manager.modal_handler_add(self)
        context.workspace.status_text_set("Animatic Studio · Préparation du relief · Échap pour arrêter")
        return {"RUNNING_MODAL"}

    def draw_relief(self):
        if (bpy.context.area != self.area or bpy.context.scene != self.scene or self.error
                or self.area.spaces.active.shading.type != "SOLID"):
            return
        import gpu
        try:
            depth, write = gpu.state.depth_test_get(), gpu.state.depth_mask_get()
            try:
                gpu.state.depth_test_set("LESS_EQUAL")
                gpu.state.depth_mask_set(True)
                self.batch.draw(self.shader)
            finally:
                gpu.state.depth_mask_set(write)
                gpu.state.depth_test_set(depth)
        except Exception:
            self.error = True

    def modal(self, context, event):
        if (event.type == "ESC" or self.error or self.scene != context.scene
                or self.area not in list(context.screen.areas) or self.area.type != "VIEW_3D"):
            if self.error:
                self.report({"WARNING"}, "Affichage du relief indisponible.")
            self.cancel(context)
            return {"CANCELLED"}
        if event.type != "TIMER" or self.handle is not None:
            return {"PASS_THROUGH"}
        try:
            until = time.perf_counter()+0.012
            for cell in self.steps:
                if cell is not None:
                    self.cells.append(cell)
                    if len(self.cells) > MAX_CELLS:
                        raise ValueError("Relief trop volumineux.")
                if time.perf_counter() > until:
                    return {"PASS_THROUGH"}
            if not self.cells:
                raise ValueError("Aucun secteur d’arrière-plan à afficher.")
            import gpu
            from gpu_extras.batch import batch_for_shader
            points,colors,indices = triangles(self.cells, self.scene)
            self.shader = gpu.shader.from_builtin("SMOOTH_COLOR")
            self.batch = batch_for_shader(self.shader, "TRIS", {"pos":points, "color":colors}, indices=indices)
            self.handle = bpy.types.SpaceView3D.draw_handler_add(self.draw_relief, (), "WINDOW", "POST_VIEW")
            context.workspace.status_text_set(f"Animatic Studio · Relief simplifié · {len(self.cells)} cases · Échap pour quitter")
            self.cells.clear()
            self.area.tag_redraw()
        except (ValueError, KeyError, IndexError, TypeError, RuntimeError, ReferenceError, MemoryError, OverflowError) as exc:
            self.report({"WARNING"}, str(exc))
            self.cancel(context)
            return {"CANCELLED"}
        return {"PASS_THROUGH"}

    def cancel(self, context):
        if self.before_load in bpy.app.handlers.load_pre:
            bpy.app.handlers.load_pre.remove(self.before_load)
        if self.handle is not None:
            bpy.types.SpaceView3D.draw_handler_remove(self.handle, "WINDOW")
            self.handle = None
        if self.timer is not None:
            context.window_manager.event_timer_remove(self.timer)
            self.timer = None
        if context.workspace:
            context.workspace.status_text_set(None)
        if context.screen and self.area in list(context.screen.areas):
            self.area.tag_redraw()


if __name__ == "__main__":
    bpy.utils.register_class(GX_OT_relief)
    bpy.ops.wm.geonexis_relief("INVOKE_DEFAULT")
