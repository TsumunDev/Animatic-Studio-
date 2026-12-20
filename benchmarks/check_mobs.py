"""Inspect the 22-actor fixture after reload. Optional local diagnostic renders."""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys
import bpy
from mathutils import Vector


def check(mode):
    scene = bpy.context.scene
    rigs = [obj for obj in scene.objects if obj.type == "ARMATURE"]
    assert not bpy.data.texts
    assert len(rigs) == scene["geonexis_entity_models"] == 22
    assert scene["geonexis_entity_fallbacks"] == 0
    assert scene["geonexis_moving_entities"] == (0 if mode == "static" else 22)
    roots = [r.parent for r in rigs]
    assert sum(o["gx_baby"] for o in roots) == 5
    assert sum(bool(o.get("gx_sheared")) for o in roots) == 1
    assert sum(o.get("gx_wool_color") == 3 for o in roots) == 1
    assert Counter(o["gx_entity_id"][10:] for o in roots) == dict(
        cow=4, pig=4, chicken=4, sheep=4, zombie=2, skeleton=1, creeper=1, enderman=1, spider=1)
    assert all(i.packed_file for i in bpy.data.images if i.source == "FILE")
    assert {o["gx_entity_item_id"] for o in scene.objects if "gx_entity_item_id" in o} == {
        "minecraft:iron_sword", "minecraft:bow", "minecraft:iron_helmet"}
    for r in rigs:
        skin, = [c for c in r.children if c.type == "MESH"]
        assert skin.modifiers[0].object == r
        for v in skin.data.vertices:
            g, = v.groups
            assert g.weight == 1 and skin.vertex_groups[g.group].name in r.pose.bones
        if r.parent["gx_entity_id"] == "minecraft:spider":
            legs = [b for b in r.pose.bones if b.name.endswith("_leg")]
            assert len(legs) == 8
            for b in legs:
                index = skin.vertex_groups[b.name].index
                # Rest-pose contact within half a Java model pixel.
                tip = min(v.co.z for v in skin.data.vertices if v.groups[0].group == index)
                assert abs(tip) < .5/16
    if mode == "static":
        assert all(not r.animation_data for r in rigs)
    else:
        assert (scene.frame_start, scene.frame_end, scene.render.fps) == (1, 49, 24)
        assert len({r.animation_data.action for r in rigs}) == len(rigs)
        assert all(o["gx_motion"] == mode for o in roots)
        def poses(frame):
            scene.frame_set(frame)
            return [tuple(tuple(b.rotation_euler) for b in rig.pose.bones) for rig in rigs]
        start, peak, end = map(poses, (1, 7, 49))
        assert start == end and all(a != b for a,b in zip(start, peak))
        scene.frame_set(1)
    print("GX_MOBS", json.dumps(dict(rigs=len(rigs), mode=mode, bones=sum(len(r.pose.bones) for r in rigs))))


def render(out, clip, gpu):
    s = bpy.context.scene
    s.render.engine = "CYCLES"
    if gpu:
        prefs = bpy.context.preferences.addons["cycles"].preferences
        prefs.compute_device_type = "OPTIX"
        prefs.refresh_devices()
        for device in prefs.devices:
            device.use = device.type == "OPTIX"
        assert any(d.use for d in prefs.devices)
        s.cycles.device = "GPU"
    s.cycles.samples = 6 if clip else 12
    s.cycles.max_bounces = 3
    s.cycles.use_denoising = True
    s.render.use_persistent_data = True
    s.view_settings.view_transform = "Standard"
    bg = s.world.node_tree.nodes.get("Background")
    bg.inputs[0].default_value = (.48,.65,.95,1)
    bg.inputs[1].default_value = .65
    s.render.resolution_percentage = 100
    c = bpy.data.objects.new("Inspection", bpy.data.cameras.new("Inspection"))
    s.collection.objects.link(c)
    s.camera = c
    c.data.type = "ORTHO"
    out.mkdir(parents=True, exist_ok=True)
    views = [("Faune", (0,0,1.27), (1.3,-22,13), 15.6, 1600, 960),
             ("Hostiles", (0,3,2.4), (.5,-26,4), 12.6, 1920, 660),
             ("Prairie", (0,-1.7,.76), (1,-24,14), 12.6, 1920, 710)]
    for name, look, offset, scale, w, h in views[:1] if clip else views:
        c.location = Vector(look)+Vector(offset)
        c.rotation_euler = (-Vector(offset)).to_track_quat("-Z","Y").to_euler()
        c.data.ortho_scale = scale
        s.render.resolution_x, s.render.resolution_y = w,h
        s.render.filepath = str(out/(name+".png"))
        if clip:
            s.render.resolution_percentage = 80
            s.render.filepath = str(out/"frame-####")
            s.frame_end = 48
            bpy.ops.render.render(animation=True)
        else:
            bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--mode", choices=("static","walk","idle"), default="walk")
    cli.add_argument("--render", type=Path)
    cli.add_argument("--clip", action="store_true")
    cli.add_argument("--gpu", action="store_true")
    args = cli.parse_args(sys.argv[sys.argv.index("--")+1:])
    check(args.mode)
    if args.render:
        render(args.render, args.clip, args.gpu)
