"""Run against the packaged studio and a closed Vallée fixture. Never open the source in the GUI."""
from contextlib import ExitStack
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

from mcp_contract import EXPECTED_VERSION, STUDIO_TOOLS, request, start_project


def check_scope(exe, output):
    env = dict(os.environ, GEONEXIS_PROFILE=str(output / "unshared"))
    base = [exe, "--mcp", "--studio"]
    for extra in (["--edit"], ["--allow-export"], ["--project", str(output)], ["--world", str(output)],
                  ["--register"], ["--pipeline", "blocked"], ["--blender", "blocked"]):
        result = subprocess.run(base + extra, input=b"", env=env, capture_output=True, timeout=5)
        assert result.returncode == 2, extra
    methods = [("initialize", {}), ("tools/list", {})]
    pose_request = dict(session="unshared", share_id=1, scope="a" * 64, cut_revision=0,
                   head=0, actor_id=1)
    methods += [("tools/call", dict(name=name, arguments=args)) for name, args in (
        ("scene_context", {}), ("scene_context", {"path": "denied"}), ("project_state", {}),
        ("draft", {}), ("export", {}), ("propose_camera", {}), ("list_cameras", {}),
        ("list_cameras", {"path": "denied"}), ("scene_dependencies", {}),
        ("scene_dependencies", {"path": "denied"}), ("preview_frame", {}), ("list_shots", {}),
        ("preview_frame", {"path": "denied"}), ("list_shots", {"path": "denied"}),
        ("list_actors", {}), ("list_actors", {"path": "denied"}),
        ("propose_shot_group", {}), ("propose_shot_group", {"path": "denied"}),
        ("propose_shot", {}), ("propose_shot", {"path": "denied", "roll": 8}),
        ("propose_pose", dict(pose_request, pose=dict(position=[0, 0, 0], yaw=25))),
        ("propose_pose", dict(pose_request, articulation=dict(rig_id="b" * 64,
                                                        rotations=[[0, [0, 0, 25]]]))))]
    payload = b"".join(request(i, method, params) for i, (method, params) in enumerate(methods, 1))
    output_bytes = subprocess.check_output(base, input=payload, env=env, timeout=10)
    replies = [json.loads(line) for line in output_bytes.splitlines()]
    assert [reply["id"] for reply in replies] == list(range(1, len(methods) + 1))
    assert replies[0]["result"]["serverInfo"]["version"] == EXPECTED_VERSION
    advertised = replies[1]["result"]["tools"]
    assert sorted(t["name"] for t in advertised) == STUDIO_TOOLS
    tools = {t["name"]: t["inputSchema"] for t in advertised}
    group = tools["propose_shot_group"]
    assert group["additionalProperties"] is False
    assert "share_id" in tools["propose_camera"]["required"]
    assert {"share_id", "actor_ids", "cut_revision", "request_id"} <= set(group["required"])
    options = group["properties"]["alternatives"]
    assert options["maxItems"] == 3 and not options["items"]["additionalProperties"]
    edits = options["items"]["properties"]["shots"]
    assert edits["maxItems"] == 4 and not edits["items"]["additionalProperties"]
    assert set(edits["items"]["properties"]) == {"shot_id", "camera_id", "motion", "remove_motion"}
    shot = tools["propose_shot"]
    assert shot["additionalProperties"] is False
    assert "share_id" in shot["required"] and "cut_revision" in shot["required"]
    pose = tools["propose_pose"]
    assert pose["anyOf"] == [{"required": ["pose"]}, {"required": ["articulation"]}]
    assert pose["properties"]["articulation"]["properties"]["rotations"]["maxItems"] == 24
    context = replies[2]["result"]["structuredContent"]
    assert context["live_status"] == "not_shared" and context["live"] is None and "saved" not in context
    assert all("error" in r or r["result"].get("isError") for r in replies[3:])
    print("GX_STUDIO_SCOPE_PASS")


def check(exe, fixture, output):
    output.mkdir()
    check_scope(exe, output)
    project = output / "Vallée"
    project.mkdir()
    for path in fixture.iterdir():
        if path.is_file() and not path.is_symlink() and path.suffix in (".json", ".png", ".lock"):
            shutil.copyfile(path, project / path.name)
    def hashes():
        return {p.name: sha256(p.read_bytes()).digest() for p in project.glob("*.json")}
    before = hashes()
    env = dict(os.environ, GEONEXIS_PROFILE=str(output / "profile"))
    for name in ("GEONEXIS_BIN", "GEONEXIS_PIPELINE", "GEONEXIS_PYTHON", "GX_STAGE_PNG", "GX_HOME_PNG"):
        env.pop(name, None)
    with ExitStack() as stack:
        read = start_project(stack, exe, project, env, False)
        edit = start_project(stack, exe, project, env, True)
        ctx = read("scene_context")
        assert ctx["live_status"] == "unavailable"
        assert ctx["saved"]["head"] == 184 and ctx["saved"]["duration"] == 432
        assert ctx["saved"]["cast_shadow"] == 100
        read("scene_context", reject=True, path="../")
        shot = output / "stage.png"
        with subprocess.Popen([exe, "--project", project, "--stage"], env=dict(env, GX_STAGE_PNG=str(shot))) as app:
            try:
                for _ in range(500):
                    ctx = read("scene_context")
                    if ctx["live_status"] == "live" or app.poll() is not None:
                        break
                    time.sleep(.08)
                assert ctx["live_status"] == "live", ctx["live_status"]
                live = ctx["live"]
                s = live["scene"]
                assert s["head"] == 184 and s["selected_item"] and s["shot"]["start"] == 168
                c = s["selected_camera"]
                args = dict(session=live["session"], scope=s["scope"], rig_revision=s["rig_revision"],
                            camera_id=c["id"], view=dict(c["view"], yaw=35.0))
                read("propose_camera", reject=True, **args)
                for bad in (dict(session="other"), dict(scope="other"), dict(rig_revision=999),
                            dict(view=dict(args["view"], pitch=100)), dict(camera_id=99)):
                    edit("propose_camera", reject=True, **(args | bad))
                a = edit("propose_camera", **args)
                assert a == edit("propose_camera", **args)
                b = edit("propose_camera", **(args | dict(view=dict(c["view"], yaw=-52.0))))
                assert a != b
                print("live", live["age_ms"], "ms, frame", s["head"], "shot", s["shot"]["id"],
                      "camera", c["id"], "monitor", s["monitor"]["id"], "items", len(s["items"]))
                assert app.wait(timeout=45) == 0 and shot.is_file()
            finally:
                if app.poll() is None:
                    app.terminate()
        assert read("scene_context")["live_status"] == "unavailable"
        assert before == hashes()
        inbox = next((output / "profile").rglob("camera-inbox-v1.json"))
        assert len(json.loads(inbox.read_bytes())) == 2
    print("GX_CONTEXT_PASS")


if __name__ == "__main__":
    check(*(Path(arg).resolve() for arg in sys.argv[1:4]))
