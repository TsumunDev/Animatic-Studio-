"""Blender background QA for the Rust real_single_tiled integration test."""
import bpy
import itertools
import json
from pathlib import Path

scene = bpy.context.scene
objects = list(scene.objects)
expected = set(itertools.product([2335, 2336], [5, 6], [-672, -671]))
assert tuple(scene["geonexis_world_origin_xyz"]) == (2320, 0, -672)
assert not bpy.data.libraries and len(objects) == 8
materials = set()
images = set()
for obj in objects:
    x, y, z = obj["geonexis_xyz"]
    expected.remove((x, y, z))
    assert obj["geonexis_block_id"]
    assert tuple(obj.location) == (x-2320+0.5, -672-z-0.5, y+0.5)
    assert len(obj.data.polygons) == 6 and len(obj.data.uv_layers.active.data) == 24
    assert {tuple(v.co) for v in obj.data.vertices} == set(itertools.product([-0.5, 0.5], repeat=3))
    assert len({tuple(v.uv) for v in obj.data.uv_layers.active.data}) >= 4
    for mat in obj.data.materials:
        materials.add(mat)
        for node in mat.node_tree.nodes:
            if node.type == "TEX_IMAGE":
                assert node.image.packed_file
                images.add(node.image)
assert not expected and images
assert len(materials) == len({mat["geonexis_shader_v1"] for mat in materials})
path = Path(bpy.data.filepath)
package = path.with_suffix(".secteurs")
manifest = json.loads((package / "manifest.json").read_bytes())
assert sum(t["status"] == "empty_geometry" for t in manifest["tiles"]) == 7
assert all(len(bpy.data.collections["Animatic Studio " + layer].all_objects) == 4 for layer in ("Foreground", "Background"))
print("GX_VERIFIED", json.dumps(dict(version=bpy.app.version_string, objects=len(objects), quads=48,
      images=len(images), materials=len(materials), bytes=path.stat().st_size,
      source_bytes=sum(t.get("bytes", 0) for t in manifest["tiles"]))))
