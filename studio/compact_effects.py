"""Resource lookups and native Blender shader nodes for compact Java scenes."""
from dataclasses import replace
from assets import _rid, AssetError, biome_water_color
from blender_textured import DIRECTIONS


def swatches(palette, names):
    # Blender decodes PNG pixels in linear space. Return sRGB byte colours.
    def byte(c):
        return round(min(1., max(0., 12.92*c if c <= .0031308 else 1.055*c**(1/2.4)-.055))*255)

    def rgb(value, default):
        if isinstance(value, str) and len(value) == 7 and value.startswith("#"):
            try:
                value = int(value[1:], 16)
            except ValueError:
                return default
        if type(value) is int and 0 <= value <= 0xffffff:
            return [(value >> i) & 255 for i in (16,8,0)]
        return default

    maps = {}
    def biome(name):
        try:
            ns, path = _rid(name).split(":")
            entry = palette.pack._json_entry(f"data/{ns}/worldgen/biome/{path}.json") or {}
        except AssetError:
            entry = {}
        if not entry:
            palette.pack.issues.add("biome_default_color")
        effects = entry.get("effects", {})
        if not isinstance(effects, dict):
            effects = {}
        def climate(key):
            v = entry.get(key)
            return min(1., max(0., v)) if type(v) in (float,int) and -1000 <= v <= 1000 else .5
        t = climate("temperature")
        rain = climate("downfall")*t
        def lookup(kind, fallback):
            if kind not in maps:
                maps[kind] = palette.mats.image("minecraft:colormap/"+kind)
            pair = maps[kind]
            if not pair:
                return fallback
            image = pair[0]
            w,h = image.size
            i = 4*((h-1-int((1-rain)*(h-1)))*w + int((1-t)*(w-1)))
            return list(map(byte, image.pixels[i:i+3]))
        grass = rgb(effects.get("grass_color"), lookup("grass", [145,189,89]))
        if effects.get("grass_color_modifier") == "dark_forest":
            grass = [(c//2 + k//2) for c,k in zip(grass,[40,52,10])]
        elif effects.get("grass_color_modifier") == "swamp":
            grass = [106,112,57]
        return [grass, rgb(effects.get("foliage_color"),lookup("foliage",[119,171,47])),
                biome_water_color(effects) or [63,118,228]]
    return [biome(n) for n in ["minecraft:plains", *names]] if names else [[[255]*3]*3]


def table(palette, names):
    result = {"colors":swatches(palette, names), "water":[], "lava":[]}
    if palette.options.get("fluids"):
        for kind in ("water","lava"):
            block = "minecraft:"+kind
            faces = sorted(palette.pack._fallback(block), key=lambda f:DIRECTIONS[f.cull])
            for mode in ("still","flow"):
                for f in faces:
                    # Each face is its own layer. Do not offset the flow variant.
                    dynamic = replace(f, texture=f"minecraft:block/{kind}_{mode}")
                    result[kind].extend(palette.model([dynamic], block))
    result["tint"] = palette.tints
    return result


def sequence(meta, transform, options):
    anim = meta["animation"]
    nx,ny = [round(1/v) for v in transform[:2]]
    total = nx*ny
    frames = anim.get("frames")
    if not frames:
        frames = range(total)
    if not isinstance(frames, (list, range)) or len(frames)>4096:
        raise ValueError("Séquence d’animation trop grande ou invalide.")
    scale = options["fps"] * options["speed"] / 2000.
    t = options["first"] - options["phase"]*options["fps"]/20
    keys = []
    for frame in frames:
        duration = anim.get("frametime",1)
        if isinstance(frame,dict):
            duration = frame.get("time", duration)
            frame = frame.get("index")
        if (type(frame) is not int or not 0 <= frame < total or
                type(duration) is not int or not 1 <= duration <= 65535):
            raise ValueError("Indice ou durée .mcmeta hors limites.")
        keys.append((t, ((frame%nx)/nx-transform[2], 1-(frame//nx+1)/ny-transform[3], 0.)))
        t += duration*scale
        if t > 1_048_574:
            raise ValueError("Cycle de texture hors limites.")
    return keys,t


def animate(tree, tex, keys, end, interpolate):
    if len(keys)<2:
        return
    nodes, link = tree.nodes, tree.links.new
    uv = nodes.new("ShaderNodeTexCoord")
    uv.location = (-1120,120)
    def offset(target, step):
        add = nodes.new("ShaderNodeVectorMath")
        add.operation = "ADD"
        add.location = (-850,200-400*step)
        link(uv.outputs["UV"],add.inputs[0])
        link(add.outputs[0],target.inputs["Vector"])
        sock = add.inputs[1]
        for i,t in enumerate([k[0] for k in keys]+[end]):
            sock.default_value = keys[(i+step)%len(keys)][1]
            sock.keyframe_insert("default_value",frame=t)
    offset(tex,0)
    if interpolate:
        nxt = nodes.new("ShaderNodeTexImage")
        nxt.location = (-510,-280)
        nxt.image, nxt.extension, nxt.interpolation = tex.image, tex.extension, tex.interpolation
        offset(nxt,1)
        value = nodes.new("ShaderNodeValue")
        value.location = (-850,-520)
        for i,t in enumerate([k[0] for k in keys]+[end]):
            value.outputs[0].default_value = i
            value.outputs[0].keyframe_insert("default_value",frame=t)
        fract = nodes.new("ShaderNodeMath")
        fract.operation = "FRACT"
        fract.location = (-510,-600)
        link(value.outputs[0],fract.inputs[0])
        for name in ("Color","Alpha"):
            old = [l.to_socket for l in tex.outputs[name].links]
            mix = nodes.new("ShaderNodeMixRGB")
            mix.location = (-220,100 if name=="Color" else -270)
            link(fract.outputs[0],mix.inputs[0])
            link(tex.outputs[name],mix.inputs[1])
            link(nxt.outputs[name],mix.inputs[2])
            for dst in old:
                link(mix.outputs[0],dst)
    action = tree.animation_data.action
    for layer in action.layers:
        for strip in layer.strips:
            for bag in strip.channelbags:
                for curve in bag.fcurves:
                    linear = interpolate and curve.data_path == value.outputs[0].path_from_id("default_value")
                    for point in curve.keyframe_points:
                        point.interpolation = "LINEAR" if linear else "CONSTANT"
                    curve.modifiers.new("CYCLES")
    nodes.active = tex


def apply(palette, scene):
    a = palette.options
    if not a:
        return
    budget = 65536
    for i in sorted(palette.used):
        mat = palette.materials[i]
        resource = mat.get("geonexis_texture_id")
        if not resource:
            continue
        tree = mat.node_tree
        nodes,link = tree.nodes,tree.links.new
        tex = next(n for n in nodes if n.type == 'TEX_IMAGE')
        shader = nodes.get("Principled BSDF")
        mat.use_backface_culling = not a["double_sided"]
        if a["max_name"]:
            mat.name = f"GX{i:04} " + resource.split("/")[-1][:a["max_name"]-7]
        mix = next((n for n in nodes if n.type=="MIX_RGB"),None)
        if mix:
            if palette.tints[i]:
                attr = nodes.new("ShaderNodeVertexColor")
                attr.layer_name = "gx_biome"
                attr.location=(-740,500)
                mix.label = "Teinte du biome"
                color = attr.outputs["Color"]
                if a["gamma"]!=100:
                    gamma=nodes.new("ShaderNodeGamma")
                    gamma.inputs[1].default_value=a["gamma"]/100
                    gamma.location=(-520,500)
                    link(color,gamma.inputs[0])
                    color=gamma.outputs[0]
                link(color,mix.inputs[2])
            elif a["gamma"]!=100:
                mix.inputs[2].default_value = [v**(a["gamma"]/100) for v in mix.inputs[2].default_value]
        if a["alpha_cutoff"]:
            cutoff=nodes.new("ShaderNodeMath")
            cutoff.operation="LESS_THAN"
            cutoff.inputs[0].default_value=a["alpha_cutoff"]/100-1e-6
            link(tex.outputs["Alpha"],cutoff.inputs[1])
            link(cutoff.outputs[0],shader.inputs["Alpha"])
        if a["emission"] and any(k in resource.split("/")[-1] for k in
                                 ("lava_", "glowstone", "sea_lantern", "torch", "lantern", "shroomlight", "fire_")):
            link(shader.inputs["Base Color"].links[0].from_socket,shader.inputs["Emission Color"])
            shader.inputs["Emission Strength"].default_value=a["emission"]/100
        transform = palette.mats.images[resource][1]
        if a["animate"] and transform:
            meta = palette.pack.texture_metadata(resource, tex.image["geonexis_pack_rank"])
            keys,end=sequence(meta,transform,a)
            budget-=len(keys)
            if budget<0:
                raise ValueError("Plus de 65 536 entrées d’animation.")
            animate(tree,tex,keys,end,a["interpolate"] and meta["animation"].get("interpolate") is True)
        nodes.active=tex
    if a["animate"]:
        scene.render.fps = a["fps"]
        scene.frame_start,scene.frame_end = a["first"],a["last"]
        scene.frame_set(a["first"])
