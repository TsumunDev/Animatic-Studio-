"""Sample deterministic in-place cycles as editable Blender pose curves."""
from math import cos, sin, tau, pi
from mob_shapes import SPECIES


def selected(a):
    return next((mode for mode in ("walk","idle") if mode in a.motion),None)


def samples(timeline):
    first,last,fps = timeline
    return [*range(first,last,max(1,min(fps//12,(last-first)//4))),last]


def cost(a, rows):
    count = sum(row["id"][10:] in SPECIES for row in rows)
    if a.entity_models and count>256:
        raise ValueError("Plus de 256 créatures articulées. Réduis le cadre ou sélectionne les repères seuls.")
    if not selected(a):
        return 0
    return sum((18 if row["id"]=="minecraft:spider" else 7)
               for row in rows if row["id"][10:] in SPECIES)*len(samples(a.timeline))


def phase_offset(pos):
    # The world-space point determines the phase across crop/sector changes.
    x,y,z = (round(value*32) for value in pos)
    return ((x*73 ^ y*151 ^ z*193) % 997)*tau/997


def angles(kind, bones, mode, phase):
    walk = mode=="walk"
    head = "head" if "head" in bones else "body"
    yield head,2,(.075 if walk else .21)*sin(phase)
    yield head,0,(.06 if walk else .105)*cos(phase)
    for name in bones:
        direction = 1 if name.startswith("right") else -1
        if name.endswith("_wing"):
            yield name,1,direction*(.09+.18*(1+sin(phase*2)))
        if name.endswith("_arm"):
            if kind=="zombie":
                yield name,0,direction*.08*sin(phase)
            else:
                swing = .25 if kind=="enderman" else .62
                yield name,0,direction*(swing if walk else .06)*cos(phase)
        if not walk or not name.endswith("_leg"):
            continue
        if kind=="spider":
            i = 1 if "middle_hind" in name else 2 if "middle_front" in name else 0 if "hind" in name else 3
            angle = phase+(0,pi,pi/2,3*pi/2)[i]
            yield name,2,direction*.28*cos(angle)
            yield name,1,direction*.18*max(0,sin(angle))
        else:
            sign = direction if "hind" in name else -direction
            size = .24 if kind=="enderman" else .72 if kind=="chicken" else .56
            yield name,0,sign*size*cos(phase)


def animate(a,row,root,rig):
    mode = selected(a)
    if mode is None:
        return 0
    import bpy
    first,last,fps = a.timeline
    kind = row["id"][10:]
    phase = phase_offset(row["pos"])
    frames = samples(a.timeline)
    # Choose whole cycles to close the loop without resetting between samples.
    cycles = max(1,round((last-first)/fps*(1.5 if mode=="walk" else .5)))
    cycles = min(cycles, max(1,(len(frames)-1)//4))
    action = bpy.data.actions.new(f"{rig.name} | {mode}")
    slot = action.slots.new(rig.id_type,rig.name)
    strip = action.layers.new("Pose").strips.new(type="KEYFRAME")
    bag = strip.channelbag(slot,ensure=True)
    data = rig.animation_data_create()
    data.action = action
    data.action_slot = slot
    curves = {}
    bones = rig.pose.bones
    for frame in frames:
        angle = phase if frame==last else phase+tau*cycles*(frame-first)/(last-first)
        for name,index,value in angles(kind,bones.keys(),mode,angle):
            bone = bones[name]
            curves.setdefault((name,index),[]).extend((frame,bone.rotation_euler[index]+value))
    for (name,index),values in curves.items():
        path = bones[name].path_from_id("rotation_euler")
        curve = bag.fcurves.new(path,index=index)
        keys = curve.keyframe_points
        keys.add(len(frames))
        keys.foreach_set("co",values)
        for key in keys:
            key.interpolation = "LINEAR"
        curve.update()
    root["gx_motion"] = mode
    return 1
