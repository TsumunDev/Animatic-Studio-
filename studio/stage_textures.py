"""Read the requested local PNGs through the same bounded pack stack as Blender."""
import base64
import json
import re
import itertools
from pathlib import Path
import struct
import sys
from contextlib import ExitStack
import os
import zipfile
from assets import AssetPack, AssetError, _archive_header
import stage_models


def slab(pack, key):
    """Use only a single deterministic cuboid, never a fallback or weighted proxy."""
    name, kind = key.split("/")
    if not re.fullmatch(r"minecraft:[a-z0-9_]{1,75}_slab", name):
        return
    lo, hi = {"bottom": (0, .5), "top": (.5, 1), "double": (0, 1)}[kind]
    selected = []

    def choose(value, pos, salt):
        if isinstance(value, list):
            if len(value) != 1:
                raise AssetError("unsupported_stage_variant")
            value = value[0]
        if not isinstance(value, dict):
            raise AssetError("invalid_stage_variant")
        selected.append(value.get("model"))
        return value

    pack.issues.clear()
    faces = pack.model_faces(name, {"type": kind, "waterlogged": "false"}, (0, 0, 0), choose=choose)
    if "debug_cube_fallback" in pack.issues or len(faces) != 6 or len(selected) != 1 or not isinstance(selected[0], str):
        return
    corners = set(itertools.product((0, 1), (lo, hi), (0, 1)))
    sides = {}
    for face in faces:
        if (face.tint or face.force_translucent or not face.texture or
                not re.fullmatch(r"minecraft:block/[a-z0-9_/.-]{1,120}", face.texture)):
            return
        for axis in range(3):
            for high in (0, 1):
                edge = (lo, hi)[high] if axis == 1 else high
                if set(face.verts) == {p for p in corners if p[axis] == edge}:
                    sides[axis * 2 + high] = dict(verts=face.verts, uv=[(u, 1-v) for u, v in face.uv],
                                                  tile=face.texture.split(":")[1])
    if len(sides) == 6:
        return dict(model=selected[0], faces=[sides[i] for i in range(6)])


def stairs(pack, key):
    """Resolve a dry Java stair. Keep UVs and winding from the selected client model."""
    name, half, facing, shape = key.split("/")
    if not re.fullmatch(r"minecraft:[a-z0-9_]{1,73}_stairs", name):
        return
    if half not in ("bottom", "top") or facing not in ("north", "south", "west", "east"):
        return
    if shape not in ("straight", "inner_left", "inner_right", "outer_left", "outer_right"):
        return
    selected = []

    def choose(value, pos, salt):
        if isinstance(value, list) and len(value) == 1:
            value = value[0]
        if not isinstance(value, dict):
            raise AssetError("unsupported_stage_variant")
        selected.append(value.get("model"))
        return value

    pack.issues.clear()
    props = dict(half=half, facing=facing, shape=shape, waterlogged="false")
    faces = pack.model_faces(name, props, (0, 0, 0), choose=choose)
    if pack.issues or len(selected) != 1 or not isinstance(selected[0], str) or not 6 <= len(faces) <= 24:
        return
    tiles = {}
    for face in faces:
        if (face.tint or face.force_translucent or not face.texture or
                not re.fullmatch(r"minecraft:block/[a-z0-9_/.-]{1,120}", face.texture)):
            return
        a, b, c, d = face.verts
        if any(v not in (0, .5, 1) for p in face.verts for v in p):
            return
        edges = [tuple(q - p for p, q in zip(a, point)) for point in (b, d)]
        if any(sum(v != 0 for v in e) != 1 for e in edges):
            return
        u, v = (next(i for i, t in enumerate(edge) if t) for edge in edges)
        if u == v or any(c[i] != b[i] + d[i] - a[i] for i in range(3)):
            return
        axis = 3 - u - v
        positive = ((u+1) % 3 == v) == (edges[0][u]*edges[1][v] > 0)
        side = axis*2 + int(positive)
        nu, nv = int(2*abs(edges[0][u])), int(2*abs(edges[1][v]))
        for i, j in itertools.product(range(nu), range(nv)):
            def point(values, x, y):
                return tuple(p+(q-p)*x/nu+(r-p)*y/nv for p, q, r in zip(values[0], values[1], values[3]))
            offsets = [(i, j), (i+1, j), (i+1, j+1), (i, j+1)]
            verts = [point(face.verts, *xy) for xy in offsets]
            uv = [(s, 1-t) for s, t in (point(face.uv, *xy) for xy in offsets)]
            cell = [int(2*min(col)) for col in zip(*verts)]
            cell[axis] -= int(positive)
            if min(cell) < 0 or max(cell) > 1:
                return
            index = cell[0]+2*cell[1]+4*cell[2]
            if (index, side) in tiles:
                return
            tiles[index, side] = dict(verts=verts, uv=uv, tile=face.texture.split(":")[1], side=side)
    # A full half plus the actual outer horizontal surface of the opposite half.
    outer = 3 if half == "bottom" else 2
    mask = 0x33 if half == "bottom" else 0xcc
    for index, side in tiles:
        if side == outer and bool(index & 2) == (half == "bottom"):
            mask |= 1 << index
    result = []
    for index in range(8):
        if mask & (1 << index):
            for side in range(6):
                step = 1 << (side//2)
                if bool(index & step) != bool(side % 2) and mask & (1 << (index ^ step)):
                    continue
                if (index, side) not in tiles:
                    return
                result.append(tiles[index, side])
    return dict(model=selected[0], faces=result, mask=mask)


_PANEL_SIDES = ("west", "east", "down", "up", "north", "south")


def panel(pack, key):
    """Resolve the actual cuboid skin, including the missing cap at a door seam."""
    name, facing, half, opened, powered, *hinge = key.split("/")
    if not re.fullmatch(r"minecraft:[a-z0-9_]{1,70}_(?:trapdoor|door)", name):
        return
    door = name.endswith("_door")
    if (facing not in ("north", "east", "south", "west")
            or opened not in ("true", "false") or powered not in ("true", "false")):
        return
    props = dict(facing=facing, half=half, open=opened, powered=powered)
    if door:
        if half not in ("lower", "upper") or hinge not in (["left"], ["right"]):
            return
        props["hinge"] = hinge[0]
    else:
        if half not in ("bottom", "top") or hinge:
            return
        props["waterlogged"] = "false"
    selected = []

    def choose(value, pos, salt):
        if isinstance(value, list) and len(value) == 1:
            value = value[0]
        if not isinstance(value, dict):
            raise AssetError("unsupported_stage_variant")
        selected.append(value.get("model"))
        return value

    pack.issues.clear()
    faces = pack.model_faces(name, props, (0, 0, 0), choose=choose)
    if pack.issues or len(selected) != 1 or not isinstance(selected[0], str):
        return
    if len(faces) not in ((5, 6) if door else (6,)):
        return
    bounds = [(min(col), max(col)) for col in zip(*(p for f in faces for p in f.verts))]
    sides = {}
    for face in faces:
        if (face.tint or face.force_translucent or not face.texture or
                not re.fullmatch(r"minecraft:block/[a-z0-9_/.-]{1,120}", face.texture)):
            return
        for side, direction in enumerate(_PANEL_SIDES):
            axis = side // 2
            edge = bounds[axis][side % 2]
            corners = {p for p in itertools.product(*bounds) if p[axis] == edge}
            if set(face.verts) == corners:
                if side in sides or face.cull not in (None, direction):
                    return
                sides[side] = dict(verts=face.verts, uv=[(u, 1-v) for u, v in face.uv],
                                   tile=face.texture.split(":")[1], side=side,
                                   cull=face.cull is not None)
                break
        else:
            return
    return dict(model=selected[0], faces=[sides[i] for i in sorted(sides)], panel=True)


def fence(pack, key):
    """Read the selected post and rail faces, preserving Java rotations and UV lock."""
    name, mask = key.split("/")
    if not re.fullmatch(r"minecraft:[a-z0-9_]{1,73}_fence", name) or not re.fullmatch("[01]{4}", mask):
        return
    props = {k: "true" if bit == "1" else "false"
             for k, bit in zip(("north", "east", "south", "west"), mask)}
    count = mask.count("1")
    return _connected(pack, name, props, count + 1, 6 + 10 * count)


def wall(pack, key):
    """The fifth digit is the stored 'up' flag, independent of the four side heights."""
    name, mask = key.split("/")
    if not re.fullmatch(r"minecraft:[a-z0-9_]{1,74}_wall", name) or not re.fullmatch("[012]{4}[01]", mask):
        return
    post = int(mask[4])
    sides = 4 - mask[:4].count("0")
    if not (post or sides):
        return
    props = {k: ("none", "low", "tall")[int(bit)]
             for k, bit in zip(("north", "east", "south", "west"), mask)}
    props["up"] = "true" if post else "false"
    return _connected(pack, name, props, post + sides, 6 * post + 5 * sides)


_PANE_NAMES = {"minecraft:glass_pane"} | {
    f"minecraft:{color}_stained_glass_pane" for color in (
        "white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray",
        "light_gray", "cyan", "purple", "blue", "brown", "green", "red", "black")
}


def pane(pack, key):
    """Keep the original alpha texture. The stage handles the stained glass coverage."""
    name, mask = key.split("/")
    if name not in _PANE_NAMES or not re.fullmatch("[01]{4}", mask):
        return
    props = {k: "true" if bit == "1" else "false"
             for k, bit in zip(("north", "east", "south", "west"), mask)}
    return _connected(pack, name, props, 5, 6 + 4 * mask.count("1"))


def bars(pack, key):
    """Keep both sides and the small offsets of the client's horizontal strips."""
    name, mask = key.split("/")
    if name != "minecraft:iron_bars" or not re.fullmatch("[01]{4}", mask):
        return
    props = {k: "true" if bit == "1" else "false"
             for k, bit in zip(("north", "east", "south", "west"), mask)}
    count = mask.count("1")
    # The isolated post or the end cap contributes four faces. The alternate
    # south and west arms have two extra faces spanning the whole height.
    caps = int(count < 2)
    return _connected(pack, name, props, 1 + caps + count,
                      4 + 4 * caps + 7 * count + 2 * mask[2:].count("1"))


def detail(pack, key):
    """Only deterministic variants with a matching native silhouette are eligible."""
    name, *args = key.split("/")
    if re.fullmatch(r"minecraft:[a-z0-9_]{1,70}_fence_gate", name):
        if len(args) != 3 or args[0] not in ("north", "east", "south", "west") or any(
                flag not in ("true", "false") for flag in args[1:]):
            return
        props = dict(zip(("facing", "in_wall", "open"), args))
        count = 38 if name == "minecraft:bamboo_fence_gate" and args[2] == "false" else 40
    elif name in ("minecraft:wheat", "minecraft:carrots", "minecraft:potatoes", "minecraft:beetroots"):
        if len(args) != 1 or not re.fullmatch("[0-3]" if name.endswith(":beetroots") else "[0-7]", args[0]):
            return
        props, count = {"age": args[0]}, 8
    elif name in ("minecraft:torch", "minecraft:soul_torch") and args == ["standing"]:
        props, count = {}, 6
    elif name == "minecraft:redstone_lamp" and args in (["true"], ["false"]):
        props, count = {"lit": args[0]}, 6
    else:
        return
    return _connected(pack, name, props, 1, count, dry=False)


def _connected(pack, name, props, part_count, face_count, dry=True):
    if dry:
        props["waterlogged"] = "false"
    selected = []

    def choose(value, pos, salt):
        if isinstance(value, list) and len(value) == 1:
            value = value[0]
        if not isinstance(value, dict) or not isinstance(value.get("model"), str):
            raise AssetError("unsupported_stage_variant")
        selected.append(value["model"])
        return value

    pack.issues.clear()
    faces = pack.model_faces(name, props, (0, 0, 0), choose=choose)
    if pack.issues or len(selected) != part_count or len(faces) != face_count:
        return
    result = []
    for face in faces:
        if (face.tint or (face.force_translucent and name not in _PANE_NAMES) or not face.texture or
                not re.fullmatch(r"minecraft:block/[a-z0-9_/.-]{1,120}", face.texture)):
            return
        a, b, _, d = face.verts
        axes = [i for i in range(3) if all(p[i] == a[i] for p in face.verts)]
        if len(axes) != 1:
            return
        axis = axes[0]
        u, v = (axis + 1) % 3, (axis + 2) % 3
        normal = (b[u] - a[u]) * (d[v] - a[v]) - (b[v] - a[v]) * (d[u] - a[u])
        side = axis * 2 + int(normal > 0)
        if not normal or face.cull not in (None, _PANEL_SIDES[side]):
            return
        result.append(dict(verts=face.verts, uv=[(u, 1-v) for u, v in face.uv],
                           tile=face.texture.split(":")[1], side=side, cull=face.cull is not None))
    # The native reader validates every cuboid and connection before accepting the model.
    return dict(model=selected[0], parts=selected[1:], faces=result, panel=True)


def texture_inventory(paths):
    """Compare resource names only, highest priority first. Never unpack archives."""
    if not 2 <= len(paths) <= 15:
        raise ValueError("Invalid pack count")
    remaining = 120000
    hits = {}

    def walk(folder, base, depth=0):
        nonlocal remaining
        if depth > 16:
            raise ValueError("Pack nesting limit")
        with os.scandir(folder) as listing:
            for entry in listing:
                remaining -= 1
                if remaining < 0:
                    raise ValueError("Pack entry limit")
                path = Path(entry.path)
                if entry.is_symlink() or path.resolve(strict=True) != path:
                    raise ValueError("Redirected pack entry")
                if entry.is_dir(follow_symlinks=False):
                    yield from walk(path, base, depth+1)
                elif entry.is_file(follow_symlinks=False):
                    yield path.relative_to(base).as_posix()

    for rank, path in enumerate(paths, 1):
        root = Path(path).resolve(strict=True)
        with ExitStack() as stack:
            if root.is_dir():
                folder = root / "assets"
                if not folder.exists():
                    continue
                if folder.resolve(strict=True) != folder:
                    raise ValueError("Redirected assets")
                names = walk(folder, root)
            elif root.is_file() and root.suffix.lower() in (".zip", ".jar"):
                _archive_header(root)
                archive = stack.enter_context(zipfile.ZipFile(root))
                remaining -= len(archive.infolist())
                if remaining < 0:
                    raise ValueError("Pack entry limit")
                names = (e.filename for e in archive.infolist() if not e.is_dir())
            else:
                raise ValueError("Invalid pack")
            for name in names:
                if len(name) > 256 or ".." in name or "//" in name:
                    continue
                match = re.fullmatch(r"assets/([a-z0-9_.-]+)/textures/([a-z0-9_./-]+)\.png", name)
                if not match:
                    continue
                key = ":".join(match.groups())
                ranks = hits.setdefault(key, [])
                if not ranks or ranks[-1] != rank:
                    ranks.append(rank)
    overlaps = sorted(key for key, ranks in hits.items() if len(ranks) > 1)
    return dict(total=len(overlaps), textures=len(hits),
                examples=[(key, hits[key]) for key in overlaps[:16]])


def main():
    if sys.argv[1] == "--inspect-packs":
        print(json.dumps(texture_inventory(sys.argv[2:])))
        return
    request = json.loads(sys.argv[1])
    names, keys = request["tiles"], request["slabs"]
    if request["version"] != 1 or not isinstance(keys, list) or len(keys) > 64:
        raise ValueError("Invalid stage request")
    models = {}
    if not isinstance(names, list) or len(names) > 512:
        raise ValueError("Invalid texture request")
    limit = 12 << 20
    output = {}
    animations = {}
    budget = 256 << 10
    with AssetPack([Path(p) for p in sys.argv[2:]]) as pack:
        for key in keys:
            try:
                if "_door/" in key or "_trapdoor/" in key:
                    entry = panel(pack, key)
                elif "_wall/" in key:
                    entry = wall(pack, key)
                elif key.startswith("minecraft:iron_bars/"):
                    entry = bars(pack, key)
                elif "glass_pane/" in key:
                    entry = pane(pack, key)
                elif "_fence/" in key:
                    entry = fence(pack, key)
                elif "_stairs/" in key:
                    entry = stairs(pack, key)
                else:
                    entry = slab(pack, key) if "_slab/" in key else detail(pack, key)
            except (ValueError, KeyError, TypeError):
                continue
            if entry:
                extra = sorted({f["tile"] for f in entry["faces"]} - set(names))
                if len(names) + len(extra) <= 512:
                    names.extend(extra)
                    models[key] = entry
        geometry = stage_models.models(pack, request.get("states", []), names)
        for name in names:
            ranks = []
            blob = pack.texture_bytes(name, ranks=ranks)
            if not blob or len(blob) > min(1 << 20, limit):
                continue
            width, height = struct.unpack_from(">II", blob, 16)
            if width > 512 or height > 4096 or width * height > 512 * 512:
                continue
            if "block/" in name:
                meta = pack.texture_metadata(name, ranks[0])
                if meta and "animation" in meta:
                    info = meta["animation"]
                    size = len(json.dumps(info))
                    if not isinstance(info, dict) or size > min(budget, 65536):
                        continue
                    animations[name] = info
                    budget -= size
            limit -= len(blob)
            output[name] = [ranks[0], base64.b64encode(blob).decode("ascii")]
    print(json.dumps(dict(version=1, tiles=output, models=models, animations=animations, geometry=geometry), separators=(",", ":")))


if __name__ == "__main__":
    main()
