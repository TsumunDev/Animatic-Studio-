"""Bounded Minecraft Java JSON block model reader (no Blender dependency).

Pack priority is lowest to highest. Standard cuboid models only; no mod render
hooks, biome colour, animated atlas, fluids, generated item models, or game RNG.
"""

from collections import OrderedDict
from contextlib import ExitStack
from dataclasses import dataclass
import json
import math
from pathlib import Path
import re
import struct
import zipfile
import zlib

if __package__:
    from .vanilla_defaults import defaults as _vanilla_defaults
else:
    from vanilla_defaults import defaults as _vanilla_defaults


MAX_PACKS = 16
MAX_ARCHIVE_BYTES = 512 << 20
MAX_CENTRAL_DIRECTORY = 32 << 20
MAX_ARCHIVE_ENTRIES = 65_534
MAX_JSON = 1 << 20
MAX_TEXTURE = 16 << 20
MAX_TEXTURE_DIM = 4096
MAX_CHAIN = 48
MAX_PARTS = 256
MAX_ELEMENTS = 256
MAX_FACES = 1536
# Geometry counts dominate memory. Curves or custom-rendered meshes are not read.
JSON_CACHE_BYTES = 8 << 20
MODEL_CACHE_FACES = 16_384

_NAME = re.compile(r"[a-z0-9._-]+")
_PATH = re.compile(r"[a-z0-9._/-]+")
_DIRS = {
    "down": (0, -1, 0), "up": (0, 1, 0),
    "north": (0, 0, -1), "south": (0, 0, 1),
    "west": (-1, 0, 0), "east": (1, 0, 0),
}
_LOOKUP_DIR = {vector: name for name, vector in _DIRS.items()}
# Vertex 0 is the upper-left texture corner before rotation. Each quad
# is counterclockwise as viewed from its outward side in Minecraft XYZ.
_VERTICES = {
    "down": ((0, 0, 1), (0, 0, 0), (1, 0, 0), (1, 0, 1)),
    "up": ((0, 1, 0), (0, 1, 1), (1, 1, 1), (1, 1, 0)),
    "north": ((1, 1, 0), (1, 0, 0), (0, 0, 0), (0, 1, 0)),
    "south": ((0, 1, 1), (0, 0, 1), (1, 0, 1), (1, 1, 1)),
    "west": ((0, 1, 0), (0, 0, 0), (0, 0, 1), (0, 1, 1)),
    "east": ((1, 1, 1), (1, 0, 1), (1, 0, 0), (1, 1, 0)),
}
_UV_CORNERS = ((0, 0), (0, 1), (1, 1), (1, 0))
_INVISIBLE = {
    "minecraft:air", "minecraft:cave_air", "minecraft:void_air",
    "minecraft:barrier", "minecraft:light", "minecraft:structure_void",
}
_FLUIDS = {"minecraft:water", "minecraft:lava", "minecraft:bubble_column"}
_UNSUPPORTED_MODEL_KEYS = {"loader", "neoforge:loader", "fabric:loader", "geometry", "transform"}
_MID = (0.5, 0.5, 0.5)
_ABSENT = object()

Point = tuple[float, float, float]
UV = tuple[float, float]


@dataclass(frozen=True, slots=True)
class Face:
    verts: tuple[Point, Point, Point, Point]
    uv: tuple[UV, UV, UV, UV]
    texture: str | None
    cull: str | None
    tint: bool
    force_translucent: bool = False


class AssetError(ValueError):
    """Invalid or unsupported resource. Renderer may show its debug fallback."""


def _rid(value):
    if not isinstance(value, str) or not 1 <= len(value) <= 256:
        raise AssetError("invalid_resource_id")
    namespace, sep, path = value.partition(":")
    if not sep:
        namespace, path = "minecraft", namespace
    if (not _NAME.fullmatch(namespace) or namespace in {".", ".."}
            or not _PATH.fullmatch(path)
            or any(bit in {"", ".", ".."} for bit in path.split("/"))):
        raise AssetError("invalid_resource_id")
    return f"{namespace}:{path}"


def _path(resource, kind, extension):
    ns, item = _rid(resource).split(":")
    return f"assets/{ns}/{kind}/{item}.{extension}"


def _archive_header(path):
    # Bound central-directory allocations before ZipFile parses entries. ZIP64 and
    # multi-disk archives are outside this viewer's resource-pack profile.
    size = path.stat().st_size
    if size > MAX_ARCHIVE_BYTES:
        raise AssetError("archive_too_large")
    with path.open("rb") as stream:
        stream.seek(max(0, size - (65_535 + 22)))
        tail = stream.read()
    end = tail.rfind(b"PK\x05\x06")
    while end >= 0:
        if len(tail) - end >= 22:
            disk, c_disk, count, total, central, start, comment = struct.unpack_from(
                "<4H2IH", tail, end + 4)
            if end + 22 + comment == len(tail):
                if (disk or c_disk or count != total or total > MAX_ARCHIVE_ENTRIES
                        or central > MAX_CENTRAL_DIRECTORY or start + central > size):
                    raise AssetError("unsupported_archive_directory")
                return
        end = tail.rfind(b"PK\x05\x06", 0, end)
    raise AssetError("invalid_archive_header")


def biome_water_color(effects):
    """Decode a Java water tint for both the map and compact vertex colours."""
    value = effects.get("water_color") if isinstance(effects, dict) else None
    if isinstance(value, str) and re.fullmatch(r"#[a-fA-F0-9]{6}", value):
        value = int(value[1:], 16)
    if type(value) is int and 0 <= value <= 0xffffff:
        return [(value >> shift) & 255 for shift in (16, 8, 0)]
    return None


def _dict(value):
    if not isinstance(value, dict):
        raise AssetError("invalid_model_object")
    return value


def _vec(value, n, divisor=1):
    if not isinstance(value, list) or len(value) != n:
        raise AssetError("invalid_model_coordinates")
    if any(type(x) not in (int, float) or not -256 <= x <= 256 for x in value):
        raise AssetError("invalid_model_coordinates")
    return tuple(x / divisor for x in value)


def _degrees(value, step=90):
    if type(value) is not int or value % step or not -360 <= value <= 360:
        raise AssetError("unsupported_rotation")
    return value % 360


def _angle(value):
    if type(value) not in (int, float) or not -360 <= value <= 360:
        raise AssetError("unsupported_element_rotation")
    return value


def _axis(v, axis, co, si):
    """Rotate a vector in a right-handed coordinate system."""
    x, y, z = v
    if axis == "x":
        return x, co * y - si * z, si * y + co * z
    if axis == "y":
        return co * x + si * z, y, -si * x + co * z
    return co * x - si * y, si * x + co * y, z


_CARDINAL = ((1, 0), (0, -1), (-1, 0), (0, 1))


def _state_vector(v, x, y):
    return _axis(_axis(v, "x", *_CARDINAL[x // 90]), "y", *_CARDINAL[y // 90])


def _relative(point, center, transform):
    delta = tuple(a - b for a, b in zip(point, center))
    return tuple(a + b for a, b in zip(transform(delta), center))


def _state_point(p, x, y):
    if not x and not y:
        return p
    return _relative(p, _MID, lambda v: _state_vector(v, x, y))


def _state_dir(direction, x, y):
    return _LOOKUP_DIR[_state_vector(_DIRS[direction], x, y)]


def _default_uv(direction, lo, hi):
    x, y, z = lo
    X, Y, Z = hi
    if direction == "down":
        return x, 1 - Z, X, 1 - z
    if direction == "up":
        return x, z, X, Z
    if direction == "north":
        return 1 - X, 1 - Y, 1 - x, 1 - y
    if direction == "south":
        return x, 1 - Y, X, 1 - y
    if direction == "west":
        return z, 1 - Y, Z, 1 - y
    return 1 - Z, 1 - Y, 1 - z, 1 - y


def _uv_lock(uv, direction, x, y):
    """Reorient face projection about its UV centre for cardinal state rotation."""
    canonical = _VERTICES[_state_dir(direction, x, y)]
    locked = [_UV_CORNERS[canonical.index(_state_point(v, x, y))]
              for v in _VERTICES[direction]]
    origin, vstep, _, ustep = locked
    return tuple(tuple(origin[k] + u * (ustep[k] - origin[k])
                       + v * (vstep[k] - origin[k]) for k in range(2))
                 for u, v in uv)


def _options(value, actual):
    if not isinstance(value, str) or not value:
        raise AssetError("invalid_blockstate_condition")
    if actual is None:
        return False
    negate = value.startswith("!")
    options = value[1:] if negate else value
    tokens = options.split("|")
    if not all(tokens) or len(tokens) > 256:
        raise AssetError("invalid_blockstate_condition")
    return (actual in tokens) != negate


def _condition(condition, props, issues, depth=0):
    if depth > 16:
        raise AssetError("condition_depth")
    if isinstance(condition, str):
        return _variant_matches(condition, props)
    for name, value in _dict(condition).items():
        if name in {"OR", "AND"}:
            if not isinstance(value, list) or not 1 <= len(value) <= MAX_PARTS:
                raise AssetError("invalid_blockstate_condition")
            results = [_condition(v, props, issues, depth + 1) for v in value]
            if not (any(results) if name == "OR" else all(results)):
                return False
        else:
            if name not in props:
                issues.add("multipart_missing_property")
            if not _options(value, props.get(name)):
                return False
    return True


def _variant_matches(key, props):
    if key == "":
        return True
    pairs = [part.partition("=") for part in key.split(",")]
    if not all(k and eq and v for k, eq, v in pairs):
        raise AssetError("invalid_variant")
    return all(_options(v, props.get(k)) for k, _, v in pairs)


def _weighted(value, pos, salt):
    if not isinstance(value, list):
        return _dict(value)
    if not 1 <= len(value) <= MAX_PARTS:
        raise AssetError("invalid_variant_count")
    parsed = [_dict(item) for item in value]
    weights = [item.get("weight", 1) for item in parsed]
    if any(type(w) is not int or not 1 <= w <= 1_000_000 for w in weights):
        raise AssetError("invalid_variant_weight")
    # Explicitly not Minecraft's RNG. Stable across runs and independent of PYTHONHASHSEED.
    pick = zlib.crc32(f"{pos[0]},{pos[1]},{pos[2]};{salt}".encode("ascii")) % sum(weights)
    for item, weight in zip(parsed, weights):
        if pick < weight:
            return item
        pick -= weight
    raise AssertionError("weighted selection overflow")


class AssetPack:
    """Read stand-alone asset folders and ZIP/JAR files, highest priority last.

    issues exposes bounded categories of unsupported/invalid/missing resources.
    Use with a context manager so pack handles are closed even after an error.
    """

    def __init__(self, paths: list[Path]):
        if len(paths) > MAX_PACKS:
            raise AssetError("too_many_asset_packs")
        self.issues = set()
        self._packs = []
        self._json = OrderedDict()
        self._json_bytes = 0
        self._baked = OrderedDict()
        self._baked_faces = 0
        self._texture_state = OrderedDict()
        self._selection = OrderedDict()
        self._choice_weight = 0
        self.vanilla_version = None
        self._stack = ExitStack()
        self._closed = False
        try:
            for path in paths:
                source = Path(path).resolve(strict=True)
                if source.is_dir():
                    self._packs.append(source)
                elif source.is_file() and source.suffix.lower() in {".zip", ".jar"}:
                    _archive_header(source)
                    archive = self._stack.enter_context(zipfile.ZipFile(source))
                    if len(archive.infolist()) > MAX_ARCHIVE_ENTRIES:
                        raise AssetError("archive_too_many_entries")
                    self._packs.append(archive)
                else:
                    raise AssetError("invalid_pack_source")
            if self._packs:
                try:
                    raw = self._read("version.json", MAX_JSON, self._packs[:1])
                    version = None if raw is None else _dict(json.loads(raw)).get("id")
                    if version in ("26.3", "26.4"):
                        self.vanilla_version = version
                except (AssetError, OSError, ValueError, RecursionError):
                    self.issues.add("unreadable_vanilla_version")
            for source in self._packs:
                try:
                    raw = self._read("pack.mcmeta", MAX_JSON, [source])
                    if raw is not None and _dict(json.loads(raw)).get("overlays"):
                        self.issues.add("unsupported_pack_overlay_directories")
                except (AssetError, OSError, ValueError, RecursionError):
                    self.issues.add("invalid_pack_metadata")
        except BaseException:
            self.close()
            raise

    def close(self):
        if not self._closed:
            self._closed = True
            self._stack.close()
            self._packs.clear()
            self._json.clear()
            self._baked.clear()
            self._texture_state.clear()
            self._selection.clear()
            self._choice_weight = 0
            self._json_bytes = 0
            self._baked_faces = 0

    def __enter__(self):
        if self._closed:
            raise RuntimeError("Asset pack already closed")
        return self

    def __exit__(self, *_):
        self.close()

    def protected_states(self):
        """Conservative exception list for overlays above a verified client."""
        changed = set()
        prefix = "assets/minecraft/"
        for source in self._packs:
            if isinstance(source, Path):
                root = source / prefix
                for folder in ("models", "textures"):
                    try:
                        (root / folder).lstat()
                    except FileNotFoundError:
                        continue
                    return None
                states = root / "blockstates"
                try:
                    states.lstat()
                except FileNotFoundError:
                    continue
                if states.resolve() != states or not states.is_dir():
                    return None
                entries = (prefix + "blockstates/" + file.name.lower() for file in states.iterdir())
            else:
                entries = (item.filename for item in source.infolist())
            for entry in entries:
                if entry.startswith((prefix + "models/", prefix + "textures/")):
                    return None
                if not entry.startswith(prefix + "blockstates/") or not entry.endswith(".json"):
                    continue
                name = entry[len(prefix + "blockstates/"):-5]
                if not name or not name.isascii() or not name.replace("_", "x").isalnum():
                    return None
                changed.add(name.lower())
                if len(changed) > 128:
                    return None
        raw = ",".join(sorted(changed))
        return raw if len(raw) <= 4096 else None

    def _shadowed(self, entry, winner):
        # Inspect the names of lower overlays only. Never read or decompress
        # the files they contain, and exclude the client at index zero.
        for rank in range(winner + 1, len(self._packs)):
            pack = self._packs[-rank]
            try:
                if isinstance(pack, Path):
                    file = (pack / entry).resolve()
                    if not file.is_relative_to(pack) or not file.is_file():
                        continue
                elif pack.getinfo(entry).is_dir():
                    continue
                yield rank
            except KeyError:
                continue
            except (OSError, RuntimeError):
                self.issues.add("incomplete_texture_diagnostics")

    def _read(self, entry, limit, packs=None, ranks=None):
        if self._closed:
            raise RuntimeError("Asset pack already closed")
        sources = self._packs if packs is None else packs
        for rank, pack in enumerate(reversed(sources), 1):
            if isinstance(pack, Path):
                try:
                    file = (pack / entry).resolve()
                    if not file.is_relative_to(pack):
                        raise AssetError("asset_path_escape")
                    if not file.is_file():
                        continue
                    if file.stat().st_size > limit:
                        raise AssetError("asset_too_large")
                    with file.open("rb") as stream:
                        data = stream.read(limit + 1)
                except (OSError, RuntimeError) as exc:
                    raise AssetError("unreadable_asset") from exc
            else:
                try:
                    info = pack.getinfo(entry)
                except KeyError:
                    continue
                if info.file_size > limit or info.compress_size > limit * 2:
                    raise AssetError("asset_too_large")
                if info.compress_type not in (zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED):
                    raise AssetError("unsupported_archive_compression")
                try:
                    with pack.open(info) as stream:
                        data = stream.read(limit + 1)
                except (zipfile.BadZipFile, NotImplementedError, RuntimeError, EOFError,
                        OSError, zlib.error, ValueError) as exc:
                    raise AssetError("unreadable_archive_asset") from exc
            if len(data) > limit:
                raise AssetError("asset_too_large")
            if ranks is not None:
                ranks.append(0 if rank == len(sources) else rank)
            return data
        return None

    def _json_entry(self, entry, rank=0):
        key = (entry, rank)
        cached = self._json.get(key, _ABSENT)
        if cached is not _ABSENT:
            self._json.move_to_end(key)
            return cached[0]
        raw = self._read(entry, MAX_JSON, self._packs[-rank:] if rank else None)
        try:
            result = None if raw is None else _dict(json.loads(raw))
        except (ValueError, RecursionError) as exc:
            raise AssetError("invalid_asset_json") from exc
        size = len(raw or b"") + len(entry) + 128
        while self._json and (self._json_bytes + size > JSON_CACHE_BYTES or len(self._json) >= 2048):
            _, (_, removed) = self._json.popitem(last=False)
            self._json_bytes -= removed
        self._json[key] = (result, size)
        self._json_bytes += size
        return result

    def _model(self, resource, stack=()):
        if resource in stack or len(stack) >= MAX_CHAIN:
            raise AssetError("model_parent_cycle_or_depth")
        if resource.startswith(("minecraft:builtin/", "builtin:")):
            raise AssetError("unsupported_builtin_model")
        model = self._json_entry(_path(resource, "models", "json"))
        if model is None:
            raise AssetError("missing_block_model")
        if _UNSUPPORTED_MODEL_KEYS.intersection(model):
            raise AssetError("unsupported_model_loader")
        inherited, elements = {}, None
        if "parent" in model:
            inherited, elements = self._model(_rid(model["parent"]), (*stack, resource))
        textures = dict(inherited)
        textures.update(_dict(model.get("textures", {})))
        if len(textures) > 512:
            raise AssetError("texture_alias_limit")
        if "elements" in model:
            elements = model["elements"]
        if elements is not None and (not isinstance(elements, list) or len(elements) > MAX_ELEMENTS):
            raise AssetError("invalid_element_count")
        return textures, elements

    def _texture(self, raw, aliases):
        try:
            seen = set()
            force_translucent = False
            steps = 0
            while isinstance(raw, dict) or (isinstance(raw, str) and raw.startswith("#")):
                steps += 1
                if steps > MAX_CHAIN:
                    raise AssetError("texture_alias_cycle_or_depth")
                if isinstance(raw, dict):
                    flag = raw.get("force_translucent", False)
                    if type(flag) is not bool or "sprite" not in raw:
                        raise AssetError("unsupported_texture_definition")
                    force_translucent |= flag
                    raw = raw["sprite"]
                    continue
                key = raw[1:]
                if key in seen or len(seen) >= MAX_CHAIN:
                    raise AssetError("texture_alias_cycle_or_depth")
                seen.add(key)
                raw = aliases.get(key)
            if raw is None:
                raise AssetError("missing_face_texture")
            return _rid(raw), force_translucent
        except AssetError as exc:
            self.issues.add(str(exc))
            return None, False

    def texture_bytes(self, texture: str, *, ranks=None, conflicts=False) -> bytes | None:
        """Optional output ranks use 1 for the top overlay and 0 for the base."""
        if ranks is not None:
            ranks.clear()
        try:
            entry = _path(texture, "textures", "png")
            blob = self._read(entry, MAX_TEXTURE, ranks=ranks)
            if blob is None:
                self.issues.add("missing_texture_image")
                return None
            if len(blob) < 33 or not blob.startswith(b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR"):
                raise AssetError("invalid_texture_png")
            width, height = struct.unpack_from(">II", blob, 16)
            if not (1 <= width <= MAX_TEXTURE_DIM and 1 <= height <= MAX_TEXTURE_DIM):
                raise AssetError("texture_dimensions_limit")
            if conflicts and ranks and ranks[0]:
                ranks.extend(self._shadowed(entry, ranks[0]))
            return blob
        except AssetError as exc:
            self.issues.add(str(exc))
            return None

    def texture_metadata(self, texture: str, rank=0) -> dict | None:
        """Only the PNG provider and higher-priority overlays can animate it."""
        try:
            return self._json_entry(_path(texture, "textures", "png.mcmeta"), rank)
        except AssetError as exc:
            self.issues.add(str(exc))
            return None

    def _bake(self, resource, xi, yi, lock):
        key = (resource, xi, yi, lock)
        cached = self._baked.get(key, _ABSENT)
        if cached is not _ABSENT:
            self._baked.move_to_end(key)
            return cached
        aliases, elements = self._model(resource)
        if elements is None:
            raise AssetError("unsupported_model_without_elements")
        faces = tuple(face for e in elements for face in
                      self._element(_dict(e), aliases, xi, yi, lock))
        while self._baked and (self._baked_faces + len(faces) > MODEL_CACHE_FACES
                               or len(self._baked) >= 1024):
            _, old = self._baked.popitem(last=False)
            self._baked_faces -= len(old)
        self._baked[key] = faces
        self._baked_faces += len(faces)
        return faces

    def _element(self, element, aliases, xi, yi, lock):
        lo = _vec(element.get("from"), 3, 16)
        hi = _vec(element.get("to"), 3, 16)
        # Keep reversed bounds: official 26.3 snow/spawner models deliberately
        # reverse one axis to emit inner faces with inward winding.
        rotate = None
        if "rotation" in element:
            r = _dict(element["rotation"])
            center = _vec(r.get("origin"), 3, 16)
            if "axis" in r or "angle" in r:
                axis, angle = r.get("axis"), _angle(r.get("angle"))
                if axis not in ("x", "y", "z"):
                    raise AssetError("unsupported_element_rotation")
                if angle:
                    co, si = math.cos(math.radians(angle)), math.sin(math.radians(angle))
                    rescale = r.get("rescale", False)
                    if type(rescale) is not bool or (rescale and co <= 0.00001):
                        raise AssetError("unsupported_element_rescale")
                    scales = tuple(1 if axis == i or not rescale else 1 / co for i in "xyz")
                    def rotate(v):
                        return _relative(v, center, lambda p: tuple(
                            a * b for a, b in zip(_axis(p, axis, co, si), scales)))
            elif any(a in r for a in "xyz"):
                turns = tuple((axis, math.cos(math.radians(angle)), math.sin(math.radians(angle)))
                              for axis in "xyz" if (angle := _angle(r.get(axis, 0))))
                if turns:
                    if r.get("rescale"):
                        raise AssetError("unsupported_euler_rescale")
                    if len(turns) > 1:
                        self.issues.add("approximate_euler_rotation_order")
                    def euler(v):
                        for axis, co, si in turns:
                            v = _axis(v, axis, co, si)
                        return v
                    def rotate(v):
                        return _relative(v, center, euler)
            else:
                raise AssetError("unsupported_element_rotation")
        for direction, settings in _dict(element.get("faces")).items():
            if direction not in _DIRS:
                raise AssetError("unsupported_model_face_direction")
            face = _dict(settings)
            face_axis = next(k for k, v in enumerate(_DIRS[direction]) if v)
            if any(lo[k] == hi[k] for k in range(3) if k != face_axis):
                # Vanishing side of a flat plane. Its non-degenerate face still emits.
                continue
            vertices = tuple(tuple((lo[k], hi[k])[bit] for k, bit in enumerate(vertex))
                             for vertex in _VERTICES[direction])
            if rotate is not None:
                vertices = tuple(rotate(v) for v in vertices)
            vertices = tuple(_state_point(v, xi, yi) for v in vertices)
            u0, v0, u1, v1 = (_vec(face["uv"], 4, 16) if "uv" in face
                              else _default_uv(direction, lo, hi))
            raw = ((u0, v0), (u0, v1), (u1, v1), (u1, v0))
            quarter = _degrees(face.get("rotation", 0)) // 90
            uv = tuple(raw[(i + quarter) % 4] for i in range(4))
            if lock and (xi or yi):
                if rotate is not None:
                    self.issues.add("approximate_uvlock_with_element_rotation")
                uv = _uv_lock(uv, direction, xi, yi)
            cull = face.get("cullface")
            if cull is not None:
                if not isinstance(cull, str) or cull not in _DIRS:
                    raise AssetError("invalid_cullface")
                cull = _state_dir(cull, xi, yi)
            tint = face.get("tintindex")
            texture, translucent = self._texture(face.get("texture"), aliases)
            yield Face(vertices, tuple((u, 1 - v) for u, v in uv),
                       texture, cull, type(tint) is int and tint >= 0, translucent)

    def _choices(self, state, props):
        if ("definition_type" in state or "neoforge:definition_type" in state
                or ("variants" in state and "multipart" in state)):
            raise AssetError("unsupported_blockstate_definition")
        if "variants" in state:
            options = _dict(state["variants"])
            if len(options) > 4096:
                raise AssetError("invalid_variant_count")
            matches = [(key.count("="), key, value) for key, value in options.items()
                       if _variant_matches(key, props)]
            if not matches:
                raise AssetError("no_matching_variant")
            matches.sort(key=lambda hit: hit[:2])
            if len(matches) > 1 and matches[-1][0] == matches[-2][0]:
                self.issues.add("ambiguous_variants")
            value = matches[-1][2]
            yield value, "variant"
            return
        if "multipart" in state:
            parts = state["multipart"]
            if not isinstance(parts, list) or len(parts) > MAX_PARTS:
                raise AssetError("invalid_multipart_count")
            for i, part in enumerate(parts):
                part = _dict(part)
                if "when" not in part or _condition(part["when"], props, self.issues):
                    yield part.get("apply"), str(i)
            return
        raise AssetError("unsupported_blockstate_definition")

    def _selections(self, resource, props):
        key = (resource, tuple(sorted(props.items())))
        found = self._selection.get(key, _ABSENT)
        if found is not _ABSENT:
            self._selection.move_to_end(key)
            return found
        state = self._json_entry(_path(resource, "blockstates", "json"))
        if state is None:
            self.issues.add("missing_blockstate")
            choices = None
        else:
            choices = tuple(self._choices(state, props))
        # Count choices as well as keys: multipart definitions can be large.
        weight = 1 + (0 if choices is None else len(choices))
        while self._selection and (len(self._selection) >= 1024
                                   or self._choice_weight + weight > 8192):
            _, (n, _) = self._selection.popitem(last=False)
            self._choice_weight -= n
        found = (weight, choices)
        self._selection[key] = found
        self._choice_weight += weight
        return found

    def _fallback(self, resource):
        ns, block = resource.split(":")
        liquid = resource in _FLUIDS
        block = {"water": "water_still", "lava": "lava_still",
                 "bubble_column": "water_still"}.get(block, block) if liquid else block
        texture = f"{ns}:block/{block}"
        exists = self._texture_state.get(texture)
        if texture not in self._texture_state:
            exists = self.texture_bytes(texture) is not None
            if len(self._texture_state) >= 2048:
                self._texture_state.popitem(last=False)
            self._texture_state[texture] = exists
        else:
            self._texture_state.move_to_end(texture)
        return [Face(v, ((0, 1), (0, 0), (1, 0), (1, 1)),
                     texture if exists else None, d,
                     resource in {"minecraft:water", "minecraft:bubble_column"}, liquid)
                for d, v in _VERTICES.items()]

    def model_faces(self, block_id: str, props: dict[str, str],
                    seed_pos: tuple[int, int, int], builtin=None, choose=_weighted) -> list[Face]:
        """Resolve local cuboid faces or a clearly reported debug cube."""
        try:
            resource = _rid(block_id)
        except AssetError as exc:
            self.issues.add(str(exc))
            return self._fallback("geonexis:unsupported")
        if resource in _INVISIBLE:
            return []
        if resource in _FLUIDS:
            self.issues.add("unsupported_fluid_height_flow")
            self.issues.add("debug_cube_fallback")
            return self._fallback(resource)
        props = {**_vanilla_defaults(self.vanilla_version, resource), **props}
        if props.get("waterlogged") == "true":
            self.issues.add("unsupported_waterlogged_fluid_overlay")
        try:
            _, choices = self._selections(resource, props)
            if choices is None:
                ns, name = resource.split(":")
                return list(self._bake(f"{ns}:block/{name}", 0, 0, False))
            output = []
            for value, salt in choices:
                part = choose(value, seed_pos, f"{resource}:{salt}")
                if _UNSUPPORTED_MODEL_KEYS.intersection(part) or "type" in part:
                    raise AssetError("unsupported_blockstate_model")
                lock = part.get("uvlock", False)
                if type(lock) is not bool:
                    raise AssetError("invalid_uvlock")
                faces = self._bake(_rid(part.get("model")), _degrees(part.get("x", 0)),
                                   _degrees(part.get("y", 0)), lock)
                if len(output) + len(faces) > MAX_FACES:
                    raise AssetError("block_face_limit")
                output.extend(faces)
            return output
        except AssetError as exc:
            if (str(exc) == "unsupported_model_without_elements" and isinstance(builtin, list)
                    and 1 <= len(builtin) <= 11):
                return [face for element in builtin
                        for face in self._element(_dict(element), {}, 0, _degrees(element.get('yaw', 0)), False)]
            self.issues.add(str(exc))
            self.issues.add("debug_cube_fallback")
            return self._fallback(resource)
