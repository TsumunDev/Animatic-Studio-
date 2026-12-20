"""A closed synthetic dimension with saved anchors on either side of zero."""
import argparse
from pathlib import Path
import struct
import zlib
from generate_demo import create_dimension, create_world, nlist, nstring, tag


def entity(kind, pos, yaw=0, pitch=0, extra=b""):
    return (tag(9, "Pos", nlist(6, [struct.pack(">d", v) for v in pos]))
            + tag(9, "Rotation", nlist(5, [struct.pack(">f", v) for v in (yaw, pitch)]))
            + tag(8, "CustomName", nstring("PRIVATE_TEST_LABEL"))
            + extra + tag(8, "id", nstring("minecraft:" + kind)) + b"\0")


def stack(name):
    return tag(8, "id", nstring("minecraft:" + name)) + b"\0"


def chunk(cx, cz, _):
    entries = []
    if (cx, cz) == (-1, -1):
        gear = tag(10, "head", stack("iron_helmet")) + tag(10, "mainhand", stack("stick")) + b"\0"
        arm = tag(9, "LeftArm", nlist(5, [struct.pack(">f", v) for v in (15, -20.5, 85)]))
        pose = tag(10, "Pose", arm + b"\0")
        entries = [
            entity("armor_stand", (-1.25, 1.5, -0.5), 90, 0, tag(10, "equipment", gear) + pose),
            entity("painting", (-1, 1, -1), extra=tag(8, "variant", nstring("minecraft:kebab"))),
            entity("item_frame", (-2.001, 1, -1)),
            entity("item_frame", (-1, 2, -1)),
        ]
    if (cx, cz) == (0, 0):
        entries = [
            entity("item_frame", (1.75, 1, 2.5), 0, 30,
                   tag(10, "Item", stack("apple")) + tag(1, "ItemRotation", b"\x03")),
            entity("block_display", (1, 1, 1), extra=tag(10, "block_state",
                   tag(8, "Name", nstring("minecraft:stone")) + b"\0")),
            entity("armor_stand", (0, 10, 0), extra=tag(9, "ArmorItems", nlist(10, [
                b"\0", b"\0", b"\0", stack("golden_helmet")]))),
            entity("item", (0, 1, 0), extra=tag(10, "item", stack("stick"))),
            entity("text_display", (0, 1, 0), extra=tag(8, "text", nstring("PRIVATE_TEST_TEXT"))),
            entity("zombie", (0, 1, 0)),
        ]
    payload = (tag(11, "Position", struct.pack(">iii", 2, cx, cz))
               + tag(9, "Entities", nlist(10, entries)) + b"\0")
    data = zlib.compress(tag(10, "", payload))
    return struct.pack(">I", len(data)+1) + b"\x02" + data


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("world", type=Path)
    root = cli.parse_args().world
    root.mkdir(parents=True, exist_ok=False)
    create_world(root, 1)
    create_dimension(root/"dimensions/minecraft/overworld/entities", 1, 0, chunk)
    for name, shift in (("abyss", -8), ("sky", 24)):
        create_dimension(root/"dimensions/geonexis"/name/"region", 1, shift)
