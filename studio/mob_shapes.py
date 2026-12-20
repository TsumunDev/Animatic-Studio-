"""Anatomy in Java model pixels. X across, Y down, Z towards the back.

The neutral floor is at Y=24. Each joint has a world-space pivot, boxes
relative to that pivot and optionally a fixed local rotation in radians.
Textures are resolved from the user's client and resource stack at export.
"""
from dataclasses import dataclass
from math import pi

FARM = ("cow", "pig", "chicken", "sheep")
HUMANOID = ("zombie", "skeleton", "enderman")
SPECIES = (*FARM, *HUMANOID, "spider", "creeper")
LEGS = ("right_hind_leg", "left_hind_leg", "right_front_leg", "left_front_leg")
FLAT = (pi/2, 0, 0)


@dataclass(frozen=True)
class Box:
    uv: tuple
    origin: tuple
    size: tuple
    inflate: float = 0
    mirror: bool = False
    layer: str = "base"


@dataclass(frozen=True)
class Joint:
    pivot: tuple
    boxes: tuple
    rotation: tuple = (0, 0, 0)


def legs(joints, x, back, front, height, width=4, uv=None, fleece=False):
    for i, name in enumerate(LEGS):
        origin = (-width/2, 0, -width/2)
        pieces = [Box(uv[i] if uv else (0,16), origin, (width,height,width),
                      mirror=not uv and i%2 == 1)]
        if fleece:
            pieces.append(Box((0,16), origin, (4,6,4), 0.5, layer="wool"))
        joints[name] = Joint((x if i%2 else -x, 24-height, back if i<2 else front), tuple(pieces))


def cow(variant, baby):
    if baby:
        joints = {
            "body": Joint((3,19,-5), (Box((0,0), (-7,-7,-1), (8,6,12)),)),
            "head": Joint((0,13.569,-5.1667), (
                Box((0,18), (-3,-4.569,-4.8333), (6,6,5)),
                Box((8,29), (3,-5.569,-3.8333), (1,2,1)),
                Box((4,29), (-4,-5.569,-3.8333), (1,2,1), mirror=True),
                Box((12,29), (-2,-1.569,-5.8333), (4,3,1)))),
        }
        legs(joints, 2.5, 3.5, -3.5, 6, 3, ((22,27),(34,27),(22,18),(34,18)))
        return joints
    head = [Box((0,0), (-4,-4,-6), (8,8,6)),
            Box((9 if variant=="cold" else 1,33), (-3,1,-7), (6,3,1))]
    body = [Box((18,4), (-6,-10,-7), (12,18,10)), Box((52,0), (-2,2,-8), (4,6,1))]
    if variant == "cold":
        body.append(Box((20,32), (-6,-10,-7), (12,18,10), 0.5))
        # Horn geometry is already rotated into head space in the renderer.
        head.extend([Box((0,40), (-6,-7,-4), (2,6,2), layer="horn_r"),
                     Box((0,32), (4,-5.5,-5.5), (2,6,2), layer="horn_l")])
    elif variant == "warm":
        for sign in (-1, 1):
            head.append(Box((27,0), (-8 if sign<0 else 4,-3,-5), (4,2,2), mirror=sign>0))
            head.append(Box((39,0), (-8 if sign<0 else 6,-5,-5), (2,2,2), mirror=sign>0))
    else:
        head.extend(Box((22,0), (x,-5,-5), (1,3,1)) for x in (-5,4))
    joints = {"head": Joint((0,4,-8), tuple(head)), "body": Joint((0,5,2), tuple(body), FLAT)}
    legs(joints, 4, 7, -5, 12)
    return joints


def pig(variant, baby):
    if baby:
        joints = {
            "head": Joint((0,19,-2), (Box((0,15), (-3.5,-5,-5), (7,6,6), .025),
                                       Box((6,27), (-1.5,-1.975,-6), (3,2,1), .015))),
            "body": Joint((0,19,.5), (Box((0,0), (-3.5,-3,-4.5), (7,6,9)),)),
        }
        legs(joints, 2.5, 4, -3, 2, 2, ((23,4),(0,4),(23,0),(0,0)))
        return joints
    body = [Box((28,8), (-5,-10,-7), (10,16,8))]
    if variant == "cold":
        body.append(Box((28,32), (-5,-10,-7), (10,16,8), .5))
    joints = {"head": Joint((0,12,-6), (Box((0,0), (-4,-4,-8), (8,8,8)),
                                         Box((16,16), (-2,0,-9), (4,3,1)))),
              "body": Joint((0,11,2), tuple(body), FLAT)}
    legs(joints, 3, 7, -5, 6)
    return joints


def sheep(sheared, baby):
    if baby:
        joints = {"head": Joint((0,15.5,-2.5), (Box((0,0), (-2.5,-4.5,-3.5), (5,5,5)),)),
                  "body": Joint((0,17,.5), (Box((0,10), (-3,-2,-4.5), (6,4,9)),))}
        legs(joints, 2, 3, -2, 5, 2, ((0,23),(24,12),(8,23),(24,5)))
        if not sheared:
            for name in ("head", "body"):
                j = joints[name]
                box = j.boxes[0]
                joints[name] = Joint(j.pivot, (*j.boxes, Box(box.uv, box.origin, box.size, .4, layer="wool")))
        return joints
    body = [Box((28,8), (-4,-10,-7), (8,16,6))]
    head = [Box((0,0), (-3,-4,-6), (6,6,8))]
    if not sheared:
        body.append(Box((28,8), (-4,-10,-7), (8,16,6), 1.75, layer="wool"))
        head.append(Box((0,0), (-3,-4,-4), (6,6,6), .6, layer="wool"))
    joints = {"head": Joint((0,6,-8), tuple(head)), "body": Joint((0,5,2), tuple(body), FLAT)}
    legs(joints, 3, 7, -5, 12, fleece=not sheared)
    return joints


def chicken(variant, baby):
    if baby:
        return {
            "body": Joint((0,20.25,-1.25), (Box((0,0), (-2,-2.25,-.75), (4,4,4)),
                                            Box((10,8), (-1,-.25,-1.75), (2,1,1)))),
            "left_leg": Joint((1,22,.5), (Box((2,2), (-.5,0,0), (1,2,0)), Box((0,1), (-.5,2,-1), (1,0,1)))),
            "right_leg": Joint((-1,22,.5), (Box((0,2), (-.5,0,0), (1,2,0)), Box((0,0), (-.5,2,-1), (1,0,1)))),
            "right_wing": Joint((2,20,0), (Box((6,8), (0,0,-1), (1,0,2)),)),
            "left_wing": Joint((-2,20,0), (Box((4,8), (-1,0,-1), (1,0,2)),)),
        }
    head = [Box((0,0), (-2,-6,-2), (4,6,3)), Box((14,0), (-2,-4,-4), (4,2,2)),
            Box((14,4), (-1,-2,-3), (2,2,2))]
    body = [Box((0,9), (-3,-4,-3), (6,8,6))]
    if variant == "cold":
        head.append(Box((44,0), (-3,-7,-2.015), (6,3,4)))
        body.append(Box((38,9), (0,3,-1), (0,3,5)))
    return {
        "head": Joint((0,15,-4), tuple(head)), "body": Joint((0,16,0), tuple(body), FLAT),
        "right_leg": Joint((-2,19,1), (Box((26,0), (-1,0,-3), (3,5,3)),)),
        "left_leg": Joint((1,19,1), (Box((26,0), (-1,0,-3), (3,5,3)),)),
        "right_wing": Joint((-4,13,0), (Box((24,13), (0,0,-3), (1,4,6)),)),
        "left_wing": Joint((4,13,0), (Box((24,13), (-1,0,-3), (1,4,6)),)),
    }


def humanoid(kind, baby):
    if baby:
        return {
            "body": Joint((0,17.5,0), (Box((16,16), (-2,-2.5,-1), (4,5,2)),)),
            "head": Joint((0,15.25,0), (Box((3,3), (-3,-6.25,-3), (6,6,6)),
                                        Box((35,3), (-3,-6.15,-3), (6,6,6), .25))),
            "right_arm": Joint((-3,15.5,0), (Box((36,16), (-1,-.5,-1), (2,5,2)),)),
            "left_arm": Joint((3,15.5,0), (Box((28,16), (-1,-.5,-1), (2,5,2)),)),
            "right_leg": Joint((-1,20,0), (Box((8,16), (-1,0,-1), (2,4,2)),)),
            "left_leg": Joint((1,20,0), (Box((0,16), (-1,0,-1), (2,4,2)),)),
        }
    tall = kind == "enderman"
    broad = kind == "zombie"
    head = [Box((0,0), (-4,-8,-4), (8,8,8))]
    if broad or tall:
        head.append(Box((0,16) if tall else (32,0), (-4,-8,-4), (8,8,8), -.5 if tall else .5))
    joints = {"head": Joint((0,-13 if tall else 0,0), tuple(head)),
              "body": Joint((0,-14 if tall else 0,0), (Box((32 if tall else 16,16), (-4,0,-2), (8,12,4)),))}
    side = 4 if broad else 2
    size = (side, 30 if tall else 12, side)
    for sign, label in ((-1,"right"), (1,"left")):
        x = -3 if broad and sign<0 else -1
        joints[label+"_arm"] = Joint((sign*5,-12 if tall else 2,0), (
            Box((56,0) if tall else (40,16), (x,-2,-side/2), size, mirror=sign>0),))
        joints[label+"_leg"] = Joint((sign*(1.9 if broad else 2),-5 if tall else 12,0), (
            Box((56,0) if tall else (0,16), (-side/2,0,-side/2), size, mirror=sign>0),))
    return joints


def shape(kind, variant="temperate", baby=False, sheared=False):
    if kind in HUMANOID:
        return humanoid(kind, baby and kind=="zombie")
    if kind == "sheep":
        return sheep(sheared, baby)
    if kind in FARM:
        return {"cow":cow, "pig":pig, "chicken":chicken}[kind](variant, baby)
    if kind == "creeper":
        joints = {"head": Joint((0,6,0), (Box((0,0), (-4,-8,-4), (8,8,8)),)),
                  "body": Joint((0,6,0), (Box((16,16), (-4,0,-2), (8,12,4)),))}
        legs(joints, 2, 4, -4, 6)
        return joints
    if kind != "spider":
        raise ValueError("Espèce inconnue.")
    joints = {"head": Joint((0,15,-3), (Box((32,4), (-4,-4,-8), (8,8,8)),)),
              "body": Joint((0,15,0), (Box((0,0), (-3,-3,-3), (6,6,6)),)),
              "abdomen": Joint((0,15,9), (Box((0,12), (-5,-4,-6), (10,8,12)),))}
    for i, part in enumerate(("hind", "middle_hind", "middle_front", "front")):
        for sign, side in ((-1,"right"), (1,"left")):
            angles = (0, sign*(pi/4 if i in (0,3) else .58119464), sign*(2,1,-1,-2)[i]*pi/8)
            joints[side+"_"+part+"_leg"] = Joint((4*sign,15,2-i), (
                Box((18,0), (-15 if sign<0 else -1,-1,-1), (16,2,2), mirror=sign>0),), angles)
    return joints
