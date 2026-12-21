"""Independent checker for Animatic Studio' integer, axis-aligned OBJ subset (stdlib only)."""
import argparse
from array import array
from collections import Counter
import hashlib
import json
from pathlib import Path


def inspect(path, exact=False):
    coords, faces, area = array("q"), 0, 0
    bounds = None
    content = hashlib.sha256()
    by_axis_material = Counter()
    cells = set() if exact else None
    material = None
    with Path(path).open("rb") as stream:
        for i, line in enumerate(stream, 1):
            content.update(line)
            fields = line.split()
            if not fields:
                continue
            if fields[:2] == [b"#", b"geonexis:material"]:
                material = int(fields[2])
            if fields[0] == b"v":
                assert len(fields) == 4, (i, "unexpected vertex")
                pt = tuple(map(int, fields[1:]))
                coords.extend(pt)
                if bounds is None:
                    bounds = [list(pt), list(pt)]
                else:
                    for k in range(3):
                        bounds[0][k] = min(bounds[0][k], pt[k])
                        bounds[1][k] = max(bounds[1][k], pt[k])
            elif fields[0] == b"f":
                assert len(fields) == 5, (i, "not a quad")
                indices = tuple(map(int, fields[1:]))
                assert all(1 <= n <= len(coords) // 3 for n in indices), (i, "bad reference")
                p = [coords[3 * n - 3:3 * n] for n in indices]
                edges = [tuple(p[(j+1) % 4][k] - p[j][k] for k in range(3)) for j in range(4)]
                assert all(sum(x != 0 for x in e) == 1 for e in edges), (i, "not axial")
                a, b, c, d = edges
                assert all(a[k] == -c[k] and b[k] == -d[k] for k in range(3)), (i, "not rectangular")
                cross = (a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0])
                assert sum(n != 0 for n in cross) == 1, (i, "degenerate")
                axis = next(k for k in range(3) if cross[k])
                sign = 1 if cross[axis] > 0 else -1
                assert material is not None, (i, "missing material id")
                by_axis_material[f"{material}:{axis}:{sign}"] += abs(cross[axis])
                faces += 1
                area += abs(cross[axis])
                if cells is not None:
                    if area > 250000:
                        raise ValueError("--exact-surface limited to 250,000 unit faces; choose a smaller crop")
                    u, v = [k for k in range(3) if k != axis]
                    for x in range(min(q[u] for q in p), max(q[u] for q in p)):
                        for y in range(min(q[v] for q in p), max(q[v] for q in p)):
                            cell = (axis, sign, p[0][axis], x, y, material)
                            if cell in cells:
                                raise ValueError(f"{i}: duplicate oriented surface {cell}")
                            cells.add(cell)
    result = {"vertices": len(coords)//3, "quads": faces, "unit_face_area": area,
              "bounds_xyz": bounds, "area_by_material_axis_sign": dict(sorted(by_axis_material.items())),
              "obj_sha256": content.hexdigest(), "obj_bytes": Path(path).stat().st_size}
    if cells is not None:
        digest = hashlib.sha256()
        for cell in sorted(cells):
            digest.update((",".join(map(str, cell)) + "\n").encode("ascii"))
        result["oriented_unit_surface_sha256"] = digest.hexdigest()
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("obj", type=Path)
    parser.add_argument("--exact-surface", action="store_true")
    args = parser.parse_args()
    print(json.dumps(inspect(args.obj, args.exact_surface), indent=2))
