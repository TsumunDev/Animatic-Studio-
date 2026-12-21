"""An optional composition layer over the validated, relocatable USDC."""
from pxr import Sdf, Usd, UsdGeom, UsdShade, UsdUtils


def preserve_dyes(stage, materials):
    """Blender exports a plain RGB connection for multiply in Preview Surface."""
    count = 0
    scope = stage.GetPrimAtPath("/Geonexis/_materials")
    if not scope:
        return 0
    for prim in scope.GetChildren():
        if not prim.IsA(UsdShade.Material):
            continue
        name = prim.GetAttribute("userProperties:blender:data_name").Get()
        mat = materials.get(name) if name else None
        if not mat or not mat.use_nodes or not mat.name.startswith("GX Entity | "):
            continue
        base = mat.node_tree.nodes.get("Principled BSDF")
        if not base or not base.inputs["Base Color"].links:
            continue
        mix = base.inputs["Base Color"].links[0].from_node
        if mix.type not in ("MIX_RGB", "MIX") or mix.blend_type != "MULTIPLY" or mix.inputs[0].default_value != 1:
            continue
        surface = UsdShade.Material(prim).ComputeSurfaceSource()[0]
        if not surface:
            continue
        link = surface.GetInput("diffuseColor").GetConnectedSource()
        if not link or UsdShade.Shader(link[0].GetPrim()).GetIdAttr().Get() != "UsdUVTexture":
            continue
        shader = UsdShade.Shader(link[0].GetPrim())
        shader.CreateInput("scale", Sdf.ValueTypeNames.Float4).Set(tuple(mix.inputs[7 if mix.type=="MIX" else 2].default_value))
        count += 1
    if count:
        stage.GetRootLayer().Save()
    return count


def compose(stage, directory):
    # Only the sibling we just exported may be loaded. Never open a path
    # supplied by a world, a custom property or a replay file.
    path = directory / "shot.usda"
    shot = Usd.Stage.CreateNew(str(path))
    root = UsdGeom.Xform.Define(shot, "/Geonexis").GetPrim()
    shot.SetDefaultPrim(root)
    UsdGeom.SetStageUpAxis(shot, UsdGeom.Tokens.z)
    UsdGeom.SetStageMetersPerUnit(shot, 1)
    if stage.HasAuthoredTimeCodeRange():
        shot.SetStartTimeCode(stage.GetStartTimeCode())
        shot.SetEndTimeCode(stage.GetEndTimeCode())
        shot.SetFramesPerSecond(stage.GetFramesPerSecond())
        shot.SetTimeCodesPerSecond(stage.GetTimeCodesPerSecond())
    root.GetPayloads().AddPayload("./scene.usdc", Sdf.Path("/Geonexis"))
    terrain, entities = [], []
    for child in stage.GetDefaultPrim().GetChildren():
        if child.GetName() in ("Animatic_Studio_Foreground", "Animatic_Studio_Background",
                               "Geonexis_Foreground", "Geonexis_Background"):
            terrain.append(child.GetPath())
        elif child.HasAttribute("geonexis:gx_entity_id"):
            entities.append(child.GetPath())
    choices = {"full": []}
    if terrain and entities:
        choices.update(terrain=entities, entities=terrain)
    if len(terrain) == 2:
        for target in terrain:
            label = target.name.rsplit("_", 1)[-1].lower()
            choices[label] = [p for p in terrain if p != target]
    variants = root.GetVariantSets().AddVariantSet("content")
    for mode, hidden in choices.items():
        variants.AddVariant(mode)
        variants.SetVariantSelection(mode)
        with variants.GetVariantEditContext():
            for child in hidden:
                imageable = UsdGeom.Imageable(shot.GetPrimAtPath(child))
                imageable.CreateVisibilityAttr().Set(UsdGeom.Tokens.invisible)
    variants.SetVariantSelection("full")
    shot.GetRootLayer().Save()
    del variants, root, shot
    layers, assets, payloads = UsdUtils.ExtractExternalReferences(str(path))
    if layers or assets or list(payloads) != ["./scene.usdc"]:
        raise ValueError("Dépendance de composition USD inattendue.")
    test = Usd.Stage.Open(str(path), load=Usd.Stage.LoadNone)
    top = test.GetDefaultPrim()
    if not top.HasPayload() or top.IsLoaded():
        raise ValueError("Le chargement différé USD a échoué.")
    test.Load(top.GetPath())
    if not top.IsLoaded() or test.GetCompositionErrors() or not top.GetChildren():
        raise ValueError("Composition USD illisible.")
    return {"file": path.name, "variants": list(choices), "entity_roots": len(entities)}
