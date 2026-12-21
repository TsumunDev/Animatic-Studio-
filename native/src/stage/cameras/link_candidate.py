"""Link a verified compact take as a hidden terrain candidate in the open set.

Open a saved working .blend one folder below the Animatic Studio project. From the
Blender Python Console, load this file with runpy.run_path and call the returned
link_candidate function with bpy.context.scene, the absolute source .blend
path, and its reviewed SHA-256 digest. Save the working file to keep the link.
"""

import hashlib
import json
import os
import re
from pathlib import Path

import bpy


_CANDIDATE_SCHEMA = "geonexis_terrain_candidate"
_CANDIDATE_DIGEST = "geonexis_terrain_sha256"
_CANDIDATE_PLAN = "geonexis_terrain_plan"
_CANDIDATE_SOURCE = "geonexis_terrain_source"
_CANDIDATE_ROOTS = tuple(
    (f"{brand} Background", f"{brand} Foreground") for brand in ("Animatic Studio", "Geonexis")
)
_CANDIDATE_HEX = re.compile(r"[0-9a-f]{64}")
_CANDIDATE_MAX_BYTES = 8 * 1024**3


def _candidate_require(condition, message):
    if not condition:
        raise ValueError(message)


def _candidate_working_file(scene, digest):
    _candidate_require(
        isinstance(digest, str) and _CANDIDATE_HEX.fullmatch(digest),
        "Expected a reviewed lowercase SHA-256 digest",
    )
    _candidate_require(
        bpy.data.filepath and scene == bpy.context.scene and scene.get("geonexis_compact") == 1
        and any(all(scene.collection.children.get(name) is not None
                    and scene.collection.children[name].library is None for name in pair)
                for pair in _CANDIDATE_ROOTS),
        "Open a saved compact working copy with local terrain roots",
    )
    return Path(bpy.data.filepath).resolve(strict=True)


def _candidate_source(work, source, digest, scene):
    file = Path(source)
    _candidate_require(file.is_absolute(), "Expected an absolute take path")
    file = file.resolve(strict=True)
    plan = file.parent.name
    expected = work.parent.parent / "takes" / plan / "scene.blend"
    _candidate_require(
        _CANDIDATE_HEX.fullmatch(plan) and file == expected and file.is_file()
        and work.parent != expected.parent and not work.samefile(file),
        "The candidate must be a separate published take from the working copy's project",
    )
    manifest_path = file.with_name("manifest.json")
    _candidate_require(manifest_path.resolve(strict=True) == manifest_path, "Invalid take manifest path")
    with manifest_path.open("rb") as stream:
        raw = stream.read(32 * 1024 + 1)
    _candidate_require(len(raw) <= 32 * 1024, "Take manifest exceeds 32 KiB")
    manifest = json.loads(raw)
    _candidate_require(
        manifest.get("schema") == "geonexis-take-v1" and manifest.get("plan_id") == plan
        and manifest.get("blend") == f"takes/{plan}/scene.blend" and manifest.get("sha256") == digest
        and manifest.get("origin") == list(scene.get("geonexis_world_origin_xyz", []))
        and len(manifest["origin"]) == 3 and all(type(value) is int for value in manifest["origin"]),
        "Take manifest, digest, or terrain origin differs from the working copy",
    )
    return file, plan, manifest


def _candidate_fingerprint(stat):
    return (stat.st_dev, stat.st_ino, stat.st_size, stat.st_mtime_ns, stat.st_ctime_ns)


def _candidate_check_sha(file, digest, manifest):
    # Stream the take. The explicit read budget also applies if a writer appends.
    with file.open("rb") as stream:
        start = _candidate_fingerprint(os.fstat(stream.fileno()))
        size = start[2]
        _candidate_require(
            0 < size <= _CANDIDATE_MAX_BYTES and size == manifest.get("bytes"), "Unexpected take size"
        )
        checksum = hashlib.sha256()
        remaining = size
        while remaining:
            data = stream.read(min(4 * 1024**2, remaining))
            _candidate_require(data, "Take changed while checking the digest")
            remaining -= len(data)
            checksum.update(data)
        _candidate_require(
            _candidate_fingerprint(os.fstat(stream.fileno())) == start and checksum.hexdigest() == digest,
            "Take changed or its digest does not match",
        )


def _candidate_check_roots(roots, expected_path):
    _candidate_require(
        len(roots) == 2 and all(roots)
        and any({root.name for root in roots} == set(pair) for pair in _CANDIDATE_ROOTS),
        "Both named compact terrain collections must survive the link",
    )
    library = roots[0].library
    _candidate_require(
        library is not None and library.filepath.replace("\\", "/") == expected_path
        and all(root.library == library and not root.is_missing for root in roots),
        "Terrain collections must link to the project-relative take",
    )
    meshes = [obj for root in roots for obj in root.all_objects]
    _candidate_require(
        meshes and all(obj.library == library and obj.type == "MESH" and not obj.is_missing for obj in meshes),
        "Linked terrain is missing or contains objects outside the compact terrain",
    )


def link_candidate(scene, source, digest, *, preserve_existing=False):
    """Link the checked source collections once, leaving the working terrain active."""
    work = _candidate_working_file(scene, digest)
    source, plan, manifest = _candidate_source(work, source, digest, scene)
    relative = f"//../takes/{plan}/scene.blend"
    if any(group.get(_CANDIDATE_DIGEST) == digest for group in scene.collection.children):
        candidate = verify_candidate(scene, digest, require_hidden=not preserve_existing)
        _candidate_require(candidate[_CANDIDATE_PLAN] == plan, "Digest already linked from a different take")
        return candidate
    fingerprint = _candidate_fingerprint(source.stat())
    _candidate_check_sha(source, digest, manifest)
    with bpy.data.libraries.load(str(source), link=True, relative=True) as (available, linked):
        names = next((pair for pair in _CANDIDATE_ROOTS if all(name in available.collections for name in pair)), None)
        _candidate_require(
            names is not None and not available.libraries,
            "Expected a self-contained compact terrain take",
        )
        linked.collections = list(names)
    _candidate_require(_candidate_fingerprint(source.stat()) == fingerprint, "Take changed during linking")
    _candidate_check_roots(linked.collections, relative)
    candidate = bpy.data.collections.new(f"Animatic Studio · Terrain candidat {plan[:12]}")
    candidate[_CANDIDATE_SCHEMA] = 1
    candidate[_CANDIDATE_DIGEST] = digest
    candidate[_CANDIDATE_PLAN] = plan
    candidate[_CANDIDATE_SOURCE] = relative
    candidate.hide_render = True
    candidate.hide_viewport = True
    for root in linked.collections:
        candidate.children.link(root)
    scene.collection.children.link(candidate)
    return candidate


def verify_candidate(scene, digest, *, require_hidden=True):
    """Verify provenance and link resolution after reopening a working copy."""
    work = _candidate_working_file(scene, digest)
    candidates = [group for group in scene.collection.children if group.get(_CANDIDATE_DIGEST) == digest]
    _candidate_require(len(candidates) == 1, "Missing or duplicate linked terrain candidate")
    candidate = candidates[0]
    plan = candidate.get(_CANDIDATE_PLAN)
    _candidate_require(isinstance(plan, str) and _CANDIDATE_HEX.fullmatch(plan), "Invalid terrain candidate plan")
    relative = f"//../takes/{plan}/scene.blend"
    _candidate_require(
        candidate.library is None and candidate.get(_CANDIDATE_SCHEMA) == 1
        and candidate.get(_CANDIDATE_SOURCE) == relative and not candidate.objects
        and (not require_hidden or (candidate.hide_viewport and candidate.hide_render)),
        "Terrain candidate did not remain isolated and hidden",
    )
    _candidate_check_roots(list(candidate.children), relative)
    source, _, manifest = _candidate_source(work, bpy.path.abspath(relative), digest, scene)
    _candidate_check_sha(source, digest, manifest)
    return candidate
