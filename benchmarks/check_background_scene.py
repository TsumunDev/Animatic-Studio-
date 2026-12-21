
"""Check the detached scene worker through two independent local clients."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
import time


class Client:
    def __init__(self, exe, project, profile, edit=False):
        command = [exe, "--mcp", "--project", project] + (["--edit"] if edit else [])
        self.proc = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                     stderr=subprocess.PIPE, text=True, encoding="utf-8",
                                     env=dict(os.environ, ANIMATIC_STUDIO_PROFILE=str(profile)))
        self.serial = 0

    def send(self, method, params):
        self.serial += 1
        self.proc.stdin.write(json.dumps(dict(jsonrpc="2.0", id=self.serial, method=method, params=params)) + "\n")
        self.proc.stdin.flush()
        line = self.proc.stdout.readline()
        assert line, self.proc.stderr.read()
        result = json.loads(line)
        assert result["id"] == self.serial
        return result

    def call(self, name, args=None, ok=True):
        response = self.send("tools/call", dict(name=name, arguments=args or {}))
        value = response.get("result", {})
        allowed = "error" not in response and not value.get("isError")
        assert allowed == ok, (name, response)
        return value.get("structuredContent")

    def __enter__(self):
        reply = self.send("initialize", dict(protocolVersion="2025-03-26",
                         capabilities={}, clientInfo=dict(name="Fixture jobs", version="1")))
        assert reply["result"]["serverInfo"]["name"] == "animatic-studio"
        return self

    def __exit__(self, *_):
        self.proc.stdin.close()
        if self.proc.poll() is None:
            self.proc.wait(timeout=10)
        self.proc.stdout.close()
        self.proc.stderr.close()


def document_hashes(root):
    return {path.name: hashlib.sha256(path.read_bytes()).digest()
            for path in root.glob("*.json")}


def await_job(client, job, statuses):
    end = time.monotonic() + 55
    while time.monotonic() < end:
        rows = client.call("scene_jobs")["jobs"]
        selected = next(row for row in rows if row["id"] == job)
        if selected["status"] in statuses:
            return selected
        assert selected["status"] in {"queued", "running"}, selected
        time.sleep(0.25)
    raise AssertionError("The detached worker did not reach a result")


def run(exe, fixture, scratch):
    root, profile = scratch / "Scene copy", scratch / "Isolated profile"
    root.mkdir()
    profile.mkdir()
    for path in fixture.glob("*.json"):
        assert not path.is_symlink() and path.is_file()
        shutil.copyfile(path, root / path.name)
    before = document_hashes(root)
    with Client(exe, root, profile) as readonly:
        scene = readonly.call("scene_context")
        assert scene["live_status"] != "live" and scene["saved_status"] == "saved"
        checkpoint = scene["saved"]
        request = dict(request_id="check-on-copy", map_revision=scene["map_revision"],
                       scope=checkpoint["scope"], cut_revision=checkpoint["cut_revision"])
        assert readonly.call("scene_jobs") == {"jobs": []}
        readonly.call("start_scene_check", request, ok=False)
    with Client(exe, root, profile, edit=True) as host:
        host.call("start_scene_check", request | dict(cut_revision=request["cut_revision"] + 1), ok=False)
        record = host.call("start_scene_check", request)
        job = record["id"]
        assert host.call("start_scene_check", request)["id"] == job
    with Client(exe, root, profile) as observer:
        ready = await_job(observer, job, {"ready"})
        assert ready["report"]["frames"] == checkpoint["duration"]
        assert ready["report"]["chunks"] == checkpoint["chunks"]
        assert len(observer.call("scene_jobs")["jobs"]) == 1

    # A fixture-only interrupted state, with no worker holding the lease.
    record_file = root / "studio-jobs-v1" / f"{job}.json"
    interrupted = ready | dict(status="running", report=None)
    record_file.write_text(json.dumps(interrupted), encoding="utf-8")
    with Client(exe, root, profile, edit=True) as host:
        assert host.call("scene_jobs")["jobs"][0]["status"] == "interrupted"
        assert host.call("retry_scene_check", dict(job_id=job))["attempt"] == 2
    with Client(exe, root, profile) as observer:
        recovered = await_job(observer, job, {"ready"})
        assert recovered["report"] == ready["report"]
        assert recovered["attempt"] == 2
    assert document_hashes(root) == before
    print("GX_BACKGROUND_SCENE_PASS", recovered["report"]["frames"], recovered["attempt"], flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("fixture", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="studio-bg-") as work:
        run(args.executable.resolve(strict=True), args.fixture.resolve(strict=True), Path(work))
