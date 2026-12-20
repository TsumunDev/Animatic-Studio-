"""Four chunks with cutout, glass, partial faces and two winding cave probes."""
from pathlib import Path
import sys

from generate_water import create_dimension, encode_chunk, state


def chunk(cx, cz, shift):
    palette = [state("air"), state("stone"), state("glass"), state("red_stained_glass"),
               state("oak_leaves", distance="2", persistent="true", waterlogged="false"),
               state("oak_slab", type="bottom", waterlogged="false"), state("water", level="0")]
    cells = bytearray(4096)

    def put(x, y, z, item):
        if (x // 16, z // 16) == (cx, cz):
            cells[y*256 + (z % 16)*16 + x % 16] = item

    for z, left, right in [(1, 2, 2), (3, 2, 3), (5, 4, 4), (7, 1, 5),
                           (9, 1, 2), (11, 6, 6), (13, 1, 1)]:
        put(-1, 3, z, left)
        put(0, 3, z, right)
    put(-1, 4, 7, 5)
    for x in range(-5, 5):
        for z in range(-10, -1):
            for y in range(1, 4):
                put(x, y, z, 1)
    for z in [-4, -8]:
        for x in range(-3, 3):
            put(x, 2, z, 0)
    # Only the second tunnel turns north and reaches the outside.
    for x in range(2, 5):
        put(x, 2, -9, 0)
    return encode_chunk(cx, cz, shift, palette, cells)


if __name__ == "__main__":
    create_dimension(Path(sys.argv[1]) / "region", 1, 0, chunk)
