"""Warm-ish, interleaved release-CLI comparison. Does not alter the source world."""
import argparse
import ctypes
import hashlib
import json
import os
from pathlib import Path
import platform
import statistics
import subprocess
import sys
import tempfile
import time

from inspect_obj import inspect


def windows_peak(proc):
    # CPython Popen retains its Windows process handle until destructor/GC.
    from ctypes import wintypes
    class Counters(ctypes.Structure):
        _fields_ = [("cb", wintypes.DWORD), ("PageFaultCount", wintypes.DWORD)] + [
            (key, ctypes.c_size_t) for key in ("PeakWorkingSetSize", "WorkingSetSize",
            "QuotaPeakPagedPoolUsage", "QuotaPagedPoolUsage", "QuotaPeakNonPagedPoolUsage",
            "QuotaNonPagedPoolUsage", "PagefileUsage", "PeakPagefileUsage")]
    c = Counters()
    c.cb = ctypes.sizeof(c)
    fn = ctypes.windll.psapi.GetProcessMemoryInfo
    fn.argtypes = [wintypes.HANDLE, ctypes.POINTER(Counters), wintypes.DWORD]
    fn.restype = wintypes.BOOL
    handle = getattr(proc, "_handle", None)
    if handle is None or not fn(int(handle), ctypes.byref(c), c.cb):
        return None
    return c.PeakWorkingSetSize


def run(cmd):
    # File-backed logs eliminate a PIPE-buffer deadlock even for verbose reports.
    with tempfile.TemporaryFile() as logs:
        t = time.perf_counter_ns()
        with subprocess.Popen(cmd, stdout=logs, stderr=subprocess.STDOUT) as p:
            rss = None
            if hasattr(os, "wait4") and sys.platform in ("darwin", "linux"):
                _, status, usage = os.wait4(p.pid, 0)
                p.returncode = os.waitstatus_to_exitcode(status)
                rss = usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024)
            else:
                p.wait()
            elapsed = (time.perf_counter_ns() - t) / 1e9
            if os.name == "nt":
                rss = windows_peak(p)
            logs.seek(0)
            output = logs.read(1024 * 1024).decode("utf-8", "replace")
            if p.returncode:
                raise RuntimeError(f"CLI exit {p.returncode}: {output}")
            result = {"elapsed_seconds": elapsed, "subprocess_wait_peak_bytes": rss,
                      "cli_output": output.strip()}
            # Linux VmHWM, read inside the native CLI after export. Avoid falsely
            # attributing the Python parent RSS before exec to the exporter.
            native = None
            try:
                native = json.loads(output).get("process_vm_hwm_bytes")
            except (ValueError, AttributeError):
                pass
            if sys.platform == "linux":
                result["process_peak_resident_bytes"] = native
            else:
                result["process_peak_resident_bytes"] = rss
            return result


def digest_file(path):
    digest = hashlib.sha256()
    with Path(path).open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def cpu_label():
    if sys.platform == "linux":
        try:
            for line in Path("/proc/cpuinfo").read_text().splitlines():
                if line.startswith("model name"):
                    return line.split(":", 1)[1].strip()
        except OSError:
            pass
    return platform.processor() or None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("world", type=Path)
    parser.add_argument("bounds", nargs=4, type=int, help="inclusive min-cx min-cz max-cx max-cz")
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--warmups", type=int, default=1)
    parser.add_argument("--exact-surface", action="store_true")
    parser.add_argument("--label", default="local")
    parser.add_argument("--output", type=Path, help="new report file, refuses overwrite; otherwise stdout")
    a = parser.parse_args()
    if sys.flags.optimize:
        parser.error("run normally (without -O); inspections use assertions")
    if a.runs < 1 or a.warmups < 0:
        parser.error("runs >= 1 and warmups >= 0")
    binary, world = a.binary.resolve(strict=True), a.world.resolve(strict=True)
    records, geometry = [], {}
    report = {"schema": 1, "label": a.label, "bounds_inclusive": a.bounds,
              "os": platform.platform(), "arch": platform.machine(), "cpu": cpu_label(),
              "python": platform.python_version(), "cpus_logical": os.cpu_count(),
              "binary_sha256": digest_file(binary), "warmups_per_mode": a.warmups, "runs_per_mode": a.runs,
              "peak_method": ("GetProcessMemoryInfo PeakWorkingSetSize" if os.name == "nt" else
                              "VmHWM read by native CLI after export" if sys.platform == "linux" else
                              "wait4(ru_maxrss) per child" if sys.platform == "darwin" else None),
              "time_scope": "new native process through exit, excludes inspection; OS cache not flushed; CLI sync_all included",
              "modes": geometry, "runs": records}
    with tempfile.TemporaryDirectory(prefix="geonexis-bench-") as tmp:
        for loop in range(a.warmups + a.runs):
            order = ("cull", "greedy") if loop % 2 == 0 else ("greedy", "cull")
            for mode in order:
                path = Path(tmp) / f"{loop}-{mode}.obj"
                cmd = [str(binary), "export", str(world), str(path), *map(str,a.bounds), "--" + mode]
                data = run(cmd)
                if loop >= a.warmups:
                    if mode not in geometry:
                        geometry[mode] = inspect(path, a.exact_surface)
                    elif digest_file(path) != geometry[mode]["obj_sha256"]:
                        raise RuntimeError(f"{mode}: output changed across identical repetitions")
                    records.append({"repeat": loop - a.warmups + 1, "mode": mode, **data})
                path.unlink()  # only this run's private, uniquely named temporary output
        for key in ["bounds_xyz", "unit_face_area", "area_by_material_axis_sign"] + (
                ["oriented_unit_surface_sha256"] if a.exact_surface else []):
            if geometry["cull"][key] != geometry["greedy"][key]:
                raise RuntimeError(f"greedy and cull disagree on {key}")
        for mode, geom in geometry.items():
            runs = [r for r in records if r["mode"] == mode]
            geom["elapsed_median_seconds"] = statistics.median(r["elapsed_seconds"] for r in runs)
            peaks = [r["process_peak_resident_bytes"] for r in runs if r["process_peak_resident_bytes"] is not None]
            geom["resident_peak_max_bytes"] = max(peaks, default=None)
    out = json.dumps(report, indent=2, ensure_ascii=False) + "\n"
    if a.output:
        with a.output.open("x", encoding="utf-8") as file:
            file.write(out)
    else:
        sys.stdout.write(out)


if __name__ == "__main__":
    main()
