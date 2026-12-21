"""Check a manually revised shot against a fresh review. Never edit the cut or the media."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import struct
import zlib

from check_plate import png
from check_review import check_manifest, read, require


def digest(data):
    return hashlib.sha256(data).hexdigest()


def inspect_png(path):
    data, (w, h, kind) = png(path)
    require(data[8:12] == b"\0\0\0\r" and data[26:29] == b"\0\0\0", "Use non-interlaced PNG")
    stride = 1 + w * (4 if kind == 6 else 3)
    budget = h * stride
    raw = zlib.decompressobj()
    decoded = 0
    pos = 8
    for _ in range(4096):
        require(pos + 12 <= len(data), "Incomplete PNG")
        n, tag = struct.unpack_from(">I4s", data, pos)
        end = pos + 8 + n
        require(end + 4 <= len(data) and zlib.crc32(data[pos+4:end]) == int.from_bytes(data[end:end+4], "big"),
                "Invalid PNG chunk")
        if tag == b"IDAT":
            block = raw.decompress(data[pos+8:end], budget - decoded + 1)
            require(len(block) + decoded <= budget and not raw.unused_data
                    and all(v <= 4 for v in block[(-decoded) % stride::stride]), "Invalid PNG samples")
            decoded += len(block)
        elif tag == b"IEND":
            require(n == 0 and end + 4 == len(data) and raw.eof and decoded == budget, "Invalid PNG length")
            return digest(data), (w, h, kind), len(data)
        elif tag != b"IHDR" or pos != 8:
            require(tag[0] & 32 or tag == b"PLTE", "Unsupported PNG chunk")
        pos = end + 4
    raise ValueError("Too many PNG chunks")


def inspect(review, plate, returned):
    before = read(review / "plans.json", 16 << 20)
    doc = json.loads(before)
    shots, _ = check_manifest(review, [])
    stamp = json.loads(read(plate / "plate.json", 1 << 20))
    require(type(stamp["shot"]) is int and len([s for s in shots if s["id"] == stamp["shot"]]) == 1,
            "Missing or ambiguous shot")
    shot = next(s for s in shots if s["id"] == stamp["shot"])
    require(stamp["fps"] == 24 and doc["shots"] == shots
            and all(stamp[k] == doc[k] for k in ("scope", "revision", "edit_sha256"))
            and re.fullmatch("[0-9a-f]{64}", doc["edit_sha256"])
            and stamp["camera"] == shot["camera"] and stamp["end"] == shot["to_camera"]
            and (stamp["first"], stamp["last"]) == (shot["blender_first"], shot["blender_last"]),
            "Stale plate or changed cut")
    require(1 <= shot["frames"] <= 600 and len(stamp["sha256"]) == shot["frames"], "Invalid range")
    names = [f"image-{i:04}.png" for i in range(stamp["first"], stamp["last"] + 1)]
    require(returned != plate / "frames" and returned.resolve() == returned and returned.is_dir(),
            "Choose a separate return directory")
    expected = set(names)
    for i, path in enumerate(returned.iterdir()):
        require(i < 1200, "Too many directory entries")
        if path.suffix.lower() == ".png":
            require(path.name in expected, "Unexpected return image")
            expected.remove(path.name)
    require(not expected, "Missing return image")
    hashes = []
    sizes = [0, 0]
    shape = None
    for name, original in zip(names, stamp["sha256"], strict=True):
        src, a, n = inspect_png(plate / "frames" / name)
        out, b, m = inspect_png(returned / name)
        require(src == original, "Source image changed")
        if shape is None:
            shape = b
        require(a[:2] == b[:2] and shape == b, "Unexpected return format")
        sizes[0] += n
        sizes[1] += m
        require(max(sizes) <= 512 << 20, "Sequence too large")
        hashes.append(out)
    require(read(review / "plans.json", 16 << 20) == before, "Review changed during check")
    return {"version": 1, "review_sha256": digest(before), "shot": stamp["shot"],
            "first": stamp["first"], "last": stamp["last"], "fps": 24,
            "original": stamp["sha256"], "returned": hashes}


def compare(review, plate, returned, receipt, record=False):
    result = inspect(review, plate, returned)
    data = json.dumps(result, indent=2).encode("ascii")
    if record:
        with receipt.open("xb") as stream:
            stream.write(data)
    else:
        require(read(receipt, 1 << 20) == data, "Review or returned frames changed")
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("review", "plate", "returned", "receipt"):
        parser.add_argument(key, type=Path)
    parser.add_argument("--record", action="store_true", help="Write a new receipt without replacing an earlier one")
    opt = parser.parse_args()
    result = compare(opt.review.resolve(strict=True), opt.plate.resolve(strict=True),
                     opt.returned.resolve(strict=True), opt.receipt.absolute(), opt.record)
    print(f"Checked P{result['shot']:02}, frames {result['first']}-{result['last']} at 24 fps")
