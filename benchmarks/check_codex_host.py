"""Exercise the actual Codex app-server. No model turn, network prompt or config write."""
import argparse
import base64
import hashlib
import struct
import json
from pathlib import Path
import queue
import subprocess
import threading
import time

from mcp_contract import STUDIO_TOOLS


def offer_pose(cast, actor, args, raw, tool):
    pose = actor["pose"]
    request = {key: cast[key] for key in ("session", "share_id", "scope",
                                          "cut_revision", "head")}
    request["actor_id"] = actor["id"]
    refusals = [dict(share_id=cast["share_id"] + 1),
                dict(cut_revision=cast["cut_revision"] + 1),
                dict(head=cast["head"] + 1)]
    after = pose
    changes = []
    other = {}
    if not args.articulation or args.combined:
        x, y, z = pose["position"]
        after = dict(position=[x + .5, y, z], yaw=27 if pose["yaw"] != 27 else 32)
        request["pose"] = after
        refusals.append(dict(pose=dict(after, path="denied")))
        other["pose"] = dict(position=[x - .5, y, z], yaw=-32)
    if args.articulation:
        rig = cast["selected_rig"]
        assert rig["actor_id"] == actor["id"] and len(rig["id"]) == 64
        bones = rig["bones"]
        assert 1 <= len(bones) <= 24
        for index, bone in enumerate(bones):
            assert bone["id"] == index and len(bone["rotation"]) == 3
            assert bone["parent"] is None or 0 <= bone["parent"] < index
        bone = bones[-1]
        angle = [25, 0, 0] if bone["rotation"] != [25, 0, 0] else [-25, 0, 0]
        rotation = [bone["id"], angle]
        edit = dict(rig_id=rig["id"], rotations=[rotation])
        request["articulation"] = edit
        refusals += [dict(articulation=dict(edit, rig_id="0" * 64)),
                     dict(articulation=dict(edit, rotations=[[len(bones), angle]])),
                     dict(articulation=dict(edit, rotations=[rotation, rotation])),
                     dict(articulation=dict(edit, rotations=[[bone["id"], [721, 0, 0]]])),
                     dict(articulation=dict(edit, rotations=[[bone["id"], [25, 0]]])),
                     dict(articulation=dict(edit, path="denied"))]
        other_angle = [40, 0, 0] if bone["rotation"] != [40, 0, 0] else [-40, 0, 0]
        other["articulation"] = dict(edit, rotations=[[bone["id"], other_angle]])
        changes = [dict(bone_id=bone["id"], name=bone["name"],
                        before=bone["rotation"], after=angle)]
    for invalid in refusals:
        assert raw("propose_pose", **(request | invalid)).get("isError"), invalid
    offer = tool("propose_pose", **request)
    assert offer["status"] == "pending_desktop_review"
    assert offer["before"] == pose and offer["after"] == after
    assert offer["joint_changes"] == changes
    assert offer["rig_id"] == request.get("articulation", {}).get("rig_id")
    assert offer == tool("propose_pose", **request)
    if args.pair:
        second = tool("propose_pose", **(request | other))
        assert second["proposal_id"] != offer["proposal_id"]
    print("Codex pose pending", actor["id"], cast["head"], pose, after, changes, flush=True)


def check(args):
    cmd = [args.codex, "app-server", "--stdio"]
    if args.candidate:
        cmd.extend(["-c", "mcp_servers.geonexis.command=" + json.dumps(str(args.candidate.resolve(strict=True)))])
    if args.profile:
        cmd.extend(["-c", "mcp_servers.geonexis.env.GEONEXIS_PROFILE=" + json.dumps(str(args.profile.resolve()))])
    with subprocess.Popen(cmd, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, stderr=subprocess.DEVNULL) as host:
        results = queue.Queue()

        def reader():
            for line in host.stdout:
                value = json.loads(line)
                if "id" in value and "method" not in value:
                    results.put(value)
            results.put(None)

        threading.Thread(target=reader, daemon=True).start()
        seq = 0

        def send(method, params=None, notify=False):
            nonlocal seq
            seq += 1
            request = dict(jsonrpc="2.0", method=method)
            if params is not None:
                request["params"] = params
            if not notify:
                request["id"] = seq
            host.stdin.write((json.dumps(request) + "\n").encode())
            host.stdin.flush()
            if notify:
                return
            response = results.get(timeout=45)
            assert response and response["id"] == seq, method
            if "error" in response:
                raise RuntimeError(method, response["error"]["code"], response["error"]["message"][:160])
            return response["result"]

        try:
            send("initialize", dict(clientInfo=dict(name="geonexis_check", version="1.0"),
                                    capabilities=dict(experimentalApi=True)))
            send("initialized", notify=True)
            thread = send("thread/start", dict(cwd=str(Path.cwd()), ephemeral=True,
                                               sandbox="read-only", approvalPolicy="never"))
            scope = dict(threadId=thread["thread"]["id"])
            status = send("mcpServerStatus/list", dict(**scope, serverName="geonexis",
                                                       detail="toolsAndAuthOnly"))
            servers = [entry for entry in status["data"] if entry["name"] == "geonexis"]
            assert len(servers) == 1, "Geonexis is not registered"
            tools = sorted(servers[0]["tools"])
            print("Codex inventory", tools, flush=True)
            assert tools == STUDIO_TOOLS

            def raw(name, **kwargs):
                r = send("mcpServer/tool/call", dict(**scope, server="geonexis", tool=name,
                                                     arguments=kwargs))
                return r

            def tool(name, **kwargs):
                r = raw(name, **kwargs)
                assert not r.get("isError"), name
                return r["structuredContent"]

            last = None
            submitted = False
            pose_submitted = False
            reports = False
            captured = False
            until = time.monotonic() + args.watch
            while True:
                result = tool("scene_context")
                live = result.get("live")
                state = (result["live_status"],)
                if live:
                    scene = live["scene"]
                    cam = scene["selected_camera"]
                    if not reports:
                        cameras = tool("list_cameras")
                        deps = tool("scene_dependencies")
                        cut = tool("list_shots")
                        cast = tool("list_actors")
                        assert cut["session"] == live["session"] and cut["fps"] == 24
                        at = 0
                        for shot in cut["shots"]:
                            assert shot["start"] == at < shot["end_exclusive"]
                            at = shot["end_exclusive"]
                        assert at == cut["duration"] and "shots" not in scene
                        print("Cut", len(cut["shots"]), at, cut["current"], flush=True)
                        assert cameras["session"] == deps["session"] == live["session"]
                        assert cast["session"] == live["session"] and cast["share_id"] > 0
                        assert cast["scope"] == scene["scope"] and "actor_details" not in scene
                        actor_ids = {a["id"] for a in cast["actors"]}
                        assert cast["selected"] in actor_ids or cast["selected"] is None
                        assert actor_ids <= {item["id"] for item in scene["items"]}
                        print("Cast", len(actor_ids), "selected", cast["selected"], flush=True)
                        assert not cam or any(c["id"] == cam["id"] for c in cameras["cameras"])
                        assert "resources" not in scene and "cameras" not in scene
                        assert "path" not in deps["resources"]
                        assert set(v["id"] for v in deps["actors_and_props"]) == set(
                            v["id"] for v in scene["items"])
                        if args.expect_block:
                            pos, label = deps["resources"]["inspected_block"]
                            assert len(pos) == 3 and args.expect_block in label, (pos, label)
                        print("Rig", len(cameras["cameras"]), "resources", deps["resources"], flush=True)
                        reports = True
                    state += (scene["head"], scene["rig_revision"], cam and cam["id"],
                              cam and cam["view"]["yaw"], scene["proposal_preview"])
                    if args.frame and not captured and scene["shared_frame"]:
                        reply = raw("preview_frame")
                        meta = reply["structuredContent"]
                        assert meta["session"] == live["session"]
                        assert meta["capture"] == scene["shared_frame"]
                        still = meta["capture"]
                        assert 0 <= still["cast_shadow"] <= 100
                        matches = still["light"] == scene["preview_light"]
                        if still["light"] in ("new_world", "dawn"):
                            matches &= still["cast_shadow"] == scene["cast_shadow"]
                        assert meta["same_light"] == matches
                        image, = [c for c in reply["content"] if c["type"] == "image"]
                        assert image["mimeType"] == "image/png"
                        png = base64.b64decode(image["data"], validate=True)
                        assert hashlib.sha256(png).digest() == bytes(meta["capture"]["digest"])
                        size = list(struct.unpack(">II", png[16:24]))
                        assert size == meta["capture"]["size"] and max(size) == 640
                        with args.frame.open("xb") as file:
                            file.write(png)
                        print("Image", size, meta["source"], meta["capture"]["head"],
                              meta["capture"]["proposal_preview"], meta["same_view"],
                              meta["same_revisions"], still["light"], still["cast_shadow"],
                              meta["same_light"], flush=True)
                        captured = True
                    if args.propose and not submitted and cam:
                        view = dict(cam["view"], yaw=27.0)
                        offer = tool("propose_camera", session=live["session"], scope=scene["scope"],
                                     rig_revision=scene["rig_revision"], camera_id=cam["id"], view=view)
                        assert offer["status"] == "pending_desktop_review"
                        if args.pair:
                            second = tool("propose_camera", session=live["session"], scope=scene["scope"],
                                          rig_revision=scene["rig_revision"], camera_id=cam["id"],
                                          view=dict(cam["view"], yaw=-32.0))
                            assert second["status"] == "pending_desktop_review"
                            assert second["proposal_id"] != offer["proposal_id"]
                            print("Two separate offers", flush=True)
                        print("Codex camera pending", flush=True)
                        submitted = True
                    if args.pose or args.articulation:
                        cast = tool("list_actors")
                        actor = next((a for a in cast["actors"] if a["id"] == cast["selected"]), None)
                        state += (cast["share_id"], cast["cut_revision"], cast["ready"],
                                  cast["selected"], actor and actor["pose"])
                        if not pose_submitted and cast["ready"] and actor and actor["visible"] and not actor["locked"]:
                            offer_pose(cast, actor, args, raw, tool)
                            pose_submitted = True
                if args.no_frame:
                    assert not live or live["scene"]["shared_frame"] is None
                    assert raw("preview_frame").get("isError")
                if state != last:
                    print("Codex", state, flush=True)
                    last = state
                if time.monotonic() >= until or (submitted or pose_submitted) and not live:
                    break
                time.sleep(.65)
            if args.frame:
                assert captured, "No shared image"
            if args.expect_block:
                assert reports
            if args.propose:
                assert submitted
            if args.pose or args.articulation:
                assert pose_submitted
            print("GX_CODEX_HOST_PASS", flush=True)
        finally:
            host.stdin.close()
            try:
                host.wait(timeout=5)
            except subprocess.TimeoutExpired:
                host.terminate()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("codex", type=Path)
    parser.add_argument("--profile", type=Path, help="Override the local profile for this test process only")
    parser.add_argument("--expect-block", help="Require a matching selected block label during sharing")
    parser.add_argument("--watch", type=int, default=0, choices=range(301), metavar="SECONDS")
    parser.add_argument("--propose", action="store_true", help="Only with a shared disposable stage")
    pose = parser.add_mutually_exclusive_group()
    pose.add_argument("--pose", action="store_true", help="Queue a root pose for the selected actor on a disposable stage")
    pose.add_argument("--articulation", action="store_true", help="Queue a bone correction for the selected actor on a disposable stage")
    parser.add_argument("--combined", action="store_true", help="Add root motion to --articulation in the same offer")
    parser.add_argument("--pair", action="store_true", help="Add a competing suggestion to --propose, --pose or --articulation")
    parser.add_argument("--candidate", type=Path, help="Override the executable for this process only")
    output = parser.add_mutually_exclusive_group()
    output.add_argument("--frame", type=Path, help="Check a manually shared frame and save to a new PNG")
    output.add_argument("--no-frame", action="store_true", help="Require that the image tool refuses access")
    options = parser.parse_args()
    if (options.candidate or options.frame) and not options.profile:
        parser.error("Use an isolated --profile for a candidate or capture")
    if options.pair and not (options.propose or options.pose or options.articulation):
        parser.error("--pair requires --propose, --pose or --articulation")
    if options.combined and not options.articulation:
        parser.error("--combined requires --articulation")
    if (options.propose or options.pose or options.articulation) and not options.profile:
        parser.error("Use an isolated --profile for proposals")
    check(options)
