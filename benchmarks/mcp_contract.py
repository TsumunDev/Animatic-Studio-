"""Shared black-box expectations for the installed MCP server and its host."""
import json
import subprocess

EXPECTED_VERSION = "2.0.0-beta"
STUDIO_TOOLS = [
    "list_actors", "list_cameras", "list_shots", "preview_frame",
    "propose_camera", "propose_pose", "propose_shot", "propose_shot_group", "scene_context", "scene_dependencies",
]


def request(seq, method, params):
    message = dict(jsonrpc="2.0", id=seq, method=method, params=params)
    return (json.dumps(message) + "\n").encode()


def start_project(stack, exe, project, env, edit):
    p = stack.enter_context(subprocess.Popen(
        [exe, "--mcp", "--project", project] + (["--edit"] if edit else []),
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env))
    seq = 0

    def send(method, params):
        nonlocal seq
        seq += 1
        p.stdin.write(request(seq, method, params))
        p.stdin.flush()
        reply = json.loads(p.stdout.readline())
        assert reply["id"] == seq
        return reply

    def call(name, reject=False, **args):
        reply = send("tools/call", {"name": name, "arguments": args})
        if reject:
            assert "error" in reply or reply["result"].get("isError")
            return
        data = reply["result"]["structuredContent"]
        assert str(project) not in str(data)
        return data

    assert "error" in send("tools/list", {})
    info = send("initialize", {"protocolVersion": "2025-11-25", "clientInfo": {"name": "local-check", "version": "1"}})
    assert info["result"]["serverInfo"]["version"] == EXPECTED_VERSION
    names = {t["name"] for t in send("tools/list", {})["result"]["tools"]}
    assert "scene_context" in names and ("propose_camera" in names) == edit
    assert not names & {"list_actors", "propose_pose", "propose_shot", "propose_shot_group"}
    assert len(names) == (11 if edit else 7)
    return call
