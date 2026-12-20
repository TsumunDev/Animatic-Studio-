#!/usr/bin/env python3
"""Generate a small synthetic Java Anvil world for Geonexis (no Minecraft assets)."""
import argparse
import struct
import zlib
from pathlib import Path

SECTOR = 4096
NAMES = ("minecraft:air", "minecraft:stone", "minecraft:dirt", "minecraft:grass_block",
         "minecraft:glass", "minecraft:oak_planks")


def nstring(value):
    encoded = value.encode("ascii")
    return struct.pack(">H", len(encoded)) + encoded


def tag(kind, name, payload):
    return bytes([kind]) + nstring(name) + payload


def nlist(kind, values):
    return bytes([kind]) + struct.pack(">i", len(values)) + b"".join(values)


def section(cx, cz, sy, shift=0):
    indices = []
    for y in range(16):
        for z in range(16):
            for x in range(16):
                xx, yy, zz = cx * 16 + x, sy * 16 + y, cz * 16 + z
                height = 3 + ((xx // 8 + zz // 16) % 4)
                material = 1 if yy < height - 2 else 2 if yy < height else 3 if yy == height else 0
                if yy < 1 and -3 <= xx <= 2 and zz == -2:
                    material = 0  # an opening across the negative/positive X seam
                if (-2 <= xx <= 2 and -3 <= zz <= 1 and yy == 9):
                    material = 5
                if (xx == 2 and -3 <= zz <= 1 and yy == 10):
                    material = 4
                indices.append(material)
    words = [sum(indices[i + j] << (j * 4) for j in range(16))
             for i in range(0, len(indices), 16)]
    data = struct.pack(">i", len(words)) + b"".join(struct.pack(">Q", v) for v in words)
    palette = nlist(10, [tag(8, "Name", nstring(name)) + b"\0" for name in NAMES])
    block_states = tag(9, "palette", palette) + tag(12, "data", data) + b"\0"
    return tag(1, "Y", struct.pack(">b", sy + shift)) + tag(10, "block_states", block_states) + b"\0"


def chunk(cx, cz, shift=0):
    payload = (tag(3, "DataVersion", struct.pack(">i", 3953))
               + tag(3, "xPos", struct.pack(">i", cx)) + tag(3, "zPos", struct.pack(">i", cz))
               + tag(9, "sections", nlist(10, [section(cx, cz, sy, shift) for sy in (-1, 0)]))
               + b"\0")
    encoded = zlib.compress(tag(10, "", payload))
    return struct.pack(">I", len(encoded) + 1) + b"\x02" + encoded


def create_world(path, radius):
    create_dimension(path / "dimensions" / "minecraft" / "overworld" / "region", radius, 0)


def create_dimension(folder, radius, shift, make_chunk=chunk):
    folder.mkdir(parents=True, exist_ok=True)
    by_region = {}
    for cz in range(-radius, radius):
        for cx in range(-radius, radius):
            by_region.setdefault((cx // 32, cz // 32), []).append((cx, cz))
    outputs = [folder / f"r.{rx}.{rz}.mca" for rx, rz in by_region]
    if any(p.exists() for p in outputs):
        raise SystemExit("refusing to overwrite an existing region")
    for ((rx, rz), coords), output in zip(by_region.items(), outputs):
        header = bytearray(SECTOR * 2)
        sector = 2
        with output.open("xb") as file:
            file.write(header)
            for cx, cz in coords:
                blob = make_chunk(cx, cz, shift)
                sectors = (len(blob) + SECTOR - 1) // SECTOR
                slot = cx % 32 + 32 * (cz % 32)
                struct.pack_into(">I", header, slot * 4, (sector << 8) | sectors)
                file.write(blob.ljust(sectors * SECTOR, b"\0"))
                sector += sectors
            file.seek(0)
            file.write(header)
    print(f"{len(by_region)} region files, {4 * radius * radius} chunks: -{radius} to {radius-1}")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("world", type=Path)
    cli.add_argument("--radius", type=int, default=1, choices=range(1, 17), metavar="N")
    cli.add_argument("--map-dimensions", action="store_true",
                     help="Add four-chunk test dimensions 128 blocks below and 384 above the demo")
    args = cli.parse_args()
    create_world(args.world, args.radius)
    if args.map_dimensions:
        for name, shift in (("abyss", -8), ("sky", 24)):
            create_dimension(args.world / "dimensions" / "geonexis" / name / "region", 1, shift)
