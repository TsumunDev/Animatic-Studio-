"""Synthetic two-region model seam. Generate private screenshots, never copy a world or client."""
from contextlib import ExitStack
from hashlib import sha256
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import zlib

from mcp_contract import start_project


def string(value):
    return struct.pack(">H", len(value)) + value.encode("ascii")


def chunk(cx):
    def tag(kind, name):
        return bytes([kind]) + string(name)

    data = tag(10, "")
    for name, value in (("xPos", cx), ("zPos", 0), ("DataVersion", 3953)):
        data += tag(3, name) + struct.pack(">i", value)
    data += tag(9, "sections") + struct.pack(">Bi", 10, 1)
    data += tag(1, "Y") + bytes(1) + tag(10, "block_states")
    palette = [("air", ""), ("stone", ""), ("oak_slab", "bottom"),
               ("oak_slab", "top"), ("oak_slab", "double"), ("gold_block", ""),
               ("oak_stairs", "straight"), ("oak_stairs", "inner_left"),
               ("oak_stairs", "outer_right"), ("oak_stairs", "inverted"),
               ("oak_door", "open_lower"), ("oak_door", "open_upper"),
               ("oak_door", "closed_lower"), ("oak_door", "closed_upper"),
               ("oak_trapdoor", "bottom"), ("oak_trapdoor", "top"), ("oak_trapdoor", "open")]
    data += tag(9, "palette") + struct.pack(">Bi", 10, len(palette))
    for block, kind in palette:
        data += tag(8, "Name") + string("minecraft:" + block)
        if kind:
            data += tag(10, "Properties")
            if block == "oak_stairs":
                data += tag(8, "facing") + string("south")
                data += tag(8, "half") + string("top" if kind == "inverted" else "bottom")
                data += tag(8, "shape") + string("straight" if kind == "inverted" else kind)
            elif block == "oak_door":
                opened, half = kind.split("_")
                data += tag(8, "facing") + string("north")
                data += tag(8, "half") + string(half)
                data += tag(8, "hinge") + string("left" if opened == "open" else "right")
                data += tag(8, "open") + string("true" if opened == "open" else "false")
                data += tag(8, "powered") + string("false")
            elif block == "oak_trapdoor":
                data += tag(8, "facing") + string("west")
                data += tag(8, "half") + string("top" if kind == "top" else "bottom")
                data += tag(8, "open") + string("true" if kind == "open" else "false")
                data += tag(8, "powered") + string("false")
            else:
                data += tag(8, "type") + string(kind)
            if block != "oak_door":
                data += tag(8, "waterlogged") + string("false")
            data += bytes(1)
        data += bytes(1)

    def state(x, y, z):
        x += cx * 16
        if not -6 <= x <= 5 or not 1 <= z <= 12:
            return 0
        if y == 0:
            return 1
        if y == 1 and z == 3 and -3 <= x <= 2:
            return [7, 6, 6, 6, 8, 9][x+3]
        if y == 1 and 4 <= z <= 6:
            return [2, 4, 3, 2, 2, 4][(x+6)//2]
        if y == 1 and z == 7:
            return {-3: 14, 1: 15, 2: 16}.get(x, 0)
        if z == 8 and -5 <= x <= 4:
            if x in (-1, 0) and y in (1, 2):
                return (10 if x == -1 else 12) + y - 1
            if x in (-5, 4) and y in (1, 2, 3):
                return 4
            if y == 3:
                return 3
            if y == 1:
                return 2
        if z == 10 and abs(x) <= 1 and y in (1, 2):
            return 5
        return 0
    bits = max(4, (len(palette)-1).bit_length())
    slots = 64 // bits
    states = [state(x, y, z) for y in range(16) for z in range(16) for x in range(16)]
    data += tag(12, "data") + struct.pack(">i", (len(states) + slots - 1) // slots)
    for i in range(0, len(states), slots):
        data += struct.pack(">Q", sum(value << (n * bits) for n, value in enumerate(states[i:i+slots])))
    payload = zlib.compress(data + bytes(3))
    region = bytearray(3 * 4096)
    struct.pack_into(">I", region, (cx % 32) * 4, 513)
    struct.pack_into(">IB", region, 8192, len(payload) + 1, 2)
    region[8197:8197+len(payload)] = payload
    return region


def png():
    def block(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))
    pixels = b"".join(bytes(1) + (bytes([55, 190, 170]) if y < 8 else bytes([16, 95, 140])) * 16
                      for y in range(16))
    return (bytes.fromhex("89504e470d0a1a0a") + block(b"IHDR", struct.pack(">IIBBBBB", 16, 16, 8, 2, 0, 0, 0))
            + block(b"IDAT", zlib.compress(pixels)) + block(b"IEND", b""))


def check(exe, client, output):
    output.mkdir()
    world = output / "world"
    region = world / "region"
    region.mkdir(parents=True)
    for x in (-1, 0):
        (region / f"r.{x}.0.mca").write_bytes(chunk(x))
    pack = output / "pack"
    tiles = pack / "assets/minecraft/textures/block"
    tiles.mkdir(parents=True)
    for name in ("oak_planks", "oak_door_top", "oak_door_bottom", "oak_trapdoor"):
        (tiles / (name + ".png")).write_bytes(png())
    env = dict(os.environ, GEONEXIS_PROFILE=str(output / "profile"))
    for name in ("client", "overlay"):
        project = output / name
        project.mkdir()
        cmd = [exe, "--register", "--world", world, "--project", project, "--client", client]
        if name == "overlay":
            cmd.extend(["--pack", pack])
        registration = json.loads(subprocess.check_output(cmd, env=env))
        dim = registration["dimensions"][0]["id"]
        slate = dict(series="Relief", episode="01", scene="Dalles", shot="01", location="Frontière")
        with ExitStack() as stack:
            call = start_project(stack, exe, project, env, True)
            state = call("project_state")
            call("draft", revision=state["revision"], frame=dict(slate=slate, dimension=dim, preset=dict(
                bounds=[-1, 0, 0, 0], format="blend", visual="textured", compact=True, tile_side=2)))
        scope = dict(world=registration["world_id"], dimension=dim,
                     **{k: v for k, v in slate.items() if k != "shot"})
        key = sha256(json.dumps(scope, ensure_ascii=False, separators=(",", ":")).encode()).hexdigest()
        cameras = project / f"cameras-{key}.json"
        for revision, (suffix, eye, yaw, pitch) in enumerate((
            ("", [2.6, 3.8, -3.2], 15., 13.),
            ("-panels", [0.55, 2.45, 4.65], 9., 7.),
        ), 1):
            view = dict(eye=eye, yaw=yaw, pitch=pitch, fov=40., ortho=False, scale=16., aspect=16/9)
            with cameras.open("x" if revision == 1 else "w", encoding="utf8") as file:
                json.dump(dict(version=1, scope=scope, revision=revision, next_id=1,
                               selected=None, free=view, cameras=[]), file)
            shot = output / (name + suffix + ".png")
            subprocess.run([exe, "--project", project, "--stage"], env=dict(env, GX_STAGE_PNG=str(shot)),
                           check=True, timeout=60)
            assert shot.stat().st_size > 10000
            stored = json.loads(cameras.read_text(encoding="utf8"))
            assert stored["revision"] == revision and stored["free"]["eye"] == eye
        for x in (-1, 0):
            assert (region / f"r.{x}.0.mca").read_bytes() == chunk(x)
    for suffix in ("", "-panels"):
        assert (output / f"client{suffix}.png").read_bytes() != (output / f"overlay{suffix}.png").read_bytes()
    print("GX_SLAB_CAPTURES_READY", output)


if __name__ == "__main__":
    check(*(Path(arg).resolve() for arg in sys.argv[1:]))
