"""A nine-by-six workshop on four chunks for testing entity and plant animation."""
import argparse
from pathlib import Path
import struct
import zlib

from generate_demo import create_dimension, nlist, nstring, tag
from generate_entities import entity, stack


def vector(name, *values):
    return tag(9, name, nlist(5, [struct.pack(">f", v) for v in values]))


def gallery():
    def components(slot):
        if slot not in ("head", "chest", "legs"):
            return b""
        pattern = "spire" if slot == "legs" else "sentry"
        trim = tag(8, "material", nstring("minecraft:gold")) + tag(8, "pattern", nstring("minecraft:"+pattern))
        extras = tag(10, "minecraft:trim", trim+b"\0")
        if slot == "chest":
            extras += tag(3, "minecraft:dyed_color", struct.pack(">i", 0xAA2824))
        return tag(10, "components", extras+b"\0")
    gear = b"".join(tag(10, slot, components(slot)+stack(item)) for slot, item in (
        ("head", "diamond_helmet"), ("chest", "leather_chestplate"),
        ("legs", "iron_leggings"), ("feet", "golden_boots"),
        ("mainhand", "golden_sword"), ("offhand", "apple")))
    pose = vector("LeftArm", -20, 0, -18) + vector("RightArm", -12, 0, 15) + vector("Head", 5, 0, 0)
    yield "armor_stand", (-0.55, 1, 0.3), -14, (tag(10, "equipment", gear+b"\0")
          + tag(1, "ShowArms", b"\1") + tag(10, "Pose", pose+b"\0"))
    yield "painting", (-2.5, 2.45, -0.91), 0, tag(8, "variant", nstring("minecraft:kebab"))
    yield "item_frame", (0.5, 2.5, -0.91), 0, tag(10, "Item", stack("emerald")) + tag(1,"ItemRotation",b"\1")
    yield "glow_item_frame", (1.5, 2.5, -0.91), 0, tag(10, "Item", stack("diamond"))
    yield "item", (1.42, 1.99, 0.42), -20, tag(10, "Item", stack("gold_ingot"))
    block = tag(8,"Name",nstring("minecraft:oak_log")) + tag(10,"Properties",tag(8,"axis",nstring("x"))+b"\0")
    transform = vector("translation",0.15,0,0.12) + vector("scale",0.7,0.72,0.72)
    transform += vector("left_rotation",0,0,0,1)+vector("right_rotation",0,0,0,1)
    yield "block_display", (2.0,1,1.0), 0, tag(10,"block_state",block+b"\0")+tag(10,"transformation",transform+b"\0")
    yield "item_display", (-2.5,2.38,1.4), -15, tag(10,"item",stack("iron_pickaxe"))+vector(
        "transformation",0.8,0,0,0, 0,0.8,0,0.06, 0,0,0.8,0, 0,0,0,1)
    yield "text_display", (2.52,2.4,-0.91), 0, tag(8,"text",nstring("PRIVATE_TEST_TEXT"))


def encode(body):
    data = zlib.compress(tag(10, "", body+b"\0"))
    return struct.pack(">I", len(data)+1) + b"\x02" + data


def collection():
    slots = (("head", "helmet"), ("chest", "chestplate"), ("legs", "leggings"), ("feet", "boots"))
    for i, material in enumerate(("", "leather", "chainmail", "copper", "iron", "golden", "diamond", "netherite")):
        gear = b"".join(tag(10, slot, stack(material+"_"+part)) for slot, part in slots if material)
        yield "armor_stand", (-2.5+2*(i%4), 5 if i<4 else 1, 0.4), -12, (
            tag(10, "equipment", gear+b"\0") + tag(1, "show_arms", b"\1"))


def actors(cx, cz, lineup):
    values = [entity(kind, pos, yaw, 0, extra) for kind, pos, yaw, extra in (collection() if lineup else gallery())
              if (pos[0]//16, pos[2]//16) == (cx,cz)]
    return encode(tag(11, "Position", struct.pack(">iii",2,cx,cz)) + tag(9,"Entities",nlist(10,values)))


def block(x,y,z):
    if not -4 <= x <= 4 or not -2 <= z <= 3:
        return "air"
    if y == 0:
        if (x,z) in {(-3,2),(2,2),(3,1)}:
            return "moss_block"
        return "polished_deepslate" if x in (-4,4) or z in (-2,3) else "spruce_planks"
    if z == -2 and y <= 3:
        return "stripped_spruce_log" if x in (-4,-1,3,4) else "dark_oak_planks"
    if y == 1:
        return {(-3,1):"polished_andesite", (1,0):"polished_andesite",
                (-3,2):"fern",(2,2):"poppy",(3,1):"fern"}.get((x,z),"air")
    return "air"


def terrain(cx,cz,lineup, cell=block):
    palette = {}
    cells = []
    for y in range(16):
        for z in range(16):
            for x in range(16):
                wx, wz = cx*16+x, cz*16+z
                if lineup:
                    name = "air"
                    if -4 <= wx <= 4 and -2 <= wz <= 1:
                        if y in (0,4):
                            name = "spruce_planks"
                        elif wz == -2 and y < 8:
                            name = "dark_oak_planks"
                else:
                    name = cell(wx,y,wz)
                cells.append(palette.setdefault(name,len(palette)))
    assert len(palette) <= 16
    names = [tag(8,"Name",nstring("minecraft:"+k))+b"\0" for k in palette]
    packed = b"".join(struct.pack(">Q",sum(cells[i+j] << (4*j) for j in range(16))) for i in range(0,4096,16))
    states = tag(9,"palette",nlist(10,names))+tag(12,"data",struct.pack(">i",256)+packed)
    section = tag(1,"Y",b"\0")+tag(10,"block_states",states+b"\0")+b"\0"
    return encode(tag(3,"DataVersion",struct.pack(">i",3953))+tag(3,"xPos",struct.pack(">i",cx))
                  +tag(3,"zPos",struct.pack(">i",cz))+tag(9,"sections",nlist(10,[section])))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("world", type=Path)
    cli.add_argument("--lineup", action="store_true", help="bare stand and seven full armor sets")
    args = cli.parse_args()
    root = args.world
    root.mkdir(parents=True, exist_ok=False)
    create_dimension(root/"region",1,args.lineup,terrain)
    create_dimension(root/"entities",1,args.lineup,actors)
