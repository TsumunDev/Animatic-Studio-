"""Resume a selected stage file in a new revision and keep its Blender edits."""

import json
import re
from pathlib import Path

import bpy


_WORK_SCOPE = "geonexis_working_location_v1"
_WORK_PARENT = "geonexis_working_parent"
_WORK_PARENT_SHA = "geonexis_working_parent_sha256"
_WORK_TERRAIN = "geonexis_working_terrain_sha256"
_WORK_LIBRARY = re.compile(r"//\.\./takes/([0-9a-f]{64})/scene\.blend")


def working_location(registry):
    with Path(registry).open("rb") as stream:
        raw = stream.read(256 * 1024 + 1)
    if len(raw) > 256 * 1024:
        raise ValueError("Camera registry exceeds 256 KiB")
    record = json.loads(raw)
    if record.get("version") != 1:
        raise ValueError("Unsupported camera registry version")
    scope = record["scope"]
    keys = ("world", "dimension", "series", "location")
    if any(not isinstance(scope.get(key), str) for key in keys):
        raise ValueError("Invalid working location")
    return json.dumps([scope[key] for key in keys], ensure_ascii=False)


def _work_dependencies(work, origin):
    # Inspect the blend header before opening. Upstream libraries must be
    # compact takes in this project, never a network path or arbitrary file.
    with bpy.data.libraries.load(str(work)) as (source, _):
        dependencies = [(record.filepath, record.is_archive) for record in source.libraries]
    if len(dependencies) > 64:
        raise ValueError("Too many prior terrain revisions")
    for path, is_archive in dependencies:
        match = _WORK_LIBRARY.fullmatch(path.replace("\\", "/"))
        if is_archive or not match:
            raise ValueError("Working scene contains an external Blender library")
        plan = match.group(1)
        file = work.parent.parent / "takes" / plan / "scene.blend"
        manifest_path = file.with_name("manifest.json")
        if manifest_path.resolve(strict=True) != manifest_path:
            raise ValueError("Invalid Blender library manifest")
        with manifest_path.open("rb") as stream:
            raw = stream.read(32 * 1024 + 1)
        if len(raw) > 32 * 1024:
            raise ValueError("Take manifest exceeds 32 KiB")
        digest = json.loads(raw).get("sha256")
        if not isinstance(digest, str) or not _CANDIDATE_HEX.fullmatch(digest):
            raise ValueError("Missing linked take digest")
        checked, _, manifest = _candidate_source(
            work, file, digest, {"geonexis_world_origin_xyz": origin}
        )
        _candidate_check_sha(checked, digest, manifest)
        with bpy.data.libraries.load(str(checked)) as (linked, _):
            if linked.libraries:
                raise ValueError("A compact terrain take contains an external library")


def _work_save(target):
    bpy.context.preferences.filepaths.save_version = 0
    if "FINISHED" not in bpy.ops.wm.save_as_mainfile(filepath=str(target), relative_remap=False):
        raise RuntimeError("Cannot save the new working copy")


def _work_open(path):
    if "FINISHED" not in bpy.ops.wm.open_mainfile(filepath=str(path), load_ui=True, use_scripts=False):
        raise RuntimeError("Cannot open the working copy")
    return bpy.context.scene


def resume_working_copy(registry, target, source, digest, base, base_digest, origin):
    work = Path(base)
    output = Path(target)
    if output.exists():
        raise ValueError("New working copy already exists")
    if work.parent.parent != output.parent.parent or not _CANDIDATE_HEX.fullmatch(base_digest):
        raise ValueError("Working copies must be siblings in the same project")
    # These bytes belong to the explicit selection pinned by the desktop.
    fingerprint = _candidate_fingerprint(work.stat())
    _candidate_check_sha(work, base_digest, {"bytes": fingerprint[2]})
    _work_dependencies(work, origin)
    scene = _work_open(work)
    if _candidate_fingerprint(work.stat()) != fingerprint:
        raise ValueError("Working copy changed during opening")
    if list(scene.get("geonexis_world_origin_xyz", [])) != origin:
        raise ValueError("Working copy and candidate terrain use different origins")
    scope = working_location(registry)
    if scene.get(_WORK_SCOPE, scope) != scope:
        raise ValueError("Working copy and its camera registry identify different locations")
    _candidate_working_file(scene, digest)
    scene[_WORK_SCOPE] = scope
    scene[_WORK_PARENT] = work.parent.name
    scene[_WORK_PARENT_SHA] = base_digest
    scene[_WORK_TERRAIN] = digest
    _work_save(output)
    candidate = link_candidate(scene, source, digest, preserve_existing=True)
    visible = (candidate.hide_viewport, candidate.hide_render)
    _work_save(output)
    reopened = _work_open(output)
    if reopened.get(_WORK_SCOPE) != scope or reopened.get(_WORK_PARENT_SHA) != base_digest:
        raise ValueError("Working-copy continuity metadata missing after reopening")
    checked = verify_candidate(reopened, digest, require_hidden=False)
    if (checked.hide_viewport, checked.hide_render) != visible:
        raise ValueError("Candidate visibility changed during reopening")
