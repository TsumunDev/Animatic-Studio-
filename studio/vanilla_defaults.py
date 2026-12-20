"""Model-relevant default-state properties for modern Minecraft Java saves.

The adjacent JSON is an interoperability lookup, not a game asset. Values were
selected from the exact 26.3/26.4 vanilla server reports and client model rule
keys. No images, models, world data, or code from Mojang are bundled.
"""
from functools import lru_cache
import json
from pathlib import Path


@lru_cache(maxsize=1)
def _load():
    path = Path(__file__).with_name("vanilla_model_defaults.json")
    with path.open(encoding="utf-8") as file:
        return json.load(file)


def defaults(version: str | None, block_id: str) -> dict[str, str]:
    """Return a fresh mapping or {}, never guess for an unknown game version."""
    if version not in ("26.3", "26.4") or not block_id.startswith("minecraft:"):
        return {}
    tables = _load()
    key = block_id[len("minecraft:"):]
    return dict(tables[version].get(key, tables["both"].get(key, {})))
