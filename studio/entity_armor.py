"""Java humanoid equipment nets, shell edges and wooden stand anatomy.

All sizes, pivot locations and texture rectangles below are in model pixels.
Minecraft model depth is Blender Y. Heights are measured from the foot plate.
"""
from array import array

PIVOTS = {
    "body": (0, 0, 24), "head": (0, 0, 24),
    "left_arm": (5.5, 0, 22), "right_arm": (-5.5, 0, 22),
    "left_leg": (2.5, 0, 12.5), "right_leg": (-2.5, 0, 12.5),
}
# (centre relative to the joint, width/depth/height, upper left of unfolded net)
WOOD = {
    "head": [((0, 0, 3.5), (2, 2, 7), (0, 0))],
    "body": [((0, 0, -1.5), (12, 3, 3), (0, 26)),
             ((-2, 0, -6.5), (2, 2, 7), (16, 0)),
             ((2, 0, -6.5), (2, 2, 7), (48, 16)),
             ((0, 0, -11), (8, 2, 2), (0, 48))],
    "right_arm": [((-0.5, 0, -4), (2, 2, 12), (24, 0))],
    "left_arm": [((0.5, 0, -4), (2, 2, 12), (32, 16))],
    "right_leg": [((0, 0, -6), (2, 2, 11), (40, 16))],
    "left_leg": [((0, 0, -6), (2, 2, 11), (8, 0))],
    "base": [((0, 0, 0.5), (12, 12, 1), (0, 32))],
}

# Use independent exterior dimensions and UV rectangles. Outer wear shares
# the legs with the inner layer but has deeper toes and a wider cuff.
_HEAD = ((8, 8, 8), (0, 0))
_TORSO = ((8, 4, 12), (16, 16))
_ARM = ((4, 4, 12), (40, 16))
_LEG = ((4, 4, 12), (0, 16))
SLOTS = {
    "head": ("helmet", [("head", (0, 0, 4), (10, 10, 10), _HEAD)]),
    "chest": ("chestplate", [
        ("body", (0, 0, -6), (10, 6, 14), _TORSO),
        ("left_arm", (1.3, 0, -4), (5.7, 6.1, 14), _ARM),
        ("right_arm", (-1.3, 0, -4), (5.7, 6.1, 14), _ARM)]),
    "legs": ("leggings", [
        ("body", (0, 0, -6), (9, 5, 13), _TORSO),
        ("left_leg", (0, 0, -6), (4.8, 4.9, 12.8), _LEG),
        ("right_leg", (0, 0, -6), (4.8, 4.9, 12.8), _LEG)]),
    "feet": ("boots", [
        ("left_leg", (0.25, -0.6, -5.15), (5.4, 6.5, 12.7), _LEG),
        ("right_leg", (-0.25, -0.6, -5.15), (5.4, 6.5, 12.7), _LEG)]),
}


def blocks(v):
    return tuple(x / 16 for x in v)


def panels(size, net, mirror=False):
    """Emit outward-facing quads and atlas bounds in top-left pixel coordinates."""
    (w, d, h), (u, v) = net
    x, y, z = (s / 2 for s in size)
    corners = ((-x, -y, -z), (x, -y, -z), (x, y, -z), (-x, y, -z),
               (-x, -y, z), (x, -y, z), (x, y, z), (-x, y, z))
    for ids, left, top, width, height in (
        ((0, 1, 5, 4), d, d, w, h), ((1, 2, 6, 5), d+w, d, d, h),
        ((2, 3, 7, 6), d+w+d, d, w, h), ((3, 0, 4, 7), 0, d, d, h),
        ((4, 5, 6, 7), d, 0, w, d), ((3, 2, 1, 0), d+w, 0, w, d),
    ):
        verts = tuple(corners[i] for i in ids)
        if mirror:
            verts = tuple((-a, b, c) for a, b, c in verts)
        yield verts, u+left, v+top, width, height


def timber(part, mat):
    for center, size, offset in WOOD[part]:
        for corners, u, v, w, h in panels(size, (size, offset)):
            uv = tuple((x/64, 1-y/64) for x, y in ((u,v+h), (u+w,v+h), (u+w,v), (u,v)))
            yield tuple(blocks(tuple(a+b for a,b in zip(pt, center))) for pt in corners), uv, mat


def coverage(image):
    """Read alpha once per layer. Keep nonstandard atlases as textured planes."""
    width, height = image.size
    if width != 2*height or width % 64 or width > 256:
        return None
    scale = width // 64
    pixels = array("f", [0.]) * (width*height*4)
    image.pixels.foreach_get(pixels)
    return {(x//scale, 31-y//scale) for y in range(height) for x in range(width)
            if pixels[4*(y*width+x)+3] >= 0.5}


def shell(size, net, mirror, mat, mask, layer):
    """Cut out transparent cells, then give exposed silhouettes a recessed lip."""
    size = tuple(s + layer*0.044 for s in size)
    # Cancel pairs of edges where two atlas panels meet. Round only the
    # dictionary key, preserving the original points for UV interpolation.
    edges = {}
    for corners, u, v, w, h in panels(size, net, mirror):
        a,b,_,d = corners

        def point(x, y):
            return blocks(tuple(p + x/w*(q-p) + (1-y/h)*(r-p) for p,q,r in zip(a,b,d)))

        def uv(x, y):
            return ((u+x)/64, 1-(v+y)/32)

        def covered(x, y):
            return 0 <= x < w and 0 <= y < h and (mask is None or (u+x, v+y) in mask)

        # Merge solid rows into rectangles while retaining per-pixel border edges.
        cells = {(x,y) for y in range(h) for x in range(w) if covered(x,y)}
        if not layer and mask is not None:
            for x,y in sorted(cells):
                sides = (((x,y+1),(x+1,y+1),(x,y+1)), ((x+1,y+1),(x+1,y),(x+1,y)),
                         ((x+1,y),(x,y),(x,y-1)), ((x,y),(x,y+1),(x-1,y)))
                for start,end,adjacent in sides:
                    if adjacent in cells:
                        continue
                    p,q = point(*start),point(*end)
                    key = tuple(sorted(tuple(round(c,6) for c in pt) for pt in (p,q)))
                    if key in edges:
                        del edges[key]
                    else:
                        edges[key] = (p,q,uv(x+0.5,y+0.5))
        while cells:
            x,y = min(cells, key=lambda cell: (cell[1], cell[0]))
            right, bottom = x+1, y+1
            while (right,y) in cells:
                right += 1
            while all((col,bottom) in cells for col in range(x,right)):
                bottom += 1
            cells.difference_update((col,row) for col in range(x,right) for row in range(y,bottom))
            rect = ((x,bottom),(right,bottom),(right,y),(x,y))
            if mirror:
                rect = rect[::-1]
            yield tuple(point(*p) for p in rect), tuple(uv(*p) for p in rect), mat
    for p,q,texel in edges.values():
        def inset(pt):
            return tuple(c*(1-0.85/s) for c,s in zip(pt,size))
        rim = (q,p,inset(p),inset(q))
        yield rim[::-1] if mirror else rim, (texel,)*4, mat
