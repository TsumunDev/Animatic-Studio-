"""Black-box stdio contract. Use a disposable synthetic world and an empty project."""
from base64 import b64decode
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import time

EXE, ROOT, WORLD = map(Path, sys.argv[1:4])
FLAGS = ["--project", ROOT, "--geonexis", os.environ["GEONEXIS_BIN"],
         "--pipeline", os.environ["GX_PIPELINE"], "--blender", os.environ["BLENDER_BIN"]]


class Server:
    def __init__(self, write=True):
        self.p = subprocess.Popen([EXE, "--mcp", *FLAGS, *(["--edit","--allow-export"] if write else [])],
                                  stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.n = 0

    def send(self, method, params):
        self.n += 1
        self.p.stdin.write((json.dumps(dict(jsonrpc="2.0", id=self.n, method=method, params=params))+"\n").encode())
        self.p.stdin.flush()
        result = json.loads(self.p.stdout.readline())
        assert result["id"] == self.n, result
        return result

    def __enter__(self):
        assert "error" in self.send("tools/list", {})
        assert self.send("initialize", {"protocolVersion":"2025-11-25"})["result"]["capabilities"]["tools"] == {}
        self.p.stdin.write(b'{"jsonrpc":"2.0","method":"notifications/initialized"}\n')
        self.p.stdin.write(b"x"*262145+b"\n")
        self.p.stdin.flush()
        assert json.loads(self.p.stdout.readline())["error"]["code"] == -32700
        assert self.send("ping", {})["result"] == {}
        return self

    def __exit__(self, *_):
        self.p.stdin.close()
        assert self.p.wait(timeout=45)==0

    def call(self, name, reject=False, **args):
        reply = self.send("tools/call", {"name":name, "arguments":args})
        assert str(ROOT) not in str(reply) and str(WORLD) not in str(reply)
        data = reply.get("result",{})
        if reject:
            assert "error" in reply or data.get("isError"), reply
            return
        assert "error" not in reply and not data.get("isError"), (name,reply)
        if name in ("map","plan","adjacent"):
            pixels = b64decode(data["content"][1]["data"], validate=True)
            assert pixels.startswith(b"\x89PNG\r\n\x1a\n")
            w,h = struct.unpack_from(">II",pixels,16)
            assert 0<w<=1281 and 0<h<=1153
            if name=="map":
                assert [w,h]==[data["structuredContent"][k] for k in ("width","height")]
                out=ROOT.parent/("axono.png" if args.get("iso") else "surface.png")
                out.write_bytes(pixels)
        return data["structuredContent"]

    def wait(self, ident):
        for _ in range(600):
            status = self.call("progress",plan_id=ident)
            if status["status"]!="running":
                return status
            time.sleep(.5)
        raise TimeoutError("Export")


def run():
    pack = ROOT.with_name(ROOT.name + "-pack")
    pack.mkdir()
    marker = pack / "pack.mcmeta"
    original = b'{"pack":{"description":"Studio test","pack_format":75}}'
    marker.write_bytes(original)
    subprocess.run([EXE, "--register", *FLAGS, "--world", WORLD, "--client", os.environ["GX_ASSETS"],
                    "--pack", pack], check=True, stdout=subprocess.PIPE)
    dim="minecraft:overworld"
    base=[-8,0,-1,7]
    parent={"dimension":dim,"slate":{"series":"Nord","episode":"E1","scene":"A","shot":"01","location":"Rive"},
            "preset":{"format":"blend","visual":"textured","compact":True,"tile_side":2,"bounds":base,
                      "filters":{"origin":[-32,3,7]},"scene_preset":"isometric"}}
    with Server(False) as s:
        assert {t["name"] for t in s.send("tools/list",{})["result"]["tools"]} == {"project_state","scene_context","map","location","search","adjacent","plan"}
        s.call("draft",reject=True,frame=parent,revision=0)
        s.call("map",reject=True,bounds=base,dimension="../region")
        s.call("map",reject=True,bounds=[0,0,20,1],dimension=dim)
        s.call("map",reject=True,bounds=base,dimension=dim,path="..")
        assert len(s.call("project_state")["dimensions"])==3
        assert s.call("map",bounds=base,dimension=dim)["summary"]["total_chunks"]==64
        s.call("map",bounds=base,dimension=dim,iso=True)
    with Server() as s:
        bad = json.loads(json.dumps(parent))
        bad["preset"]["bounds"] = [0, 0, 20, 1]
        s.call("draft", reject=True, revision=0, frame=bad)
        with Server() as peer:
            old = peer.call("project_state")["revision"]
            assert old == 0
            assert s.call("draft", revision=0, frame=parent)["revision"] == 1
            peer.call("draft", reject=True, revision=old, frame=parent)
            peer.call("propose", reject=True, revision=old, frame=parent)
            assert peer.call("project_state")["revision"] == 1
        assert s.call("adjacent",direction="east")["frame"]["preset"]["bounds"]==[0,0,7,7]
        p=s.call("plan",revision=1)["plan"]["id"]
        s.call("save_location",plan_id=p)
        s.call("export",reject=True,plan_id="a"*64)
        if "--blend" in sys.argv:
            s.call("export",plan_id=p)
            first=s.wait(p)
            print("First",first,flush=True)
            assert first["status"]=="complete"
    with Server() as s:
        state=s.call("project_state")
        assert len(state["locations"])==1
        assert not s.call("location",plan_id=p)["inputs_changed"]
        candidate=s.call("adjacent",direction="east",overlap_chunks=1,iso=True)
        assert candidate["shared_chunks"]==8 and candidate["unique_added_chunks"]==56
        east=candidate["frame"]
        assert east["preset"]["bounds"]==[-1,0,6,7] and east["preset"]["filters"]["origin"]==[-32,3,7]
        ranked=s.call("search",bounds=base,dimension=dim,query={"direction":"east","overlap_chunks":1,"rings":2})
        assert len(ranked["candidates"])==2 and any(c["summary"]["missing_chunks"] for c in ranked["candidates"])
        s.call("propose",revision=1,frame=east,iso=True)
        assert s.call("project_state")["draft"]["preset"]["bounds"]==base
        east["slate"]["shot"]="02"
        s.call("draft",revision=1,frame=east)
        s.call("draft",reject=True,revision=1,frame=parent)
        assert s.call("project_state")["proposal_stale"]
        second=s.call("plan",revision=2)["plan"]["id"]
        marker.write_bytes(original + b" ")
        assert s.call("location", plan_id=p)["inputs_changed"]
        s.call("export", reject=True, plan_id=second)
        marker.write_bytes(original)
        assert not s.call("location", plan_id=p)["inputs_changed"]
        if "--blend" in sys.argv:
            s.call("export",plan_id=second)
            # Cancel after receiving evidence of actual sector work when possible.
            for _ in range(600):
                progress = s.call("progress", plan_id=second)
                assert progress["status"] == "running", progress
                if "secteur" in progress["progress"].lower() and not progress["progress"].startswith("0 /"):
                    print("Cancelling", progress["progress"], flush=True)
                    break
                time.sleep(.025)
            s.call("cancel",plan_id=second)
            assert s.wait(second)["status"]=="cancelled"
            assert len(s.call("project_state")["history"])==1
            s.call("export",plan_id=second)
            status=s.wait(second)
            print("Second",status,flush=True)
            assert status["status"]=="complete"
            s.call("export",plan_id=second)
            assert s.wait(second)["status"]=="complete"
            assert len(s.call("project_state")["history"])==2
            scenes = []
            for result, crop in [(first, base), (status, east["preset"]["bounds"])]:
                report = result["result"]["output"]
                assert report["origin"] == [-32,3,7] and report["bounds"] == crop
                scene = ROOT / report["blend"]
                assert hashlib.sha256(scene.read_bytes()).hexdigest() == report["sha256"]
                assert json.loads((ROOT / report["manifest"]).read_bytes()) == report
                scenes.append(scene)
            subprocess.run([os.environ["BLENDER_BIN"], "-b", "--factory-startup", "--disable-autoexec",
                            "--offline-mode", "--python-exit-code", "1", "--python",
                            Path(__file__).with_name("check_seam.py"), "--", *scenes], check=True)
        east["slate"]["series"]="Sud"
        s.call("draft",revision=2,frame=east)
        s.call("export",reject=True,plan_id=second)
        other=s.call("plan",revision=3)["plan"]["id"]
        assert other!=second
        s.call("save_location",plan_id=other)
        s.call("draft",revision=3,frame=parent)
        east["slate"]["series"]="Nord"
        s.call("propose",revision=4,frame=east,iso=True)
    with Server(False) as s:
        st = s.call("project_state")
        assert st["revision"] == 4 and st["draft"]["preset"]["bounds"] == base
        assert not st["proposal_stale"]
        assert all(t["slate"]["series"] == "Nord" for t in st["history"])
    print("GX_STUDIO_PASS",flush=True)


if __name__=="__main__":
    run()
