"""Identify the inputs outside the Rust grid and palette for compact replay."""
import hashlib
import json
import os
import stat
import shutil
from pathlib import Path

from assets import MAX_ARCHIVE_BYTES, MAX_ARCHIVE_ENTRIES, MAX_PACKS


def _record(signature, *fields):
    # Length-independent framing, including paths containing newlines.
    signature.update(json.dumps(fields, sort_keys=True).encode("ascii") + b"\n")


def _fingerprint(signature, source, check_active):
    source = source.resolve(strict=True)
    _record(signature, "source", str(source))
    remaining = MAX_ARCHIVE_BYTES
    entries = MAX_ARCHIVE_ENTRIES

    def visit(path, depth):
        nonlocal entries, remaining
        check_active()
        info = path.lstat()
        if (stat.S_ISLNK(info.st_mode)
                or getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT):
            raise ValueError("Lien dans les ressources de reprise. Utilise un pack sans liens.")
        if stat.S_ISDIR(info.st_mode):
            if depth >= 64:
                raise ValueError("Arborescence de pack trop profonde pour la reprise.")
            # Only these roots can be read by AssetPack. Do not traverse
            # unrelated data such as saves next to an extracted assets tree.
            names = []
            parts = path.relative_to(source).parts
            biome_data = parts and parts[0].lower() == "data"
            with os.scandir(path) as items:
                for item in items:
                    entries -= 1
                    if entries < 0:
                        raise ValueError("Trop de fichiers dans le pack pour la reprise.")
                    name = item.name.lower()
                    if not depth and name not in ("assets", "pack.mcmeta", "version.json", "data"):
                        continue
                    if biome_data and ((depth == 2 and name != "worldgen")
                                       or (depth == 3 and name != "biome")):
                        continue
                    names.append(item.name)
            for name in sorted(names):
                visit(path / name, depth + 1)
            return
        if not stat.S_ISREG(info.st_mode) or info.st_size > remaining:
            raise ValueError("Fichier spécial ou ressources trop volumineuses pour la reprise.")
        _record(signature, "file", path.relative_to(source).as_posix(), info.st_size)
        remaining -= info.st_size
        with path.open("rb") as stream:
            left = info.st_size
            while left:
                check_active()
                block = stream.read(min(left, 1 << 20))
                if not block:
                    raise ValueError("Ressource modifiée pendant la lecture.")
                signature.update(block)
                left -= len(block)
            if stream.read(1) or path.stat().st_mtime_ns != info.st_mtime_ns:
                raise ValueError("Ressource modifiée pendant la lecture.")

    visit(source, 0)


def io_path(path):
    # Only for validated absolute paths. Never alter source comparisons or journal IDs.
    if (os.name == "nt" and len(path.drive) == 2 and path.drive.endswith(":")
            and path.is_absolute() and len(str(path)) >= 190):
        return Path("\\\\?\\" + str(path))
    return path


def require_free_space(directory):
    # A minimum scratch reserve, not a prediction of the final Blender file size.
    try:
        free = shutil.disk_usage(directory).free
    except OSError as exc:
        raise ValueError("Impossible de vérifier l’espace disponible sur le disque.") from exc
    if free < 8 * 1024**2:
        raise ValueError("Moins de 8 Mio disponibles. Libère de l’espace puis relance cette prise.")


def recovery_context(a, check_active):
    if len(a.pack) >= MAX_PACKS:
        raise ValueError("Trop de packs de ressources.")
    signature = hashlib.sha256()
    _record(signature, "compact-v2", a.origin, a.scene_preset, a.focus, sorted(a.foreground),
            a.rules, a.y_range, a.bounds, a.side, a.no_fusion, sorted(a.no_fusion_texture))
    if a.xz_range is not None:
        _record(signature, "bounds_blocks_xz", a.xz_range)
    for source in [a.geonexis, a.assets, *a.pack]:
        _fingerprint(signature, source, check_active)
    return signature.hexdigest()
