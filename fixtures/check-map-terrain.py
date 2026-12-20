#!/usr/bin/env python3
"""Independent end-to-end check of Geonexis' zoomed-out terrain tile data.

Usage: python fixtures/check-map-terrain.py path/to/geonexis[.exe] [--repeats 3]
The generated Java Anvil world is synthetic and disposable. Nothing is written
to an existing save. Timings cover one CLI process per request, including JSON
and OS start-up. The page cache is NOT flushed: first-call != cold disk timing.
This does not benchmark the GUI, Blender or MiEx.
"""
import argparse
import contextlib
import hashlib
import json
import platform
import statistics
import struct
import subprocess
import sys
import tempfile
import time
import zlib
from collections import defaultdict
from pathlib import Path


BLOCK_KIND = {
    "minecraft:water": "water", "minecraft:stone": "stone",
    "minecraft:grass_block": "grass", "minecraft:oak_leaves": "leaves",
    "minecraft:snow_block": "snow", "minecraft:air": None,
}
TILE_SIDE = 16


def nstr(value):
    encoded = value.encode("ascii")
    return struct.pack(">H", len(encoded)) + encoded


def tag(kind, name, data):
    return bytes([kind]) + nstr(name) + data


def nlist(kind, elements):
    return bytes([kind]) + struct.pack(">i", len(elements)) + b"".join(elements)


def chunk_record(x, z, block, section_y):
    palette = tag(9, "palette", nlist(10, [tag(8, "Name", nstr(block)) + b"\0"]))
    section = (tag(1, "Y", struct.pack(">b", section_y))
               + tag(10, "block_states", palette + b"\0") + b"\0")
    payload = (tag(3, "DataVersion", struct.pack(">i", 3953))
               + tag(3, "xPos", struct.pack(">i", x))
               + tag(3, "zPos", struct.pack(">i", z))
               + tag(9, "sections", nlist(10, [section])) + b"\0")
    body = b"\x02" + zlib.compress(tag(10, "", payload))
    return struct.pack(">I", len(body)) + body


def make_folder(region, pattern):
    region.mkdir(parents=True)
    records = defaultdict(list)
    for (x, z), (block, y) in sorted(pattern.items()):
        records[x // 32, z // 32].append((x, z, chunk_record(x, z, block, y)))
    for (rx, rz), rows in records.items():
        table = bytearray(8192)
        with (region / f"r.{rx}.{rz}.mca").open("xb") as f:
            f.write(table)
            for x, z, data in rows:
                off = f.tell() // 4096
                count = (len(data) + 4095) // 4096
                slot = (z % 32) * 32 + x % 32
                struct.pack_into(">I", table, slot * 4, off * 256 + count)
                f.write(data.ljust(count * 4096, b"\0"))
            f.seek(0)
            f.write(table)


def fixture_files(world):
    # 40x40 pregenerated square crossing four regions; four distinct zones. Partition
    # at even coordinates so all chunks within each level-1 texel agree.
    terrain = {
        (x, z): (("minecraft:water", -2) if z < 6 else
                 ("minecraft:grass_block", 1) if x < 12 else
                 ("minecraft:stone", 5) if z < 24 else ("minecraft:oak_leaves", 3))
        for x in range(40) for z in range(40)
    }
    # Isolated entries deliberately NOT at the default center of each coarse cell.
    terrain.update({(-64, -64): ("minecraft:snow_block", 8),
                    (-33, -1): ("minecraft:water", -3),
                    (-1, -33): ("minecraft:stone", 4),
                    (-25, -13): ("minecraft:air", 10),
                    (2057, -4081): ("minecraft:oak_leaves", 7)})
    other = {(-33, -1): ("minecraft:snow_block", 1)}
    overworld = world / "dimensions" / "minecraft" / "overworld" / "region"
    end = world / "dimensions" / "minecraft" / "the_end" / "region"
    make_folder(overworld, terrain)
    make_folder(end, other)
    return overworld, terrain, end, other


def snapshot(world):
    return {f.relative_to(world).as_posix(): hashlib.sha256(f.read_bytes()).hexdigest()
            for f in world.rglob("*") if f.is_file()}


def oracle(data, tx, tz, lod):
    stride = 1 << lod
    cx0, cz0 = tx * TILE_SIDE * stride, tz * TILE_SIDE * stride
    cells = [[None] * TILE_SIDE for _ in range(TILE_SIDE)]
    for (cx, cz), (block, sy) in data.items():
        x, z = (cx - cx0) // stride, (cz - cz0) // stride
        if not (0 <= x < TILE_SIDE and 0 <= z < TILE_SIDE):
            continue
        kind = BLOCK_KIND[block]
        if kind is not None:
            value = [sy * 16 + 15, kind]
            if cells[z][x] not in (None, value):
                raise ValueError(f"fixture ambiguity at {x},{z}: one coarse cell has two materials")
            cells[z][x] = value
    return cells


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def get_tile(exe, region, tx, tz, lod, expected, timeout):
    args = [str(exe), "map-tile", str(region), str(tx), str(tz), str(lod)]
    start = time.perf_counter()
    proc = subprocess.run(args, capture_output=True, timeout=timeout)
    if proc.returncode:
        raise ValueError(f"map-tile {tx} {tz} {lod}: {proc.stderr.decode('utf-8', 'replace')}")
    result = json.loads(proc.stdout)
    elapsed_ms = (time.perf_counter() - start) * 1000
    stride = 1 << lod
    meta = {"tile_x": tx, "tile_z": tz, "level": lod, "step_chunks": stride,
            "min_cx": tx * TILE_SIDE * stride, "min_cz": tz * TILE_SIDE * stride}
    for key, value in meta.items():
        require(result.get(key) == value, f"incorrect tile metadata for {key}: {result.get(key)} != {value}")
    actual = result.get("cells")
    require(isinstance(actual, list) and len(actual) == TILE_SIDE, "incorrect tile height")
    for iz, (got, want) in enumerate(zip(actual, expected)):
        require(isinstance(got, list) and len(got) == TILE_SIDE, "incorrect tile width")
        for ix, (real, reference) in enumerate(zip(got, want)):
            require(real == reference,
                    f"tile ({tx},{tz}) level {lod}, cell X={ix}, Z={iz}: {real} != {reference}")
    return elapsed_ms


def check(exe, repeats, timeout, keep):
    if keep is None:
        context = tempfile.TemporaryDirectory(prefix="geonexis-terrain-")
    else:
        # Never populate an existing directory (including an actual saved world).
        keep = keep.resolve()
        keep.mkdir(exist_ok=False)
        context = contextlib.nullcontext(keep)
    with context as tmp:
        world = Path(tmp) / "Monde test"
        region, terrain, end_region, end = fixture_files(world)
        before = snapshot(world)
        cases = [
            ("dense_partial_l0", region, terrain, 0, 0, 0),
            ("dense_full_tile_l1", region, terrain, 0, 0, 1),
            ("dense_adjacent_region_l1", region, terrain, 1, 0, 1),
            ("negative_sparse_l2", region, terrain, -1, -1, 2),
            ("far_island_l6", region, terrain, 2, -4, 6),
            ("hole_l0", region, terrain, 3, 5, 0),
            ("alternate_dimension_l2", end_region, end, -1, -1, 2),
        ]
        rows = []
        for label, region_dir, chunks, tx, tz, lod in cases:
            expected = oracle(chunks, tx, tz, lod)
            timings = [get_tile(exe, region_dir, tx, tz, lod, expected, timeout)
                       for _ in range(1 + repeats)]
            rows.append({"case": label, "tile": [tx, tz, lod],
                         "nonempty_texels": sum(v is not None for row in expected for v in row),
                         "first_process_ms": round(timings[0], 3),
                         "repeat_median_ms": round(statistics.median(timings[1:]), 3)})
        require(snapshot(world) == before, "terrain requests changed the world files")
        return {"ok": True, "platform": platform.platform(),
                "sha256_executable": hashlib.sha256(exe.read_bytes()).hexdigest(),
                "input": {"chunks": len(terrain) + len(end), "regions": len(before),
                          "bytes": sum((world / name).stat().st_size for name in before),
                          "unchanged": True},
                "repeats_after_first": repeats, "cases": rows,
                "timing_scope": "fresh CLI process and JSON parse, OS cache uncontrolled; not UI, MiEx or a disk-cold comparison"}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("geonexis", type=Path)
    parser.add_argument("--repeats", type=int, default=3, choices=range(1, 11), metavar="1..10")
    parser.add_argument("--timeout", type=float, default=30)
    parser.add_argument("--keep-fixture", type=Path, help="optionally retain synthetic regions in a NEW directory for GUI checks")
    args = parser.parse_args()
    require(0 < args.timeout <= 300, "timeout must be in (0, 300]")
    print(json.dumps(check(args.geonexis.resolve(strict=True), args.repeats, args.timeout, args.keep_fixture),
                     indent=2, ensure_ascii=False))


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.SubprocessError) as exc:
        sys.exit(f"Geonexis terrain QA: {exc}")
