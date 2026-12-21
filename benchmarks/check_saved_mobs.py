"""Sample a closed dimension and reopen one diverse four-by-four chunk crop."""
import argparse
from collections import defaultdict
import json
import math
import os
from pathlib import Path
import tempfile
from check_saved_items import FLAGS, digest, run, sample

TYPES = "cow,pig,sheep,chicken,zombie,skeleton,creeper,spider,enderman"
CHECK = """
import bpy
scene = bpy.context.scene
group = (scene.collection.children.get("Animatic Studio Entities") or scene.collection.children["Geonexis Entities"])
rigs = [o for o in group.objects if o.type == "ARMATURE"]
assert not bpy.data.texts
assert len(rigs) == scene["geonexis_entity_models"] > 0
assert all(r.parent["gx_motion"] == "idle" for r in rigs)
assert len({r.animation_data.action for r in rigs}) == len(rigs)
for obj in group.objects:
    if obj.name.startswith("GX Skin |"):
        assert obj.modifiers[0].object == obj.parent
        for v in obj.data.vertices:
            g, = v.groups
            assert g.weight == 1 and obj.vertex_groups[g.group].name in obj.parent.pose.bones
def poses(frame):
    scene.frame_set(frame)
    return [tuple((r.pose.bones.get("head") or r.pose.bones["body"]).rotation_euler) for r in rigs]
start, peak, end = map(poses, (1, 13, 49))
assert start == end and all(a != b for a,b in zip(start, peak))
"""


def probe(dimension, limit, reopen):
    rows = sample(dimension, limit, TYPES)
    if not reopen or not rows:
        return
    groups = defaultdict(list)
    for row in rows:
        x, _, z = map(math.floor, row["pos"])
        groups[x//64, z//64].append(row)
    (cx, cz), selected = max(((key, group) for key, group in groups.items() if len(group) <= 128),
                              key=lambda pair: (len({r["id"] for r in pair[1]}), len(pair[1])))
    files = [dimension/folder/f"r.{cx//8}.{cz//8}.mca" for folder in ("region", "entities")]
    before = list(map(digest, files))
    with tempfile.TemporaryDirectory() as work:
        scene = Path(work)/"Sample.blend"
        blender = os.environ["BLENDER_BIN"]
        bridge = Path(os.environ["GX_PIPELINE"]).with_name("blender_compact.py")
        log = run(blender, *FLAGS, "--python", bridge, "--", dimension, scene,
                  4*cx, 4*cz, 4*cx+3, 4*cz+3, "--origin", 64*cx, 64, 64*cz,
                  "--assets", os.environ["GX_ASSETS"], "--geonexis", os.environ["GEONEXIS_BIN"],
                  "--entity-types", TYPES, "--entity-models", "--motion", "idle", "--timeline", 1, 49, 24)
        report = next(json.loads(l.split(b" ", 1)[1]) for l in log.splitlines()
                      if l.startswith(b"GEONEXIS_COMPACT "))
        assert report["moving_entities"] == report["entity_models"] == len(selected)
        run(blender, *FLAGS, scene, "--python-expr", CHECK)
        print("GX_REOPENED", len(selected), "rigs", len({r["id"] for r in selected}), "species",
              report["entity_fallbacks"], "fallbacks")
    assert before == list(map(digest, files))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("dimension", type=Path)
    cli.add_argument("--regions", type=int, default=10, choices=range(1, 33))
    cli.add_argument("--reopen", action="store_true")
    args = cli.parse_args()
    probe(args.dimension, args.regions, args.reopen)
