"""Generate representative surface colors for the Rust 2D Minecraft map.

Inputs are read-only: a local client JAR or assets root, optional resource
packs from low to high priority, and a JSON array of block IDs. Output is one
JSON object with RGB (sRGB bytes). Missing or unsupported entries are omitted.
Surface requests also resolve the water tints for the requested biomes.
The map adds depth and altitude shading separately.
"""

import argparse
import json
from pathlib import Path
import struct
import sys
import zipfile
import zlib

if __package__:
    from .assets import AssetError, AssetPack, _INVISIBLE, _rid, _vanilla_defaults, _weighted, biome_water_color
else:
    from assets import AssetError, AssetPack, _INVISIBLE, _rid, _vanilla_defaults, _weighted, biome_water_color

PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"
MAX_NAMES = 2048
MAX_NAMES_BYTES = 256 * 1024
MAX_TEXTURE_PIXELS = 1 << 20
MAX_TOTAL_PIXELS = 8 << 20
MAX_PNG_ROWS_BYTES = 9 << 20
MAX_COMPRESSED_PNG = 8 << 20
MAX_PNG_CHUNKS = 4096
_CHANNELS = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}
_DEPTHS = {0: (1, 2, 4, 8, 16), 2: (8, 16), 3: (1, 2, 4, 8), 4: (8, 16), 6: (8, 16)}


def _atlas_rect(meta, width, height):
    if not isinstance(meta, dict) or not isinstance(meta.get("animation"), dict):
        return 0, 0, width, height
    anim = meta["animation"]
    fw, fh = anim.get("width"), anim.get("height")
    if fw is None and fh is None:
        fw = fh = min(width, height)
    elif fw is None:
        fw = width
    elif fh is None:
        fh = height
    if (type(fw) is not int or type(fh) is not int or not (1 <= fw <= width and 1 <= fh <= height)
            or width % fw or height % fh):
        return 0, 0, width, height
    order = anim.get("frames")
    first = order[0] if isinstance(order, list) and order else 0
    frame = first.get("index") if isinstance(first, dict) else first
    nx, ny = width // fw, height // fh
    if type(frame) is not int or not 0 <= frame < nx * ny:
        frame = 0
    return (frame % nx) * fw, (frame // nx) * fh, fw, fh


def _paeth(left, above, upper_left):
    edge = left + above - upper_left
    ds = abs(edge - left), abs(edge - above), abs(edge - upper_left)
    return (left, above, upper_left)[ds.index(min(ds))]


def _undo_filter(row, old, method, bpp):
    if method == 0:
        return
    if method == 1:
        for i in range(bpp, len(row)):
            row[i] = (row[i] + row[i - bpp]) & 255
    elif method == 2:
        for i, v in enumerate(old):
            row[i] = (row[i] + v) & 255
    elif method == 3:
        for i, v in enumerate(old):
            left = row[i - bpp] if i >= bpp else 0
            row[i] = (row[i] + ((left + v) >> 1)) & 255
    elif method == 4:
        for i, v in enumerate(old):
            left, upper_left = (row[i - bpp], old[i - bpp]) if i >= bpp else (0, 0)
            row[i] = (row[i] + _paeth(left, v, upper_left)) & 255
    else:
        raise ValueError("invalid_png_filter")


def _header(blob):
    if len(blob) < 33 or not blob.startswith(PNG_SIGNATURE + b"\x00\x00\x00\x0dIHDR"):
        raise ValueError("invalid_png")
    width, height, depth, kind, compression, filtering, interlace = struct.unpack_from(">IIBBBBB", blob, 16)
    if (not 0 < width * height <= MAX_TEXTURE_PIXELS or depth not in _DEPTHS.get(kind, ())
            or compression or filtering or interlace):
        raise ValueError("unsupported_png_profile")
    channels = _CHANNELS[kind]
    bpp = max(1, (channels * depth + 7) // 8)
    row_bytes = (width * channels * depth + 7) // 8
    if (row_bytes + 1) * height > MAX_PNG_ROWS_BYTES:
        raise ValueError("png_row_budget")
    return width, height, depth, kind, bpp, row_bytes


def _png_chunks(blob):
    data = memoryview(blob)
    pos, count = len(PNG_SIGNATURE), 0
    while pos < len(data):
        if pos + 12 > len(data) or count >= MAX_PNG_CHUNKS:
            raise ValueError("invalid_png_chunks")
        length, tag = struct.unpack_from(">I4s", data, pos)
        end = pos + 8 + length
        if end + 4 > len(data):
            raise ValueError("truncated_png_chunk")
        body = data[pos + 8:end]
        crc = zlib.crc32(body, zlib.crc32(tag))
        if crc != struct.unpack_from(">I", data, end)[0]:
            raise ValueError("invalid_png_crc")
        yield tag, body
        pos = end + 4
        count += 1
        if tag == b"IEND":
            if length:
                raise ValueError("invalid_png_end")
            return
    raise ValueError("missing_png_end")


def _samples(row, x, depth, channels):
    if depth == 8:
        k = x * channels
        return row[k:k + channels]
    if depth == 16:
        return struct.unpack_from(">" + "H" * channels, row, x * channels * 2)
    bit = x * depth
    return ((row[bit // 8] >> (8 - depth - bit % 8)) & ((1 << depth) - 1),)


def representative_png(blob, metadata=None):
    """Mean of the chosen texture frame, weighted by per-pixel alpha."""
    width, height, depth, kind, bpp, row_bytes = _header(blob)
    compressed = bytearray()
    palette, transparency = (), b""
    for tag, body in _png_chunks(blob):
        if tag == b"PLTE":
            if not (0 < len(body) <= 768 and len(body) % 3 == 0):
                raise ValueError("invalid_png_palette")
            palette = tuple(tuple(body[i:i+3]) for i in range(0, len(body), 3))
        elif tag == b"tRNS":
            if len(body) > 256:
                raise ValueError("invalid_png_transparency")
            transparency = bytes(body)
        elif tag == b"IDAT":
            if len(compressed) + len(body) > MAX_COMPRESSED_PNG:
                raise ValueError("png_compressed_budget")
            compressed.extend(body)
        elif tag not in {b"IHDR", b"IEND"} and not tag[0] & 32:
            raise ValueError("unknown_critical_png_chunk")
    stride = row_bytes + 1
    expected = stride * height
    reader = zlib.decompressobj()
    raw = reader.decompress(compressed, expected + 1)
    if len(raw) != expected or not reader.eof or reader.unconsumed_tail or reader.unused_data:
        raise ValueError("invalid_png_inflated_size")
    if kind == 3 and not palette:
        raise ValueError("missing_png_palette")
    clear = None
    if kind in (0, 2) and transparency:
        if len(transparency) != _CHANNELS[kind] * 2:
            raise ValueError("invalid_png_transparency")
        clear = struct.unpack(">" + "H" * _CHANNELS[kind], transparency)
    x0, y0, fw, fh = _atlas_rect(metadata, width, height)
    old = bytes(row_bytes)
    totals = [0, 0, 0]
    weight = 0
    max_sample = (1 << depth) - 1
    channels = _CHANNELS[kind]
    for y in range(y0 + fh):
        start = y * stride
        cur = bytearray(raw[start+1:start+stride])
        _undo_filter(cur, old, raw[start], bpp)
        old = cur
        if y < y0:
            continue
        for x in range(x0, x0 + fw):
            channels_at_x = _samples(cur, x, depth, channels)
            if kind == 3:
                idx = channels_at_x[0]
                if idx >= len(palette):
                    raise ValueError("invalid_png_palette_sample")
                r, g, b = palette[idx]
                a = transparency[idx] if idx < len(transparency) else 255
            else:
                if kind in (0, 4):
                    r = g = b = channels_at_x[0]
                else:
                    r, g, b = channels_at_x[:3]
                if clear is not None and tuple(channels_at_x) == clear:
                    continue
                a = channels_at_x[-1] if kind in (4, 6) else max_sample
                if max_sample != 255:
                    r, g, b = ((v * 255 + max_sample // 2) // max_sample for v in (r, g, b))
            weight += a
            totals[0] += r * a
            totals[1] += g * a
            totals[2] += b * a
    return None if not weight else [(n + weight // 2) // weight for n in totals]


def _face_rank(face):
    a, b, _, d = face.verts
    u, v = tuple(y-x for x,y in zip(a,b)), tuple(y-x for x,y in zip(a,d))
    normal_up = u[2] * v[0] - u[0] * v[2]
    return normal_up, sum(p[1] for p in face.verts) * .25


def _surface_face(faces):
    textured = [f for f in faces if f.texture is not None]
    if not textured:
        return None
    tops = [(f, up, height) for f in textured for up, height in [_face_rank(f)] if up > 1e-8]
    if not tops:
        return textured[0]
    broad = max(up for _, up, _ in tops) * .30
    return max((it for it in tops if it[1] >= broad), key=lambda it: (it[2], it[1]))[0]


def _tint(rgb, resource):
    if resource in {"minecraft:water", "minecraft:bubble_column"}:
        neutral = (64, 122, 224)
    elif "leaves" in resource or "vine" in resource:
        neutral = (94, 168, 71)
    else:
        neutral = (128, 191, 75)
    return [(v * rgb[i] + 127) // 255 for i, v in enumerate(neutral)]


def _particle_texture(pack, resource):
    """Only use a particle sprite explicitly declared by the selected model."""
    props = _vanilla_defaults(pack.vanilla_version, resource)
    _, choices = pack._selections(resource, props)
    if choices is None:
        namespace, name = resource.split(":", 1)
        models = [f"{namespace}:block/{name}"]
    else:
        models = [_rid(_weighted(value, (0, 0, 0), f"{resource}:{salt}").get("model"))
                  for value, salt in choices]
    for model in models:
        aliases, _ = pack._model(model)
        if "particle" in aliases:
            texture, _ = pack._texture(aliases["particle"], aliases)
            if texture is not None:
                return texture
    return None


def palette(paths, names, biomes=None):
    output, decoded = {}, {}
    total_pixels = 0
    with AssetPack(paths) as pack:
        water = {}
        for biome in biomes or ():
            try:
                ns, name = _rid(biome).split(":")
                data = pack._json_entry(f"data/{ns}/worldgen/biome/{name}.json") or {}
                tint = biome_water_color(data.get("effects"))
                if tint is not None:
                    water[biome] = tint
            except (AssetError, OSError, ValueError, RecursionError, zipfile.BadZipFile):
                continue

        def color(texture):
            nonlocal total_pixels
            if texture is None:
                return None
            if texture not in decoded:
                decoded[texture] = None  # cache corrupt/unsupported textures too
                try:
                    ranks = []
                    blob = pack.texture_bytes(texture, ranks=ranks)
                    if blob is not None:
                        width, height, *_ = _header(blob)
                        count = width * height
                        if total_pixels + count <= MAX_TOTAL_PIXELS:
                            total_pixels += count
                            decoded[texture] = representative_png(blob, pack.texture_metadata(texture, ranks[0]))
                except (AssetError, OSError, ValueError, RecursionError, zipfile.BadZipFile, zlib.error):
                    pass
            return decoded[texture]

        for resource in names:
            if resource in _INVISIBLE:
                continue
            try:
                faces = pack.model_faces(resource, {}, (0, 0, 0))
                top = _surface_face(faces)
                rgb = color(top.texture) if top is not None else None
                if rgb is not None:
                    output[resource] = _tint(rgb, resource) if top.tint else rgb
                    continue
                # Preserve actual top-face data when available, then try
                # alternate explicit faces before a non-model approximation.
                seen = {top.texture} if top is not None else set()
                for face in faces:
                    if face.texture in seen:
                        continue
                    seen.add(face.texture)
                    if (rgb := color(face.texture)) is not None:
                        output[resource] = _tint(rgb, resource) if face.tint else rgb
                        break
                if resource in output:
                    continue
                namespace, name = _rid(resource).split(":", 1)
                # Same full block ID: never guess another block's texture.
                rgb = color(f"{namespace}:block/{name}")
                if rgb is None:
                    rgb = color(_particle_texture(pack, resource))
                if rgb is not None:
                    output[resource] = rgb
            except (AssetError, OSError, ValueError, RecursionError, zipfile.BadZipFile, zlib.error):
                # The renderer falls back to its generic swatch for this ID.
                continue
    return output if biomes is None else {"blocks": output, "water": water}


def load_names(path, surface=False):
    if not path.is_file():
        raise ValueError("Liste de blocs introuvable.")
    with path.open("rb") as f:
        blob = f.read(MAX_NAMES_BYTES + 1)
    if len(blob) > MAX_NAMES_BYTES:
        raise ValueError("Liste de blocs trop grande.")
    names = json.loads(blob.decode("utf-8-sig"))
    if surface:
        if not isinstance(names, dict) or set(names) != {"blocks", "biomes"}:
            raise ValueError("Liste de couleurs de surface invalide.")
        blocks, biomes = names["blocks"], names["biomes"]
        if not isinstance(blocks, list) or not isinstance(biomes, list) or len(blocks)+len(biomes) > 256:
            raise ValueError("Lot de couleurs de surface hors limite.")
        return tuple(list(dict.fromkeys(_rid(v) for v in group)) for group in (blocks, biomes))
    if not isinstance(names, list) or len(names) > MAX_NAMES:
        raise ValueError(f"Un tableau JSON de {MAX_NAMES} identifiants au maximum est requis.")
    return list(dict.fromkeys(_rid(name) for name in names))


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("assets", type=Path)
    p.add_argument("--pack", type=Path, action="append", default=[])
    p.add_argument("--names-file", type=Path, required=True)
    p.add_argument("--surface", action="store_true")
    args = p.parse_args(argv)
    try:
        names = load_names(args.names_file, args.surface)
        paths = [args.assets, *args.pack]
        colors = palette(paths, *names) if args.surface else palette(paths, names)
    except (AssetError, OSError, ValueError, RecursionError, zipfile.BadZipFile) as error:
        print(f"Palette Animatic Studio : {error}", file=sys.stderr)
        return 1
    print(json.dumps(colors, ensure_ascii=True, separators=(",", ":"), sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
