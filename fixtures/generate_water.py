"""Synthetic Java stairs and a sloping river on the X=0 chunk and biome seam."""
from pathlib import Path
import struct
import sys
import zlib

from generate_demo import create_dimension, nlist, nstring, tag


def state(block, **props):
    data = tag(8, "Name", nstring("minecraft:" + block))
    if props:
        fields = b"".join(tag(8, k, nstring(v)) for k, v in props.items())
        data += tag(10, "Properties", fields + b"\0")
    return data + b"\0"


def chunk(cx, cz, shift):
    palette = [state("air")]
    cells = bytearray(4096)

    def put(x, z, item):
        if (x // 16, z // 16) != (cx, cz):
            return
        cells[3*256 + (z % 16)*16 + x % 16] = len(palette)
        palette.append(item)

    for x, shape, half in [(-5, "straight", "bottom"), (-3, "inner_left", "bottom"),
                           (1, "outer_right", "bottom"), (3, "straight", "top")]:
        put(x, -3, state("oak_stairs", facing="east", shape=shape, half=half, waterlogged="true"))
    for x, level in enumerate([0, 0, 3, 5, 7], -2):
        put(x, 3, state("water", level=str(level)))
    return encode_chunk(cx, cz, shift, palette, cells)


def encode_chunk(cx, cz, shift, palette, cells):
    assert 0 < len(palette) <= 16 and max(cells) < len(palette)
    words = [sum(cells[i+j] << (j*4) for j in range(16)) for i in range(0, 4096, 16)]
    data = struct.pack(">i", len(words)) + b"".join(struct.pack(">Q", v) for v in words)
    states = tag(9, "palette", nlist(10, palette)) + tag(12, "data", data) + b"\0"
    biome = nstring("minecraft:river" if cx < 0 else "minecraft:swamp")
    biomes = tag(9, "palette", nlist(8, [biome])) + b"\0"
    section = tag(1, "Y", bytes([shift])) + tag(10, "block_states", states) + tag(10, "biomes", biomes) + b"\0"
    root = b"".join(tag(3, key, struct.pack(">i", value)) for key, value in
                    [("DataVersion", 3953), ("xPos", cx), ("zPos", cz)])
    encoded = zlib.compress(tag(10, "", root + tag(9, "sections", nlist(10, [section])) + b"\0"))
    return struct.pack(">I", len(encoded) + 1) + b"\x02" + encoded


if __name__ == "__main__":
    create_dimension(Path(sys.argv[1]) / "region", 1, 0, chunk)
