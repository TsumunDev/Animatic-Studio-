"""Translate resolved Java asset states once for the Rust scene builder."""
import itertools
import json
import math
import numpy as np
from assets import _weighted
from blender_textured import Materials, layered_geometry, DIRECTIONS


def combinations(pack, state):
    block, props = state["id"], state["p"]
    axes = []

    def probe(value, pos, salt):
        selected = _weighted(value, pos, salt)
        if isinstance(value, list) and len(value) > 1:
            axes.append(dict(salt=salt, weights=[m.get("weight", 1) for m in value]))
        return selected

    def resolve(choose):
        return pack.model_faces(block, props, (0, 0, 0), state.get("builtin"), choose)

    first = resolve(probe)
    if not axes:
        return [], [first]
    sizes = [len(axis["weights"]) for axis in axes]
    if math.prod(sizes) > 512:
        raise ValueError(f"{block} dépasse 512 combinaisons. Utiliser le mode par secteurs.")

    def variants():
        for indices in itertools.product(*(range(n) for n in sizes)):
            it = iter(indices)

            def select(value, pos, salt):
                if isinstance(value, list) and len(value) > 1:
                    return value[next(it)]
                return _weighted(value, pos, salt)

            yield resolve(select)

    return axes, variants()


class Palette:
    def __init__(self, pack, folder):
        self.pack = pack
        self.mats = Materials(pack, folder)
        self.materials = []
        self.slots = {}
        self.alpha = {}
        self.ids = [None]
        self.used = set()

    def solid(self, texture):
        if texture not in self.alpha:
            image, _ = self.mats.images[texture]
            rgba = np.empty(len(image.pixels), np.float32)
            image.pixels.foreach_get(rgba)
            self.alpha[texture] = bool(len(rgba) and np.all(rgba[3::4] == 1.0))
        return self.alpha[texture]

    def model(self, faces, block):
        layers, result = {}, []
        for face in faces:
            verts, _ = layered_geometry(face, layers)
            if verts is None:
                continue
            mat, transform, missing, _ = self.mats.get(face, block)
            uv = face.uv
            if transform:
                sx, sy, ox, oy = transform
                uv = [(ox + sx*u, oy + sy*v) for u, v in uv]
            opaque = (not missing and not face.force_translucent
                      and all(0 <= x <= 1 for pair in uv for x in pair)
                      and self.solid(face.texture))
            repeat = opaque and not transform and all(x in (0, 1) for pair in uv for x in pair)
            key = mat, repeat
            if key not in self.slots:
                self.slots[key] = len(self.materials)
                if repeat:
                    mat = mat.copy()
                    for node in mat.node_tree.nodes:
                        if node.type == 'TEX_IMAGE':
                            node.extension = "REPEAT"
                self.materials.append(mat)
            result.append(dict(v=[(x, z, -y) for x, y, z in verts], uv=uv, mat=self.slots[key],
                               cull=DIRECTIONS[face.cull].bit_length()-1 if face.cull else 6,
                               opaque=opaque, repeat=bool(repeat), missing=missing))
        return result

    def exchange(self, proc, check_active=lambda: None):
        header = proc.stdout.readline(128).split()
        if len(header) != 2 or header[0] != b"GX1" or not 0 <= int(header[1]) <= 8192:
            raise ValueError("Palette Rust absente ou invalide.")
        states = [json.loads(proc.stdout.readline(65537)) for _ in range(int(header[1]))]
        total = 0
        for state in states:
            check_active()
            block = state["id"]
            self.ids.append(block)
            axes, variants = combinations(self.pack, state)
            table, count = [], 0
            for faces in variants:
                count += len(faces)
                if count > 32768:
                    raise ValueError(f"{block} dépasse le budget de variantes.")
                table.append(self.model(faces, block))
            raw = json.dumps(dict(choices=axes, variants=table), separators=(",", ":"), allow_nan=False).encode()
            total += len(raw) + 1
            if len(raw) >= 8*1024**2 or total > 96*1024**2:
                raise ValueError("Palette trop volumineuse. Utiliser le mode par secteurs.")
            proc.stdin.write(raw + b"\n")
        proc.stdin.close()
