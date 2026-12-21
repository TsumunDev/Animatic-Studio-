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


def scene_draft(cut, cast, cameras, raw, tool, phase):
    registered = {c["id"]: c for c in cameras["cameras"]}
    options = []
    shots = cut["shots"]
    assert len(shots) == 6
    for row in shots:
        options.append(dict(shot_id=row["id"], camera_id=row["camera_id"], keep=True))
    for index, row in enumerate(shots):
        old = registered.get(row["camera_id"])
        if old is None or old["locked"] or row.get("locked") or row.get("linked"):
            continue
        choices = [c for c in registered.values() if not c["locked"] and c["id"] != old["id"]
                   and c["view"]["ortho"] == old["view"]["ortho"]
                   and abs(c["view"]["aspect"] - old["view"]["aspect"]) < 0.0001]
        if choices:
            edit = dict(shot_id=row["id"], camera_id=choices[0]["id"])
            if row.get("end_camera_id") is not None:
                edit["remove_motion"] = True
            options[index] = edit
            break
    else:
        raise AssertionError("Need a shot with an unlocked compatible alternate camera")
    request = {key: cut[key] for key in ("session", "scope", "share_id", "rig_revision", "cut_revision")}
    request.update(request_id=phase, actor_ids=[cast["actors"][0]["id"]],
                   alternatives=[dict(motivation="Variante de lisibilité", shots=options)],
                   scene_draft=dict(title="Scène complète"))
    if phase == "scene-blocked":
        request["scene_draft"]["unresolved"] = ["Rôle témoin introuvable"]
    name = "propose_shot_group"
    partial = request | dict(request_id="partial", alternatives=[dict(
        motivation="Hors couverture", shots=options[:-1])])
    assert raw(name, **partial).get("isError")
    obsolete = request | dict(request_id="obsolete", rig_revision=cut["rig_revision"] - 1)
    assert raw(name, **obsolete).get("isError")
    result = tool(name, **request)
    assert result["status"] == ("review_with_unresolved_resources" if phase == "scene-blocked" else "pending_desktop_review")
    assert result["scene_draft"] == request["scene_draft"] and result["before"][0]["start"] == 0
    assert len(result["before"]) == 6
    assert tool(name, **request)["proposal_id"] == result["proposal_id"]
    print("GX_SCENE_DRAFT", phase, "***", len(result["before"]), flush=True)


def river_group(scene, cut, cast, cameras, raw, tool, phase):
    """Camera-only offers on the disposable 432-frame rehearsal."""
    assert cut["duration"] == 432 and cut["current"] == 3 and cut["head"] == 184
    assert [(s["id"], s["end_exclusive"]) for s in cut["shots"]] == [
        (1, 72), (2, 168), (3, 216), (4, 288), (5, 360), (6, 432)]
    assert scene["shot"]["id"] == 3 and scene["head"] - scene["shot"]["start"] == 16
    assert scene["selected_item"] == cast["selected"] == 2
    assert {1, 2, 3} <= {a["id"] for a in cast["actors"]}
    assert any(a["id"] == 4 and a["parent"] == 1 for a in scene["items"])
    registered = {c["id"]: c for c in cameras["cameras"]}
    assert registered[9]["view"]["aspect"] < 1 and registered[4]["view"]["aspect"] > 1
    request = {key: cut[key] for key in ("session", "scope", "share_id", "rig_revision", "cut_revision")}
    assert not cut["playing"] and not cut["cut_pending"] and not cut["camera_pending"]
    assert registered[11]["revision"] == (1 if phase == "river-stale" else 2)
    def choice(reason, first, reverse, hands, movement=None):
        lead = dict(shot_id=2, camera_id=first)
        if movement is None:
            lead["remove_motion"] = True
        else:
            lead["motion"] = movement
        return dict(motivation=reason, shots=[lead, dict(shot_id=3, camera_id=reverse),
                                               dict(shot_id=4, camera_id=hands)])
    motion = dict(end_camera_id=3, interpolation="smooth", keys=[dict(at=53, camera_id=11)])
    options = [
        choice("Champ sur Tsumun puis réponse de Lye", 10, 4, 5),
        choice("Garder le duo dans le cadre avant le contact", 1, 3, 5),
        choice("Travelling côté rive puis réponse et contact", 2, 4, 5, motion),
    ]
    request.update(request_id=phase, actor_ids=[1, 2], line=168, crossing=125, contact=240,
                   alternatives=options)
    name = "propose_shot_group"
    if phase == "river-fresh":
        old = request | dict(rig_revision=cut["rig_revision"] - 1, request_id="river-old")
        assert raw(name, **old).get("isError")
    first = tool(name, **request)
    assert first["status"] == "pending_desktop_review" and len(first["alternatives"]) == 3
    assert [s["id"] for s in first["before"]] == [2, 3, 4]
    assert tool(name, **request) == first
    assert raw(name, **(request | dict(contact=239))).get("isError")
    assert tool("list_shots")["shots"] == cut["shots"]
    print("GX_RIVER_GROUP_PENDING", phase, cut["rig_revision"], flush=True)


def shot_group(cut, raw, tool, phase):
    """Use only the disposable two-player cut. The second host replays a closed request."""
    assert [s["end_exclusive"] for s in cut["shots"]] == [32, 58]
    ids = [s["id"] for s in cut["shots"]]
    request = {key: cut[key] for key in ("session", "scope", "share_id", "rig_revision", "cut_revision")}
    if phase == "retry":
        request["cut_revision"] -= 1
    def variant(name, a, b, stop, curve):
        motion = dict(end_camera_id=stop, interpolation=curve, keys=[dict(at=16, camera_id=14)])
        return dict(motivation=name, shots=[dict(shot_id=ids[0], camera_id=a, motion=motion),
                                           dict(shot_id=ids[1], camera_id=b)])
    choices = [variant("Champ et contrechamp", 9, 10, 10, "smooth"),
               variant("Rester à deux", 13, 13, 14, "ease_out"),
               variant("Avancer ensemble", 10, 9, 13, "linear")]
    if cut["shots"][0].get("end_camera_id") is not None:
        for option in choices[:2]:
            option["shots"][0].pop("motion")
            option["shots"][0]["remove_motion"] = True
    token = "stale" if phase == "stale" else "fresh"
    request.update(request_id=token, actor_ids=[1, 2], line=32, crossing=31, contact=33,
                   alternatives=choices)
    name = "propose_shot_group"
    if phase == "retry":
        receipt = tool(name, **request)
        assert receipt["status"] == "accepted" and receipt["decision"] == 3
        assert raw(name, **(request | dict(contact=30))).get("isError")
        print("GX_GROUP_REPLAY_PASS", flush=True)
        return
    if phase == "reconnect":
        assert request["share_id"] > 1
        assert raw(name, **(request | dict(share_id=request["share_id"] - 1))).get("isError")
    invalid_shot = choices[0]["shots"][0]
    for invalid in (dict(share_id=0), dict(cut_revision=0), dict(actor_ids=[1, 1]),
                    dict(actor_ids=[999]), dict(contact=58), dict(line=None), dict(path="blocked"),
                    dict(alternatives=[]), dict(alternatives=choices + choices[:1]),
                    dict(alternatives=[dict(choices[0], motivation="C:/private")]),
                    dict(alternatives=[dict(choices[0], shots=[invalid_shot] * 5)]),
                    dict(alternatives=[dict(choices[0], shots=[invalid_shot | dict(roll=1)])]),
                    dict(alternatives=[dict(choices[0], shots=[invalid_shot | dict(camera_id=11)])]),
                    dict(alternatives=[dict(choices[0], shots=choices[0]["shots"][::-1])])):
        assert raw(name, **(request | invalid)).get("isError"), invalid
    first = tool(name, **request)
    assert first["status"] == "pending_desktop_review" and len(first["before"]) == 2
    assert tool(name, **request) == first
    assert raw(name, **(request | dict(contact=30))).get("isError")
    assert tool("list_shots")["shots"] == cut["shots"]
    print("GX_GROUP_REVIEW_PENDING", phase, flush=True)


def shot_pair(cut, raw, tool):
    assert [s["end_exclusive"] for s in cut["shots"]] == [32, 58]
    request = {key: cut[key] for key in ("session", "scope", "share_id", "rig_revision", "cut_revision")}
    move = dict(end_camera_id=9, interpolation="ease_out",
                keys=[dict(at=10, camera_id=9), dict(at=20, camera_id=10)])
    request.update(shot_id=cut["shots"][0]["id"], camera_id=10, roll=8, motion=move,
                   tracking=dict(actor=1, mode="travel", height=1.5, lead=0))
    for invalid in (dict(share_id=0), dict(scope="f"*64), dict(cut_revision=cut["cut_revision"] + 1),
                    dict(rig_revision=cut["rig_revision"] + 1), dict(shot_id=2), dict(roll=26),
                    dict(tracking=request["tracking"] | dict(actor=999)),
                    dict(tracking=request["tracking"] | dict(lead=25)),
                    dict(camera_id=987), dict(roll=0), dict(path="blocked"), dict(roll=-32),
                    dict(motion=move | dict(end_camera_id=11)), dict(motion=move | dict(end_camera_id=999)),
                    dict(motion=move | dict(keys=list(reversed(move["keys"])))),
                    dict(motion=move | dict(keys=[dict(at=39, camera_id=9)]))):
        result = raw("propose_shot", **(request | invalid))
        assert result.get("isError"), invalid
    first = tool("propose_shot", **request)
    assert first["status"] == "pending_desktop_review" and first["before"]["end_exclusive"] == 32
    assert first["after"]["end_exclusive"] == 40 and first["after"]["camera_id"] == 10 and first["motion"] == move
    assert tool("propose_shot", **request) == first
    assert first["tracking"] == request["tracking"]
    del request["motion"], request["tracking"]
    if cut["shots"][0].get("end_camera_id") is not None:
        assert raw("propose_shot", **request).get("isError"), "A partial offer must preserve the route"
        assert cut["shots"][0]["path"][0][:2] == [16, 14]
        alternative = dict(roll=-1, camera_id=9,
                           motion=dict(end_camera_id=10, keys=[], interpolation="linear"))
    else:
        alternative = dict(roll=-1, camera_id=11)
    second = tool("propose_shot", **(request | alternative))
    assert first["proposal_id"] != second["proposal_id"]
    assert second["after"]["end_exclusive"] == 31
    saved = tool("list_shots")
    assert saved["shots"] == cut["shots"] and saved["cut_revision"] == cut["cut_revision"]
    print("GX_SHOT_REVIEW_PENDING", first["after"], second["after"], flush=True)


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
            assert len(servers) == 1, "Animatic Studio is not registered"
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
                            assert shot["start_camera_status"] in {"same_revision", "different_revision", "unregistered"}
                            if shot["start_camera_status"] == "same_revision":
                                assert shot["registered_revision"] == shot["camera_revision"]
                        assert at == cut["duration"] and "shots" not in scene
                        print("Cut", len(cut["shots"]), at, cut["current"], flush=True)
                        assert cameras["session"] == deps["session"] == live["session"]
                        assert cast["session"] == live["session"] and cast["share_id"] > 0
                        assert cast["scope"] == scene["scope"] and "actor_details" not in scene
                        for actor in cast["actors"]:
                            root = actor["root_framing"]
                            assert isinstance(root["inside_terrain_xz"], bool)
                            assert all(root[k] in {None, "inside", "outside", "behind_or_near"}
                                       for k in ("free", "monitor"))
                        assert all(key in cameras for key in ("monitor_visible", "monitor_solo", "follows_cut"))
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
                        if args.group:
                            assert scene["share_id"] == cut["share_id"] == cameras["share_id"]
                            assert scene["here"]["source"] == "live"
                            assert deps["here"]["tools"]["mcp"] == "reachable"
                            if args.group.startswith("scene-"):
                                scene_draft(cut, cast, cameras, raw, tool, args.group)
                            elif args.group.startswith("river-"):
                                river_group(scene, cut, cast, cameras, raw, tool, args.group)
                            else:
                                shot_group(cut, raw, tool, args.group)
                        if args.shot:
                            shot_pair(cut, raw, tool)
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
                        offer = tool("propose_camera", session=live["session"], share_id=scene["share_id"], scope=scene["scope"],
                                     rig_revision=scene["rig_revision"], camera_id=cam["id"], view=view)
                        assert offer["status"] == "pending_desktop_review"
                        if args.pair:
                            second = tool("propose_camera", session=live["session"], share_id=scene["share_id"], scope=scene["scope"],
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
                    if not live:
                        assert result["live_status"] == "not_shared"
                        assert "project_id" not in result and "world_id" not in result
                        assert raw("list_shots").get("isError")
                        assert raw("propose_shot_group").get("isError")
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
            if args.expect_block or args.shot or args.group:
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
    parser.add_argument("--group", choices=("stale", "fresh", "retry", "reconnect", "river-stale", "river-fresh", "scene-ready", "scene-blocked"), help="Disposable shot group review")
    parser.add_argument("--shot", action="store_true", help="Two offers for the disposable two-player cut")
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
    if options.pair and not (options.propose or options.pose or options.articulation or options.shot):
        parser.error("--pair requires --propose, --pose, --shot or --articulation")
    if options.combined and not options.articulation:
        parser.error("--combined requires --articulation")
    if (options.propose or options.pose or options.articulation or options.shot or options.group) and not options.profile:
        parser.error("Use an isolated --profile for proposals")
    check(options)
