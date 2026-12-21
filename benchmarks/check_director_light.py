"""Blender CLI only. Add a distinctive light to a fresh rehearsal copy, or verify its return."""
from pathlib import Path
import re
import sys

import bpy


def check():
    source = Path(bpy.data.filepath)
    scene = bpy.context.scene
    args = sys.argv[sys.argv.index("--") + 1:]
    name = "QA director key"
    assert source.name == "Cameras.blend"
    assert re.fullmatch(r"plateau-[0-9]+", source.parent.name)
    if args == ["verify"]:
        light = scene.objects[name]
        assert light.type == "LIGHT" and light.data.type == "AREA"
        assert abs(light.data.energy - 317.25) < 0.001
        assert tuple(light.location) == (3.125, -5.25, 4.5)
        assert tuple(light.data.color) == (1.0, 0.5, 0.25)
        print("GX_DIRECTOR_LIGHT_OK")
        return
    assert len(args) == 1 and re.fullmatch(r"plateau-[0-9]+", args[0])
    assert name not in scene.objects
    target = source.parent.parent / args[0] / source.name
    assert not target.parent.is_symlink() and not target.exists()
    assert target.resolve().parent.parent == source.resolve().parent.parent
    target.parent.mkdir()
    with target.with_name("cameras.json").open("xb") as registry:
        registry.write(source.with_name("cameras.json").read_bytes())
    data = bpy.data.lights.new(name, "AREA")
    data.energy = 317.25
    data.color = (1.0, 0.5, 0.25)
    light = bpy.data.objects.new(name, data)
    light.location = (3.125, -5.25, 4.5)
    scene.collection.objects.link(light)
    assert "FINISHED" in bpy.ops.wm.save_as_mainfile(filepath=str(target), copy=True)
    print("GX_DIRECTOR_LIGHT_ADDED")


check()
