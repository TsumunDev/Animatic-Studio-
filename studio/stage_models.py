"""Resolve stage faces from declared blockstates and their ordered local packs."""
from assets import AssetError, _dict, _rid, _degrees, _path, _vanilla_defaults

SIDES = ("west", "east", "down", "up", "north", "south")


def resolve(pack, name, properties):
    name = _rid(name)
    if not isinstance(properties, dict) or len(properties) > 24 or any(
        not isinstance(k, str) or not isinstance(v, str) or len(k) + len(v) > 100
        for k, v in properties.items()
    ):
        return
    props = {**_vanilla_defaults(pack.vanilla_version, name), **properties}
    state = pack._json_entry(_path(name, "blockstates", "json"))
    if state is None:
        return
    groups = []
    count = 0
    pack.issues.clear()
    for alternatives, _ in pack._choices(state, props):
        variants = []
        if not isinstance(alternatives, list):
            alternatives = [alternatives]
        if not 1 <= len(alternatives) <= 16:
            return
        for item in alternatives:
            part = _dict(item)
            if set(part) - {"model", "x", "y", "uvlock", "weight"}:
                return
            model = _rid(part["model"])
            lock = part.get("uvlock", False)
            weight = part.get("weight", 1)
            if type(lock) is not bool or type(weight) is not int or not 1 <= weight <= 65535:
                return
            baked = pack._bake(model, _degrees(part.get("x", 0)), _degrees(part.get("y", 0)), lock)
            faces = []
            layers = {}
            count += len(baked)
            if count > 288:
                return
            for face in baked:
                if not face.texture or face.force_translucent:
                    return
                tile = face.texture.removeprefix("minecraft:")
                side = SIDES.index(face.cull) if face.cull else None
                key = tuple(sorted(face.verts))
                layer = layers.get(key, 0)
                layers[key] = layer + 1
                faces.append(dict(layer=layer, verts=face.verts, uv=[(u, 1-v) for u, v in face.uv],
                                  tile=tile, side=side, tint=face.tint))
            if not faces:
                return
            variants.append(dict(name=model, weight=weight, faces=faces))
        groups.append(variants)
    if groups and not pack.issues:
        return groups


def models(pack, requests, names):
    if not isinstance(requests, list) or len(requests) > 192:
        raise ValueError("Invalid stage state requests")
    output = {}
    seen = set(names)
    budget = 4 << 20
    import json
    for request in requests:
        if not isinstance(request, list) or len(request) != 3:
            continue
        index, name, props = request
        if type(index) is not int or not 0 < index < 65536 or index in output:
            continue
        try:
            groups = resolve(pack, name, props)
        except (AssetError, OSError, KeyError, TypeError, RecursionError, ValueError):
            continue
        if not groups:
            continue
        tiles = {f["tile"] for group in groups for variant in group for f in variant["faces"]}
        extra = sorted(tiles - seen)
        size = len(json.dumps(groups, separators=(",", ":")))
        if len(seen) + len(extra) > 512 or size > budget:
            continue
        budget -= size
        names.extend(extra)
        seen.update(extra)
        output[index] = groups
    return output
