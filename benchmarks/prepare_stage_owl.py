"""Make a local BB5 animation fixture with PNGs from the selected client, never from a URL."""
import base64
import json
from pathlib import Path
import sys
import uuid

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "studio"))
from assets import AssetPack


def build(client):
    model = json.loads((ROOT / "benchmarks/fixtures/Chouette.bbmodel").read_text(encoding="utf-8"))
    model["name"] = "Chouette des bois"
    model["resolution"] = {"width": 16, "height": 16}
    names = ("birch_planks", "red_terracotta", "orange_terracotta", "gold_block",
             "oak_leaves", "stripped_spruce_log", "dark_oak_planks", "black_concrete")
    with AssetPack([client]) as pack:
        for i, name in enumerate(names):
            png = pack.texture_bytes("block/" + name)
            if not png:
                raise ValueError(f"Missing client material {name}")
            model["textures"].append({
                "id": str(i), "name": name + ".png", "uuid": str(uuid.uuid5(uuid.NAMESPACE_URL, "gx/owl/" + name)),
                "uv_width": 16, "uv_height": 16, "mode": "bitmap",
                "source": "data:image/png;base64," + base64.b64encode(png).decode("ascii"),
            })
    for cube in model["elements"]:
        for face in cube["faces"].values():
            face.update(texture=cube["color"], uv=[0, 0, 16, 16])
        if cube["name"].startswith("Huppe"):
            direction = 1 if cube["name"].endswith("D") else -1
            cube.update(origin=[direction * 4, 14, -1], rotation=[0, 0, -direction * 12])
    return model


if __name__ == "__main__":
    with Path(sys.argv[2]).open("x", encoding="utf-8") as output:
        json.dump(build(Path(sys.argv[1])), output, ensure_ascii=False, separators=(",", ":"))
