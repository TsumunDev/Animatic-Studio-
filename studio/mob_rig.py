"""Bind rigid Java parts to native Blender bones with editable poses."""
import math
import bpy
from mathutils import Euler, Vector
from entity_armor import panels
from mob_shapes import FARM, SPECIES, shape


WOOL = (0xFFFFFF,0xF9801D,0xC74EBD,0x3AB3DA,0xFED83D,0x80C71F,0xF38BAA,0x474F52,
        0x9D9D97,0x169C9C,0x8932B8,0x3C44AA,0x835432,0x5E7C16,0xB02E26,0x1D1D21)


def atlas_size(kind, baby):
    if baby:
        return {"pig":(32,32), "chicken":(16,16), "sheep":(64,32)}.get(kind,(64,64))
    return (64,64) if kind in {"pig","cow","zombie"} else (64,32)


def local(pos):
    x,y,z = pos
    return Vector((x,z,-y))/16


def pivot(joint, floor):
    return local(joint.pivot) + Vector((0,0,floor/16))


def geometry(joint, box, material, atlas, floor, extra=0):
    w,h,d = box.size
    center = local(tuple(a+b/2 for a,b in zip(box.origin,box.size)))
    size = tuple(i+2*(box.inflate+extra) for i in (w,d,h))
    matrix = Euler(joint.rotation,"XZY").to_matrix()
    if box.layer.startswith("horn_"):
        # Rotate the cold variant's horizontal horns around their own pivots.
        anchor = local((-4.5,-2.5,-3.5) if box.layer=="horn_r" else (5.5,-2.5,-5))
        matrix = Euler((math.pi/2,0,0)).to_matrix()
        center = anchor + matrix @ (center-anchor)
    origin = pivot(joint,floor) + center if box.layer.startswith("horn_") else pivot(joint,floor) + matrix @ center
    seen = set()
    for points,u,v,width,height in panels(size, ((w,d,h),box.uv),box.mirror):
        if not width or not height or frozenset(points) in seen:
            continue
        seen.add(frozenset(points))
        corners = tuple(tuple(origin + matrix @ (Vector(p)/16)) for p in points)
        uv = tuple((x/atlas[0],1-y/atlas[1]) for x,y in
                   ((u,v+height),(u+width,v+height),(u+width,v),(u,v)))
        if box.mirror:
            corners, uv = corners[::-1], uv[::-1]
        yield corners,uv,material


def bind_rig(models, root, kind, baby, joints, floor):
    key = kind,baby
    if key in models.armatures:
        rig = models.armatures[key].copy()
        models.collection.objects.link(rig)
    else:
        data = bpy.data.armatures.new("GX Bones | "+kind)
        data.display_type = "STICK"
        rig = bpy.data.objects.new("GX Rig | "+kind,data)
        models.collection.objects.link(rig)
        layer = bpy.context.view_layer
        layer.objects.active = rig
        rig.select_set(True)
        bpy.ops.object.mode_set(mode="EDIT")
        try:
            origin = data.edit_bones.new("root")
            origin.head, origin.tail = (0,0,0), (0,.25,0)
            for name,joint in joints.items():
                bone = data.edit_bones.new(name)
                bone.parent = origin
                bone.head = pivot(joint,floor)
                # All local axes match the scene. The bone tail points along
                # +Y so the inverse bind transform is translation only.
                bone.tail = bone.head + Vector((0,.125,0))
        finally:
            bpy.ops.object.mode_set(mode="OBJECT")
            rig.select_set(False)
        models.armatures[key] = rig.copy()
    rig.parent = root
    rig.show_in_front = False
    for bone in rig.pose.bones:
        bone.rotation_mode = "XZY"
    return rig


def equipment(models, row, root, rig, baby):
    kind = row["id"][10:]
    if not row["items"]:
        return
    anchors = {}
    for part in rig.pose.bones:
        if part.name == "root":
            continue
        anchor = models._object("GX Socket | "+part.name,None,rig,(0,-.125,0))
        anchor.parent_type = "BONE"
        anchor.parent_bone = part.name
        anchor.empty_display_size = .035
        if baby:
            anchor.scale = (.72,)*3 if part.name=="head" else (.46,)*3
        anchors[part.name] = anchor
    models._stand_armor(root,anchors,row["items"],row.get("dyes",{}),row.get("trims",{}))
    for slot, arm in (("mainhand","right_arm"),("offhand","left_arm")):
        item = row["items"].get(slot)
        if not item:
            continue
        tool = item.endswith(("_sword","_axe","_shovel","_hoe","_pickaxe"))
        side = -1 if arm=="right_arm" else 1
        grip = Vector((side/16 if kind=="zombie" else 0,-.04,-.54))
        held = models._item(root,anchors[arm],item,grip,.64,"GX "+slot)
        if held is None:
            continue
        held.rotation_mode = "YXZ"
        if tool:
            # Put the hilt at the hand and tilt the blade out of the palm.
            held.rotation_euler = Euler((1.95,-math.pi/4,side*.22),"YXZ")
            held.location -= held.rotation_euler.to_matrix() @ Vector((-.19,0,-.19))
        elif item == "minecraft:bow":
            held.rotation_euler = Euler((0,math.pi/4,side*1.12),"YXZ")
            held.location.y -= .12


def build(models, row, root):
    kind = row["id"][10:]
    if kind not in SPECIES:
        raise ValueError("Espèce de créature inconnue.")
    info = row.get("mob",{})
    baby = info.get("baby",False)
    variant = info.get("variant","minecraft:temperate")
    if variant not in ("minecraft:temperate","minecraft:cold","minecraft:warm"):
        root["gx_entity_fallback"] = True
        variant = "minecraft:temperate"
    variant = variant[10:]
    sheared = info.get("sheared",False)
    color = info.get("color",0)
    suffix = "_baby" if baby else ""
    basename = kind + ("_"+variant if kind in ("cow","chicken","pig") else "")
    prefix = "minecraft:entity/"+kind+"/"
    texture = prefix + basename + suffix
    cloth = prefix+"sheep_wool"+suffix
    joints = shape(kind,variant,baby,sheared)
    atlas = atlas_size(kind,baby)
    floor = 25 if kind=="enderman" else 24
    root.rotation_euler.x = 0
    root["gx_baby"] = baby
    if kind in FARM:
        if kind=="sheep":
            root["gx_sheared"],root["gx_wool_color"] = sheared,color
        else:
            root["gx_mob_variant"] = variant
    rig = bind_rig(models,root,kind,baby,joints,floor)
    key = ("mob",texture,sheared,color)
    if not row["flags"].get("invisible"):
        if key not in models.meshes:
            base,_,missing,_ = models.materials.sprite(texture,row["id"])
            mats = {"base":base}
            if kind=="sheep" and not sheared:
                mats["wool"],_,absent,_ = models.materials.sprite(cloth,row["id"],WOOL[color] if color else None)
                missing |= absent
            if kind in ("enderman","spider"):
                eyes,_,absent,_ = models.materials.sprite(prefix+kind+"_eyes",row["id"])
                if not absent:
                    mats["eyes"] = models.materials.lit(eyes)
                missing |= absent
            faces, groups = [], {}
            for name,joint in joints.items():
                start = len(faces)*4
                for box in joint.boxes:
                    mat = mats.get(box.layer,base)
                    faces.extend(geometry(joint,box,mat,atlas,floor))
                if name=="head" and "eyes" in mats:
                    faces.extend(geometry(joint,joint.boxes[0],mats["eyes"],atlas,floor,.015))
                groups[name] = (start,len(faces)*4)
            skin = models._mesh(key,kind,faces)
            skin["gx_entity_fallback"] = missing
            models.skin_groups[key] = groups
        skin = models.meshes[key]
        if skin["gx_entity_fallback"]:
            root["gx_entity_fallback"] = True
        obj = models._object("GX Skin | "+kind,skin,rig,(0,0,0))
        for name,(first,end) in models.skin_groups[key].items():
            group = obj.vertex_groups.get(name) or obj.vertex_groups.new(name=name)
            if skin.users == 1:
                group.add(list(range(first,end)),1.0,"REPLACE")
        obj.modifiers.new("GX bones","ARMATURE").object = rig
    if kind in ("skeleton","zombie"):
        equipment(models,row,root,rig,baby)
    if "head" in rig.pose.bones:
        rig.pose.bones["head"].rotation_euler.x = math.radians(row["rotation"][1])
    if kind=="zombie":
        for arm in ("left_arm","right_arm"):
            rig.pose.bones[arm].rotation_euler.x = -math.pi/2
    return rig
