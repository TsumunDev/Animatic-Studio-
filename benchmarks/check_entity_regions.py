"""Reopen both files produced from fixtures/entity-regions.json."""
from pathlib import Path
import sys
import bpy


folder = Path(sys.argv[sys.argv.index("--") + 1])
for number, types in enumerate(({"armor_stand", "item_frame"}, {"painting", "block_display", "item"}), 1):
    path = folder / f"Animatic Studio - {number:03d}.blend"
    if not path.is_file():
        path = folder / f"Geonexis-{number:03d}.blend"
    bpy.ops.wm.open_mainfile(filepath=str(path), load_ui=False, use_scripts=False)
    scene = bpy.context.scene
    assert list(scene["geonexis_world_origin_xyz"]) == [-1, 9, 0]
    assert list(scene["geonexis_bounds_blocks_xz"]) == [-2, -1, 1, 2]
    assert scene["geonexis_sector_chunks"] == number
    assert scene["geonexis_unmerged"] == 48
    objects = list((scene.collection.children.get("Animatic Studio Entities") or scene.collection.children["Geonexis Entities"]).objects)
    assert len(objects) == scene["geonexis_entity_anchors"] == len(types)
    assert {ob["gx_entity_id"] for ob in objects} == {"minecraft:" + name for name in types}
    assert all(ob.hide_render and ob.type == "EMPTY" and ob.animation_data is None for ob in objects)
    assert not bpy.data.actions and not bpy.data.texts
    if number == 2:
        assert {o.get("gx_visual_id") for o in objects} == {None, "minecraft:kebab", "minecraft:stone"}
    print("GX_ENTITY_REGION", number, sorted(types))
