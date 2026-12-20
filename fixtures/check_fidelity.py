#!/usr/bin/env python3
"""Exercise Geonexis and reopen the saved .blend files on synthetic input only."""
import argparse
import json
import math
import os
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from generate_fidelity import CASES, generate

ROOT = Path(__file__).resolve().parents[1]
EPS = 1e-6


def expect(condition, message):
    if not condition:
        raise AssertionError(message)


def verify_close(actual, expected, message):
    expect(len(actual) == len(expected) and all(
        math.isclose(value, target, rel_tol=0, abs_tol=EPS)
        for value, target in zip(actual, expected)), f"{message}: {actual} != {expected}")


def geometry_bounds(faces):
    points = [p for vertices, _, _ in faces for p in vertices]
    expect(points, "blender rendered an empty selection")
    return tuple(min(p[i] for p in points) for i in range(3)) + tuple(
        max(p[i] for p in points) for i in range(3))


def surface_material_alpha(material):
    """Report PNG alpha wired into a shader that actually reaches Material Output."""
    if material is None or not material.use_nodes:
        return False
    links = [(link.from_socket, link.to_socket) for link in material.node_tree.links if link.is_valid]
    authored_alpha = [(src, dst) for src, dst in links if (
        src.node.type == "TEX_IMAGE" and src.name == "Alpha"
        and dst.node.type == "BSDF_PRINCIPLED" and dst.name == "Alpha")]
    for _, first in authored_alpha:
        frontier = [first.node]
        visited = set()
        while frontier:
            node = frontier.pop()
            if node in visited:
                continue
            visited.add(node)
            if node.type == "OUTPUT_MATERIAL" and node.is_active_output:
                return True
            frontier.extend(dst.node for src, dst in links if src.node == node)
    return False


def verify_blend(expected_png):
    import bpy
    groups = {x: [] for x, _, _ in CASES}
    for obj in bpy.context.scene.objects:
        if obj.type != "MESH":
            continue
        mesh = obj.data
        uv_layer = mesh.uv_layers.active
        for polygon in mesh.polygons:
            points = [obj.matrix_world @ mesh.vertices[i].co for i in polygon.vertices]
            # Expected convention: Blender XYZ = (Minecraft X, -Minecraft Z, Minecraft Y).
            mc = [(p.x, p.z, -p.y) for p in points]
            owners = [x for x in groups if all(x - EPS <= p[0] <= x + 1 + EPS for p in mc)]
            expect(len(owners) == 1, f"unexpected face outside or between fixture blocks: {mc}")
            uvs = [tuple(uv_layer.data[i].uv) for i in polygon.loop_indices] if uv_layer else []
            material = (obj.material_slots[polygon.material_index].material
                        if polygon.material_index < len(obj.material_slots) else None)
            groups[owners[0]].append((mc, uvs, material))

    verify_close(geometry_bounds(groups[1]), (1, 2, 2, 2, 2.5, 3), "bottom slab silhouette")
    verify_close(geometry_bounds(groups[3]), (3, 2.5, 2, 4, 3, 3), "top slab silhouette")
    for x, lo, hi in [(5, 2, 2.5), (7, 2.5, 3)]:
        verify_close(geometry_bounds(groups[x]), (x, 2, 2, x+1, 3, 3), "stair extent")
        upper_vertices = [p for vertices, _, _ in groups[x] for p in vertices if p[1] > 2.5+EPS]
        expect(upper_vertices, "stair upper step absent")
        verify_close((min(p[2] for p in upper_vertices), max(p[2] for p in upper_vertices)),
                     (lo, hi), f"stair y-rotation at x={x}")
    verify_close(geometry_bounds(groups[9]), (9.375, 2, 2.375, 10, 3, 2.625), "post + east arm")
    verify_close(geometry_bounds(groups[11]), (11.375, 2, 2.375, 11.625, 3, 2.625), "post alone")

    uv_by_corner = {
        (round(point[0]), round(point[2])): (round(uv[0], 5), round(uv[1], 5))
        for vertices, uvs, _ in groups[1]
        if all(math.isclose(point[1], 2.5, abs_tol=EPS) for point in vertices)
        for point, uv in zip(vertices, uvs)
    }
    # Top face with [2,3,14,9] image UV and rotation=90. A corner-to-corner
    # association detects wrong winding/rotation, not just the right UV range.
    expected_uv = {(1, 2): (0.125, 0.4375), (1, 3): (0.875, 0.4375),
                   (2, 3): (0.875, 0.8125), (2, 2): (0.125, 0.8125)}
    expect(uv_by_corner == expected_uv,
           f"asymmetric slab UV subrectangle, V flip or quarter turn lost: {uv_by_corner}")

    verify_close(geometry_bounds(groups[13]), (13, 2, 2, 14, 3, 3), "glass shape")
    ghost_mats = {material for _, _, material in groups[13]}
    expect(None not in ghost_mats and all(m.use_nodes for m in ghost_mats),
           "glass missing node materials")
    images = {node.image for m in ghost_mats for node in m.node_tree.nodes
              if node.type == "TEX_IMAGE" and node.image is not None}
    expect(any(image.packed_file and bytes(image.packed_file.data) == expected_png for image in images),
           "glass material does not use a self-contained PNG from the expected pack")
    expect(all(surface_material_alpha(m) for m in ghost_mats),
           "glass PNG alpha is not wired to the active material surface")
    # Render tint claim stays separate: a preserved tint index is not biome-aware tint.
    tinted_top = {material for vertices, _, material in groups[13]
                  if all(math.isclose(p[1], 3, abs_tol=EPS) for p in vertices)}
    expect(tinted_top and ghost_mats - tinted_top and len(tinted_top) == 1,
           "tintindex did not create its own glass top material")
    tint_material = next(iter(tinted_top))
    links = tint_material.node_tree.links
    expect(any(
        upstream.from_node.type == "TEX_IMAGE"
        and upstream.to_node.type == "MIX_RGB" and upstream.to_node.blend_type == "MULTIPLY"
        and any(downstream.from_node == upstream.to_node
                and downstream.to_node.type == "BSDF_PRINCIPLED"
                and downstream.to_socket.name == "Base Color" for downstream in links)
        for upstream in links
    ), "glass tint material does not multiply the texture before shading")
    print("GEONEXIS_FIDELITY " + json.dumps({
        "quads_by_x": {x: len(faces) for x, faces in groups.items()},
        "glass_top_material_distinct": bool(tinted_top and ghost_mats - tinted_top),
        "png_packed_and_alpha_linked": True,
    }), flush=True)


def run(command, environment=None):
    process = subprocess.run([str(arg) for arg in command], check=False, env=environment,
                             text=True, encoding="utf-8", errors="replace",
                             stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=180)
    if process.returncode:
        raise RuntimeError(f"process failed ({process.returncode}): {process.args}\n{process.stdout}")
    return process.stdout


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--geonexis", required=True, type=Path)
    parser.add_argument("--blender", required=True, type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="geonexis-check-fidelity-") as directory:
        path = Path(directory)
        fixture = generate(path / "fixtures")
        env = os.environ | {"PYTHONDONTWRITEBYTECODE": "1"}
        # Also compare both palette dialects with the public bounded stream.
        strings = [run([args.geonexis.resolve(), "blocks", fixture / world, 0, 0, 0, 0], env)
                   for world in ("world", "world_lowercase")]
        expect(strings[0] == strings[1], "the two NBT palette spellings decode differently")
        png_path = Path("assets/geonexis_test/textures/block/ghost.png")
        results = []
        for output, world, assets, chosen in [
            ("base", "world", "base", "base"),
            ("overlay", "world_lowercase", "base.zip", "overlay"),
        ]:
            blend = path / f"{output}.blend"
            source = fixture / world / "region" / "r.0.0.mca"
            original = source.read_bytes()
            command = [sys.executable, ROOT / "studio" / "pipeline.py", fixture / world, blend, 0, 0, 0, 0,
                       "--geonexis", args.geonexis.resolve(), "--blender", args.blender,
                       "--assets", fixture / assets]
            if chosen == "overlay":
                command += ["--pack", fixture / "overlay.zip"]
            run(command, env)
            expect(source.read_bytes() == original, "conversion modified an input .mca file")
            # Import nothing from the production pipeline: independently inspect serialized scene data.
            lines = run([args.blender, "-b", "--factory-startup", blend, "--python-exit-code", 1,
                         "--python", Path(__file__).resolve(), "--", "--verify-blend",
                         fixture / chosen / png_path], env).splitlines()
            prefix = "GEONEXIS_FIDELITY "
            proofs = [json.loads(line[len(prefix):]) for line in lines if line.startswith(prefix)]
            expect(len(proofs) == 1, f"saved .blend did not emit exactly one independent check: {lines}")
            results.append(proofs[0])
        expect(results[0] == results[1], "texture-only overlay unexpectedly altered geometry or shader binding")
        print(json.dumps({"input": "original synthetic fixtures only", "base": results[0],
                          "texture_only_overlay": "reopened, content checked"}, indent=2))


if __name__ == "__main__":
    if "--verify-blend" in sys.argv:
        verify_blend(Path(sys.argv[sys.argv.index("--verify-blend")+1]).read_bytes())
    else:
        main()
