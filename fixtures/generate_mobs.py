"""Four chunks with 22 saved creatures, youth, coat and equipment cases."""
import argparse
from pathlib import Path
import struct
from generate_gallery import create_dimension, encode, entity, nlist, nstring, stack, tag, terrain


def herd():
    for index, kind in enumerate(("cow", "pig", "chicken", "sheep")):
        x = (-4.65, -1.5, 1.4, 4.5)[index]
        for j, variant in enumerate(("cold", "warm", "temperate", "temperate")):
            extra = tag(3, "Age", struct.pack(">i", -100 if j == 3 else 0))
            if kind == "sheep":
                extra += tag(1, "Color", bytes(((14, 3, 0, 0)[j],))) + tag(1, "Sheared", bytes((j == 0,)))
            else:
                extra += tag(8, "variant", nstring("minecraft:" + variant))
            yield kind, (x+(-.46, .45, -.46, .52)[j], 1, (-.83, .96, 2.72, 4.12)[j]), (-24, 21, -16, 14)[j], extra
    iron = tag(10, "head", stack("iron_helmet")) + tag(10, "mainhand", stack("iron_sword"))
    yield "zombie", (-4.8, 2, -3), 20, tag(10, "equipment", iron+b"\0")
    yield "zombie", (-3.45, 2, -3), 16, tag(1, "IsBaby", b"\1")
    yield "skeleton", (-1.9, 2, -3), -18, tag(10, "equipment", tag(10, "mainhand", stack("bow"))+b"\0")
    yield "creeper", (0, 2, -3), 18, b""
    yield "enderman", (2, 2, -3), -16, b""
    yield "spider", (4.6, 2, -3), 14, b""


def chunk(cx, cz, _):
    values = [entity(kind, pos, yaw, 0, extra) for kind, pos, yaw, extra in herd()
              if (pos[0]//16, pos[2]//16) == (cx, cz)]
    return encode(tag(11, "Position", struct.pack(">iii", 2, cx, cz)) + tag(9, "Entities", nlist(10, values)))


def stage(x, y, z):
    if -7 <= x < 7 and -5 <= z < 5 and y <= int(z < -1):
        if z < -1:
            return "deepslate_bricks" if y else "polished_deepslate"
        return "moss_block" if x not in (-7, 6) else "spruce_planks"
    return "air"


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("world", type=Path)
    root = cli.parse_args().world
    root.mkdir(parents=True, exist_ok=False)
    create_dimension(root/"region", 1, False, lambda x, z, flag: terrain(x, z, flag, stage))
    create_dimension(root/"entities", 1, False, chunk)
