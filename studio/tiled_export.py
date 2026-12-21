"""Export a Java region to independent Blender scenes with a shared crop origin."""

import argparse
from collections import deque
from concurrent.futures import ThreadPoolExecutor
import ctypes
import functools
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from threading import Lock

if __package__:
    from . import pipeline
else:
    import pipeline

MAX_TILE_AXIS = 8
MAX_TILES = 16_384
MAX_FOREGROUND_TILES = 128
SECTOR = 4096





def status(message):
    print(message, file=sys.stderr, flush=True)


def tiles(bounds, side):
    x1, z1, x2, z2 = pipeline.checked_bounds(bounds)
    if not 1 <= side <= MAX_TILE_AXIS:
        raise pipeline.PipelineError(f"Choisis une taille de tuile entre 1 et {MAX_TILE_AXIS} chunks.")
    nx, nz = ((x2 - x1) // side + 1, (z2 - z1) // side + 1)
    if nx * nz > MAX_TILES:
        raise pipeline.PipelineError(f"Le découpage est limité à {MAX_TILES:,} tuiles.")
    for j in range(nz):
        for i in range(nx):
            x, z = x1 + i * side, z1 + j * side
            yield (i, j), (x, z, min(x + side - 1, x2), min(z + side - 1, z2))


def split_rect(rect):
    """Disjoint, inclusive subrectangles. A one-chunk rect cannot split."""
    def spans(lo, hi):
        middle = (lo + hi) // 2
        return [(lo, hi)] if lo == hi else [(lo, middle), (middle + 1, hi)]

    x1, z1, x2, z2 = rect
    if x1 == x2 and z1 == z2:
        return []
    return [(lx, lz, hx, hz) for lz, hz in spans(z1, z2) for lx, hx in spans(x1, x2)]


def parse_foreground_grid(value):
    """Zero-based tile IDs, not chunk or block coordinates."""
    if not re.fullmatch(r"[0-9]{1,5},[0-9]{1,5}", value):
        raise argparse.ArgumentTypeError("identifiant de secteur attendu : TX,TZ (entiers positifs ou zéro)")
    return tuple(map(int, value.split(",")))


def validated_foreground(planned, foreground):
    available = {grid for grid, _ in planned}
    chosen = set()
    for grid in foreground:
        if not isinstance(grid, tuple) or len(grid) != 2 or any(type(n) is not int for n in grid):
            raise pipeline.PipelineError("Identifiant de secteur de premier plan invalide.")
        if grid not in available:
            raise pipeline.PipelineError(f"Secteur de premier plan hors de la sélection : {grid[0]},{grid[1]}.")
        chosen.add(grid)
        if len(chosen) > MAX_FOREGROUND_TILES:
            raise pipeline.PipelineError(f"Au maximum {MAX_FOREGROUND_TILES} secteurs de premier plan.")
    return chosen


def region_dir(world):
    if world.name.lower() == "region":
        return world
    for child in ("dimensions/minecraft/overworld/region", "region"):
        candidate = world / child
        if candidate.is_dir():
            return candidate
    if any(world.glob("r.*.*.mca")):
        return world
    raise pipeline.PipelineError("Aucun dossier de régions Java trouvé.")


class Occupancy:
    """Bounded cache of Anvil location tables; no block payload is read here."""
    def __init__(self, path):
        self.path = path
        self.header = functools.lru_cache(maxsize=64)(self.header)

    def header(self, rx, rz):
        name = self.path / f"r.{rx}.{rz}.mca"
        try:
            with name.open("rb") as stream:
                raw = stream.read(SECTOR)
                size = os.fstat(stream.fileno()).st_size
        except FileNotFoundError:
            return []
        if len(raw) != SECTOR or size < 2 * SECTOR:
            raise pipeline.PipelineError(f"En-tête Anvil tronqué dans {name.name}.")
        return tuple(v for v, in struct.iter_unpack(">I", raw))

    def has_stored_chunk(self, bounds):
        xmin, zmin, xmax, zmax = bounds
        stored = False
        for rz in range(zmin // 32, zmax // 32 + 1):
            for rx in range(xmin // 32, xmax // 32 + 1):
                entries = self.header(rx, rz)
                if not entries:
                    continue
                for cz in range(max(zmin, rz*32), min(zmax, rz*32+31)+1):
                    for cx in range(max(xmin, rx*32), min(xmax, rx*32+31)+1):
                        val = entries[cz % 32 * 32 + cx % 32]
                        # Forward malformed-but-nonzero entries to the engine instead of
                        # silently classifying damaged data as empty.
                        if val:
                            stored = True
        return stored


def exclusive_rename(source, target):
    """Atomic directory publish without an overwrite, incl. an empty competing directory."""
    if os.name == "nt":
        os.rename(source, target)
        return
    libc = ctypes.CDLL(None, use_errno=True)
    if sys.platform.startswith("linux") and hasattr(libc, "renameat2"):
        rename = libc.renameat2
        rename.argtypes = [ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_char_p, ctypes.c_uint]
        rename.restype = ctypes.c_int
        result = rename(-100, os.fsencode(source), -100, os.fsencode(target), 1)  # RENAME_NOREPLACE
    elif sys.platform == "darwin" and hasattr(libc, "renamex_np"):
        rename = libc.renamex_np
        rename.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.c_uint]
        rename.restype = ctypes.c_int
        result = rename(os.fsencode(source), os.fsencode(target), 0x00000004)  # RENAME_EXCL
    else:
        raise pipeline.PipelineError("Le système ne propose pas de publication atomique de dossier sans écrasement.")
    if result:
        error = ctypes.get_errno()
        raise OSError(error, os.strerror(error), target)


def empty_geometry(exc, world, bounds, geonexis, assets, y_range, xz_range=None, rules=None):
    if isinstance(exc, pipeline.EmptyBlockStream):
        return True
    text = str(exc)
    if assets is None:
        return text == "La sélection ne contient pas de géométrie exportable."
    if not any(f"Flux {brand} tronqué ou sans géométrie visible." in text
               for brand in ("Animatic Studio", "Geonexis")):
        return False
    # The renderer shares one message for truncated input and empty geometry.
    # Only skip if the Rust sidecar independently produces a clean header/end
    # sequence with zero blocks. Do not paper over a malformed stream.
    cmd = [geonexis, "blocks", world, *bounds, *pipeline.height_flags(y_range), *pipeline.crop_flags(xz_range), *pipeline.rule_flags(rules)]
    flags = subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0
    with subprocess.Popen([str(x) for x in cmd], stdin=subprocess.DEVNULL,
                          stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, creationflags=flags) as p:
        try:
            head = json.loads(p.stdout.readline(4096))
            end = json.loads(p.stdout.readline(4096))
            if head.get("type") == "header" and end == {"type": "end", "blocks": 0}:
                return p.stdout.read(1) == b"" and p.wait() == 0
        except (ValueError, AttributeError):
            pass
        finally:
            if p.poll() is None:
                p.kill()
    return False


def export_tiles(world, out, bounds, side, geonexis, blender, assets=None, packs=(),
                 y_range=None, foreground=(), no_merge_faces=False, scene_preset="raw",
                 tile_workers=1, xz_range=None, rules=None):
    pipeline.proxy_face_mode(assets, no_merge_faces)
    pipeline.scene_preset_flags(scene_preset)
    if type(tile_workers) is not int or tile_workers not in (1, 2):
        raise pipeline.PipelineError("Choisis un ou deux secteurs parallèles.")
    world = world.expanduser().resolve(strict=True)
    if not world.is_dir():
        raise pipeline.PipelineError("Choisis un dossier de monde Java.")
    out = out.expanduser()
    if not out.name or out.name in (".", ".."):
        raise pipeline.PipelineError("Choisis un nouveau dossier de destination.")
    out = out.parent.resolve(strict=True) / out.name
    if os.path.lexists(out):
        raise pipeline.PipelineError(f"Le dossier cible existe déjà, rien ne sera écrasé : {out}")
    if out.is_relative_to(pipeline.protected_world_root(world)):
        raise pipeline.PipelineError("La sortie doit rester hors de la sauvegarde Minecraft.")
    geonexis, blender = pipeline.executable(geonexis), pipeline.executable(blender)
    pipeline.height_flags(y_range)
    pipeline.rule_flags(rules)
    if len(packs) > pipeline.MAX_PACKS:
        raise pipeline.PipelineError(f"Au maximum {pipeline.MAX_PACKS} packs.")
    if packs and assets is None:
        raise pipeline.PipelineError("Les packs nécessitent des ressources de base (--assets).")
    if assets is not None:
        assets = pipeline.resource_path(assets, (".jar", ".zip"), "Ressources Minecraft Java")
    packs = [pipeline.resource_path(p, (".zip",), "Pack de ressources") for p in packs]
    if any(out.is_relative_to(p) for p in [assets, *packs] if p is not None and p.is_dir()):
        raise pipeline.PipelineError("La sortie doit rester hors des dossiers de ressources.")
    if xz_range is not None:
        pipeline.crop_flags(xz_range)
        if assets is None or [n // 16 for n in xz_range] != list(bounds) or xz_range[0] > xz_range[2] or xz_range[1] > xz_range[3]:
            raise pipeline.PipelineError("Cadre X/Z incompatible avec les secteurs texturés.")
    planned = list(tiles(bounds, side))
    chosen = validated_foreground(planned, foreground)
    occupied = Occupancy(region_dir(world))
    anchor = [16 * bounds[0], 16 * bounds[1]]
    manifest = {
        "format": "geonexis-tiled-blend/1", "world_origin_xz": anchor,
        "bounds_inclusive_chunks": list(bounds), "tile_axis_chunks": side,
        "rules": rules, "y_range": y_range, "textured": assets is not None, "tiles": [],
        "merge_faces": (not no_merge_faces) if assets is None else None,
        "scene_preset": scene_preset,
        "axes": "Tile offset is (tile_x minus world_x, negative(tile_z minus world_z), 0) in Blender.",
        "seams": "Each tile is cropped independently; chunk-edge caps may be redundant between tiles.",
    }
    if xz_range is not None:
        manifest["bounds_inclusive_blocks_xz"] = list(xz_range)
    written = foreground_written = subdivisions = 0
    leaf_count = len(planned)
    leaf_lock = Lock()
    # Do not let two Blender startup/import pools use all cores each. No
    # render is performed by these workers and presets keep their settings.
    worker_count = min(tile_workers, len(planned), max(1, (os.cpu_count() or 1) // 2))
    per_worker_threads = min(4, max(1, (os.cpu_count() or 1) // worker_count)) if worker_count == 2 else None
    with tempfile.TemporaryDirectory(dir=out.parent, prefix=".geonexis-tiled-") as work:
        staging = Path(work) / "package"
        (staging / "tiles").mkdir(parents=True)
        def export_part(n, grid, rect, rows, part=()):
            nonlocal leaf_count
            tx, tz = grid
            suffix = "".join(f"-{i}" for i in part)
            name = f"tiles/tile-{tx:04}-{tz:04}{suffix}.blend"
            data = {"grid": list(grid), "bounds_inclusive_chunks": list(rect),
                    "origin_xz": [rect[0]*16, rect[1]*16],
                    "offset_blender_xyz": [rect[0]*16-anchor[0], anchor[1]-rect[1]*16, 0],
                    "foreground": not chosen or grid in chosen}
            if part:
                data["part"] = list(part)
            if not occupied.has_stored_chunk(rect):
                data["status"] = "no_stored_chunks"
                rows.append(data)
                return 0
            status(f"Tuile {n}/{len(planned)}{suffix} · X/Z {rect}")
            try:
                result = pipeline.convert(world, staging / name, rect, geonexis, blender,
                                          assets=assets, packs=packs, y_range=y_range,
                                          no_merge_faces=no_merge_faces,
                                          blender_threads=per_worker_threads, xz_range=xz_range, rules=rules)
            except pipeline.TexturedStreamLimit as e:
                pieces = split_rect(rect)
                if not pieces:
                    raise pipeline.PipelineError(
                        f"Le chunk {rect[0]},{rect[1]} dépasse seul le budget texturé. Aucune coupe automatique ni publication."
                    ) from e
                with leaf_lock:
                    leaf_count += len(pieces) - 1
                    if leaf_count > MAX_TILES:
                        raise pipeline.PipelineError(f"Le découpage requiert plus de {MAX_TILES:,} sorties ; réduis la zone.") from e
                status(f"Tuile {grid}{suffix} trop dense : nouveau découpage en {len(pieces)} secteurs.")
                return 1 + sum(export_part(n, grid, child, rows, (*part, child_idx))
                               for child_idx, child in enumerate(pieces))
            except pipeline.PipelineError as e:
                if empty_geometry(e, world, rect, geonexis, assets, y_range, xz_range, rules):
                    data["status"] = "empty_geometry"
                    rows.append(data)
                    return 0
                raise pipeline.PipelineError(f"Tuile {grid} {rect} non exportée : {e}") from e
            if result.get("origin_xz") != data["origin_xz"]:
                raise pipeline.PipelineError(f"Origine incohérente pour la tuile {grid}.")
            data.update({"status": "written", "scene": name, "bytes": (staging/name).stat().st_size})
            for key in ("meshes", "quads", "vertices", "blender_version", "textures",
                        "asset_issues", "individual_objects", "missing_faces", "missing_faces_by_block", "missing_textures", "vanilla_cull"):
                if key in result:
                    data[key] = result[key]
            rows.append(data)
            return 0

        def export_grid(item):
            n, (grid, rect) = item
            rows = []
            return rows, export_part(n, grid, rect, rows)

        def accept(result):
            nonlocal written, foreground_written, subdivisions
            rows, splits = result
            subdivisions += splits
            for row in rows:
                if row["status"] == "written":
                    written += 1
                    foreground_written += row["foreground"]
            manifest["tiles"].extend(rows)

        jobs = enumerate(planned, 1)
        if worker_count == 1:
            for job in jobs:
                accept(export_grid(job))
        else:
            with ThreadPoolExecutor(max_workers=worker_count, thread_name_prefix="geonexis-tile") as pool:
                outstanding = deque(pool.submit(export_grid, next(jobs)) for _ in range(worker_count))
                while outstanding:
                    accept(outstanding.popleft().result())
                    if job := next(jobs, None):
                        outstanding.append(pool.submit(export_grid, job))
        if subdivisions:
            manifest["format"] = "geonexis-tiled-blend/2"
        if written == 0:
            raise pipeline.PipelineError("Aucune tuile ne contient de géométrie à exporter.")
        (staging / "manifest.json").write_text(json.dumps(manifest, indent=2, ensure_ascii=False)+"\n",
                                              encoding="utf-8")
        shutil.copyfile(Path(__file__).with_name("assemble_tiles.py"), staging / "assemble_tiles.py")
        shutil.copyfile(Path(__file__).with_name("blender_scene_preset.py"),
                        staging / "blender_scene_preset.py")
        (staging / "LISEZ-MOI.txt").write_text(
            "Chaque fichier tiles/*.blend est autonome et reste à son origine locale.\n"
            "manifest.json indique les coordonnées et décalages vers une origine commune.\n"
            "Dans Animatic Studio, clique sur Ouvrir des secteurs… et choisis ce dossier.\n"
            "Sélectionne les secteurs puis Créer le .blend… dans un dossier extérieur au lot.\n"
            "Une case inclut toutes ses subdivisions. La hauteur et le détail sont conservés.\n"
            "Limites par scène de 128 fichiers, 12 millions de faces et 1536 Mio de sources.\n"
            "L'assemblage charge les tuiles choisies en mémoire. Les autres restent sur disque.\n"
            "Les tuiles assemblées sont rangées dans les collections Animatic Studio Foreground et Animatic Studio Background.\n"
            "Le préréglage caméra et lumière s’applique à l’assemblage, pas à chaque tuile.\n"
            "Tu peux le remplacer avec --scene-preset raw|preview|isometric lors de l’assemblage.\n"
            "Sans sélection de premier plan, toutes les tuiles vont dans Animatic Studio Foreground.\n"
            "Ce rangement ne change pas la géométrie ni la qualité du rendu.\n"
            "Dans le proxy, --no-merge-faces désactive la fusion des faces visibles dans chaque secteur.\n"
            "Les faces de découpe peuvent rester dupliquées entre tuiles ; pas de fusion globale.\n"
            "Utilise un monde arrêté ou une copie figée pour éviter des tuiles de moments différents.\n"
            "Le mode proxy ne produit ni textures ni modèles de blocs détaillés.\n",
            encoding="utf-8",
        )
        exclusive_rename(staging, out)
    return {"package": str(out), "manifest": str(out / "manifest.json"), "tiles_written": written,
            "tiles_skipped": len(manifest["tiles"])-written, "world_origin_xz": anchor,
            "tile_subdivisions": subdivisions,
            "tile_workers_used": worker_count,
            "foreground_tiles_written": foreground_written,
            "background_tiles_written": written-foreground_written,
            "scene_preset": scene_preset,
            "quads": sum(t.get("quads", 0) for t in manifest["tiles"])}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("world", type=Path)
    parser.add_argument("out", type=Path, help="Nouveau dossier, pas un .blend")
    parser.add_argument("bounds", nargs=4, type=int, metavar="CHUNK", help="min-cx min-cz max-cx max-cz")
    parser.add_argument("--tile-chunks", type=int, default=2, help="côté d’une tuile en chunks (2 par défaut)")
    parser.add_argument("--tile-workers", type=int, choices=(1, 2), default=1,
                        help="secteurs simultanés (2 utilise plus de mémoire)")
    parser.add_argument("--foreground", type=parse_foreground_grid, action="append", default=[],
                        metavar="TX,TZ", help="identifiant de tuile de premier plan (répéter ; toutes par défaut)")
    parser.add_argument("--no-merge-faces", action="store_true",
                        help="mode proxy : garder les faces visibles séparées à l’intérieur de chaque secteur")
    parser.add_argument("--scene-preset", choices=pipeline.SCENE_PRESETS, default="raw",
                        help="préréglage caméra/lumière appliqué à l’assemblage uniquement")
    parser.add_argument("--engine", "--geonexis", dest="engine", required=True, help="exécutable moteur Animatic Studio")
    parser.add_argument("--blender", required=True, help="exécutable Blender")
    parser.add_argument("--assets", type=Path, help="JAR client ou dossier de ressources")
    parser.add_argument("--pack", type=Path, action="append", default=[], help="ZIP/dossier, dernier prioritaire")
    parser.add_argument("--rules", help="Filtres Rust de blocs et de volumes")
    parser.add_argument("--xz-range", nargs=4, type=int, help="X Z min et max inclus en blocs")
    parser.add_argument("--y-range", type=pipeline.parse_height_range, help="plage Y en blocs : MIN,MAX")
    a = parser.parse_args()
    try:
        report = export_tiles(a.world, a.out, a.bounds, a.tile_chunks, a.engine, a.blender,
                              a.assets, a.pack, a.y_range, foreground=a.foreground,
                              no_merge_faces=a.no_merge_faces, scene_preset=a.scene_preset,
                              tile_workers=a.tile_workers, xz_range=a.xz_range, rules=a.rules)
    except (OSError, pipeline.PipelineError) as exc:
        status(f"Animatic Studio tuilé : {exc}")
        return 1
    except KeyboardInterrupt:
        status("Export tuilé interrompu ; aucun dossier final publié.")
        return 130
    print(json.dumps(report, ensure_ascii=True), flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
