"""Animatic Studio: create a Blender scene from a read-only Java world crop."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import sys
import tempfile


class PipelineError(Exception):
    """The pipeline could not publish an artifact."""


class EmptyBlockStream(PipelineError):
    """The Rust process finished normally with an empty selection."""


class TexturedStreamLimit(PipelineError):
    """The Rust block stream exceeded one scene's temporary-data budget."""


def status(message):
    print(message, file=sys.stderr, flush=True)


def executable(value):
    path = Path(value).expanduser()
    if not path.is_file():
        resolved = shutil.which(os.fspath(path))
        if not resolved:
            raise PipelineError(f"Exécutable introuvable : {value}")
        path = Path(resolved)
    return path.resolve(strict=True)


def protected_world_root(path):
    """Recognize standard modern/legacy layout when the supplied folder is region/."""
    if path.name.lower() != "region":
        return path
    for ancestor in path.parents:
        if ancestor.name.lower() == "dimensions":
            return ancestor.parent
    if path.parent.name.upper() in ("DIM-1", "DIM1"):
        return path.parent.parent
    return path.parent


def checked_paths(world, out):
    world = world.expanduser().resolve(strict=True)
    if not world.is_dir():
        raise PipelineError("L'entrée doit être un dossier de monde Java ou de régions.")
    out = out.expanduser()
    if out.suffix.lower() != ".blend":
        raise PipelineError("Le fichier de sortie doit porter l’extension .blend.")
    parent = out.parent.resolve(strict=True)
    if not parent.is_dir():
        raise PipelineError("Le dossier parent du .blend n'existe pas.")
    out = parent / out.name
    if out.is_relative_to(protected_world_root(world)):
        raise PipelineError("Choisis un dossier de sortie hors de la sauvegarde Minecraft.")
    if os.path.lexists(out):
        raise PipelineError(f"Ce fichier existe déjà, rien ne sera écrasé : {out}")
    return world, out


def checked_bounds(bounds):
    xmin, zmin, xmax, zmax = bounds
    if xmin > xmax or zmin > zmax:
        raise PipelineError("Bornes inversées : min doit être inférieur ou égal à max.")
    if any(not -1_875_000 <= value < 1_875_000 for value in bounds):
        raise PipelineError("Coordonnées de chunks hors des limites de Minecraft Java.")
    return bounds


def command(label, args, folder):
    # Private file-backed logs avoid blocking on a full pipe or keeping an
    # unbounded Blender log in the Python GUI process.
    flags = subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0
    with tempfile.TemporaryFile(dir=folder) as log:
        proc = subprocess.run(
            [str(x) for x in args], stdin=subprocess.DEVNULL, stdout=log,
            stderr=subprocess.STDOUT, creationflags=flags, check=False,
        )
        log.seek(max(0, log.tell() - 64 * 1024))
        tail = log.read().decode("utf-8", "replace")
    if proc.returncode:
        lines = [line.strip() for line in tail.splitlines() if line.strip()]
        if label == "Blender" and "GEONEXIS_LIMIT textured_quads" in lines:
            raise TexturedStreamLimit("Trop de faces texturées. Choisis l’export par secteurs.")
        details = "\n".join(lines[-16:])
        raise PipelineError(f"{label} a échoué (code {proc.returncode}).\n{details}")
    return tail


def report(tail, prefix=""):
    for line in reversed(tail.splitlines()):
        line = line.strip()
        if not line.startswith(prefix):
            continue
        try:
            obj = json.loads(line[len(prefix):])
        except ValueError:
            continue
        if isinstance(obj, dict):
            return obj
    raise PipelineError("Aucun rapport de fin valide. Rien n'a été publié.")


def verify_blend(path):
    if not path.is_file():
        raise PipelineError("Blender n'a pas écrit de scène.")
    with path.open("r+b") as stream:
        if stream.read(7) != b"BLENDER":
            raise PipelineError("Le fichier produit n'est pas une scène Blender non compressée.")
        if not stat.S_ISREG(os.fstat(stream.fileno()).st_mode):
            raise PipelineError("La sortie Blender n'est pas un fichier ordinaire.")
        os.fsync(stream.fileno())


def publish(source, target):
    """One same-volume filesystem operation. Never replace an existing target."""
    try:
        if os.name == "nt":
            # Windows os.rename raises FileExistsError if target appeared
            # during the conversion, even when it is on a non-NTFS volume.
            os.rename(source, target)
        else:
            # POSIX rename can overwrite; hard-link publication cannot.
            os.link(source, target)
    except FileExistsError as exc:
        raise PipelineError(f"La sortie existe déjà, elle n'a pas été modifiée : {target}") from exc
    except OSError as exc:
        hint = " (le disque de sortie doit accepter les liens physiques)" if os.name != "nt" else ""
        raise PipelineError(f"Publication sans écrasement impossible{hint} : {exc}") from exc


def launch_gui(blender, out):
    try:
        kwargs = (
            {"creationflags": subprocess.DETACHED_PROCESS | subprocess.CREATE_NEW_PROCESS_GROUP}
            if os.name == "nt" else {"start_new_session": True}
        )
        subprocess.Popen(
            [str(blender), "--disable-autoexec", str(out)], stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, **kwargs,
        )
    except OSError as exc:
        status(f"Le .blend est prêt, mais le lancement de Blender a échoué : {exc}")
        return False
    return True


TEXTURED_MAX_BYTES = 192 * 1024 * 1024
TEXTURED_MAX_RECORDS = 300_000
MAX_PACKS = 15  # The resolver's 16 sources include the client.
SCENE_PRESETS = ("raw", "preview", "isometric")


def resource_path(path, extensions, label):
    path = Path(path).expanduser().resolve(strict=True)
    if path.is_dir() or (path.is_file() and path.suffix.lower() in extensions):
        return path
    raise PipelineError(f"{label} : sélectionne une archive compatible ou un dossier : {path}")


def stream_blocks(args, target):
    """Bound the temporary NDJSON by both encoded bytes and record count."""
    flags = subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0
    with tempfile.TemporaryFile(dir=target.parent) as stderr, target.open("xb") as data:
        with subprocess.Popen([str(x) for x in args], stdin=subprocess.DEVNULL,
                              stdout=subprocess.PIPE, stderr=stderr, creationflags=flags) as proc:
            size = records = 0
            try:
                while part := proc.stdout.read1(256 * 1024):
                    size += len(part)
                    records += part.count(b"\n")
                    if size > TEXTURED_MAX_BYTES or records > TEXTURED_MAX_RECORDS:
                        raise TexturedStreamLimit(
                            f"Zone trop dense pour un seul fichier Blender texturé "
                            f"({TEXTURED_MAX_RECORDS:,} lignes ou {TEXTURED_MAX_BYTES // 1024**2} Mio). "
                            "Essaie l’export par secteurs ou réduis la sélection."
                        )
                    data.write(part)
            except BaseException:
                proc.kill()
                raise
            if proc.wait():
                stderr.seek(max(0, stderr.tell() - 64 * 1024))
                error = stderr.read().decode("utf-8", "replace").strip()
                raise PipelineError(f"Lecture des blocs impossible : {error or proc.returncode}")
    if not records:
        raise PipelineError("Aucune donnée de bloc n’a été lue.")
    if records == 2 and size <= 8192:
        try:
            head, end = map(json.loads, target.read_bytes().splitlines())
        except (ValueError, UnicodeError) as error:
            raise PipelineError("Flux de blocs incomplet.") from error
        if (isinstance(head, dict) and head.get("type") == "header"
                and end == {"type": "end", "blocks": 0} and type(end["blocks"]) is int):
            raise EmptyBlockStream("Aucun bloc après filtrage de cette sélection.")
        raise PipelineError("Flux de blocs incomplet.")


# Exact official client assets only. Names, pack metadata and version.json
# alone do not prove that the visual shape of a vanilla cube was not changed.
VANILLA_CLIENTS = {
    41483720: "4508d006323f24fa02876310c192d739af56516eb259000ac50f0909a68c9a2d",
    42626456: "14299f656b8cd21c26192296a43617c345479f7223e7e58b5383c90e3c459bb3",
}


def unmodified_vanilla(assets, packs):
    if packs or not assets.is_file() or assets.suffix.lower() != ".jar":
        return False
    expected = VANILLA_CLIENTS.get(assets.stat().st_size)
    if expected is None:
        return False
    digest = hashlib.sha256()
    with assets.open("rb") as file:
        while part := file.read(1024 * 1024):
            digest.update(part)
    return digest.hexdigest() == expected


def culling_flags(assets, packs, rules):
    if "keep_faces" in (rules or "").split(";") or not unmodified_vanilla(assets, ()):
        return []
    if not packs:
        return ["--vanilla-cull"]
    if __package__:
        from .assets import AssetPack, AssetError
    else:
        from assets import AssetPack, AssetError
    try:
        with AssetPack(packs) as overlay:
            protected = overlay.protected_states()
    except (OSError, AssetError, ValueError, RuntimeError):
        return []
    if protected is None:
        return []
    # A nonempty flag selects the stricter cube-to-cube path in Rust.
    return ["--protected-states=" + (protected or "air")]


def rule_flags(rules):
    if rules is None:
        return []
    if not isinstance(rules, str) or not 1 <= len(rules) <= 8192 or not rules.isascii() or not rules.isprintable():
        raise PipelineError("Filtres de blocs invalides.")
    return ["--rules=" + rules]


def crop_flags(xz_range):
    if xz_range is None:
        return []
    if len(xz_range) != 4 or any(type(n) is not int for n in xz_range):
        raise PipelineError("Quatre bornes X/Z en blocs sont attendues.")
    return ["--xz-range=" + ",".join(map(str, xz_range))]


def height_flags(y_range):
    if y_range is None:
        return []
    lo, hi = y_range
    if type(lo) is not int or type(hi) is not int or not -2048 <= lo <= hi <= 2047:
        raise PipelineError("Hauteur Y invalide : min et max dans -2048..2047.")
    return [f"--y-range={lo},{hi}"]


def parse_height_range(value):
    try:
        pair = tuple(int(part) for part in value.split(","))
        if len(pair) != 2:
            raise ValueError
        height_flags(pair)
    except (ValueError, PipelineError) as exc:
        raise argparse.ArgumentTypeError("Utilise --y-range=MIN,MAX en blocs (bornes inclusives).") from exc
    return pair


def scene_preset_flags(scene_preset):
    if scene_preset not in SCENE_PRESETS:
        raise PipelineError("Préréglage Blender inconnu : raw, preview ou isometric.")
    return [] if scene_preset == "raw" else ["--scene-preset", scene_preset]


def verify_scene_preset(result, scene_preset):
    # Older workers have no preset field and can still supply the raw scene.
    if result.get("scene_preset", "raw") != scene_preset:
        raise PipelineError("Le rapport Blender ne confirme pas le préréglage demandé.")


def blender_thread_flags(threads):
    if threads is None:
        return []
    if type(threads) is not int or not 1 <= threads <= 4:
        raise PipelineError("Nombre de threads Blender hors limites.")
    return ["--threads", threads]


def convert_textured(world, out, bounds, geonexis, blender, open_result, assets, packs,
                     y_range=None, scene_preset="raw", blender_threads=None, xz_range=None, rules=None):
    preset = scene_preset_flags(scene_preset)
    thread_flags = blender_thread_flags(blender_threads)
    world, out = checked_paths(world, out)
    xmin, zmin, _, _ = checked_bounds(bounds)
    geonexis, blender = executable(geonexis), executable(blender)
    assets = resource_path(assets, (".jar", ".zip"), "Ressources Minecraft Java")
    if len(packs) > MAX_PACKS:
        raise PipelineError(f"Le mode texturé accepte au maximum {MAX_PACKS} packs.")
    packs = [resource_path(p, (".zip",), "Pack de ressources") for p in packs]
    if any(p.is_dir() and out.is_relative_to(p) for p in [assets, *packs]):
        raise PipelineError("Choisis un dossier de sortie hors des dossiers de ressources.")
    importer = Path(__file__).with_name("blender_textured.py").resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix=".geonexis-textured-", dir=out.parent) as temp:
        folder = Path(temp)
        stream = folder / "blocks.ndjson"
        scene = folder / "scene.blend"
        status("1/3 · Lecture bornée des blocs Minecraft et de leurs propriétés…")
        flags = culling_flags(assets, packs, rules)
        vanilla_cull = bool(flags)
        stream_blocks([geonexis, "blocks", world, *bounds, *flags, *height_flags(y_range), *crop_flags(xz_range), *rule_flags(rules)], stream)
        status("2/3 · Création des modèles et matériaux texturés dans Blender…")
        result = report(command("Blender", [
            blender, "--background", "--factory-startup", "--disable-autoexec", *thread_flags,
            "--python-exit-code", 1, "--python", importer, "--", stream, scene, assets, *packs, *preset,
        ], folder), "GEONEXIS_TEXTURED ")
        required = ("meshes", "quads", "vertices", "blocks", "materials", "textures")
        if (any(type(result.get(k)) is not int or result[k] < 0 for k in required)
                or min(result["meshes"], result["quads"], result["vertices"], result["blocks"]) < 1
                or not isinstance(result.get("blender_version"), str)):
            raise PipelineError("Le rapport Blender texturé ne correspond pas à une scène exploitable.")
        verify_scene_preset(result, scene_preset)
        verify_blend(scene)
        status("3/3 · Publication du fichier .blend…")
        publish(scene, out)
    return {
        **result,
        "mode": "textured", "rules": rules,
        "scene_preset": scene_preset,
        "vanilla_cull": vanilla_cull,
        "blend": str(out),
        "origin_xz": [xmin * 16, zmin * 16],
        "open_requested": open_result,
        "open_launched": launch_gui(blender, out) if open_result else False,
    }


def proxy_face_mode(assets, no_merge_faces):
    if assets is not None and no_merge_faces:
        raise PipelineError("L’option « ne pas fusionner les faces » est réservée au rendu proxy.")
    return "--cull" if no_merge_faces else "--greedy"


def convert(world, out, bounds, geonexis, blender, open_result=False, assets=None, packs=(),
            y_range=None, no_merge_faces=False, scene_preset="raw", hide_enclosed_caves=False,
            blender_threads=None, xz_range=None, rules=None):
    if assets is not None and hide_enclosed_caves:
        raise PipelineError("L’option « masquer les cavernes fermées » est réservée à l’export proxy en un seul fichier.")
    face_mode = proxy_face_mode(assets, no_merge_faces)
    if assets is not None:
        return convert_textured(world, out, bounds, geonexis, blender, open_result,
                                assets, packs, y_range, scene_preset=scene_preset,
                                blender_threads=blender_threads, xz_range=xz_range, rules=rules)
    if xz_range is not None:
        raise PipelineError("Découpe X/Z disponible en mode texturé uniquement.")
    preset = scene_preset_flags(scene_preset)
    thread_flags = blender_thread_flags(blender_threads)
    caves = ["--hide-enclosed-caves"] if hide_enclosed_caves else []
    if packs:
        raise PipelineError("Les packs nécessitent une base de ressources Minecraft Java (--assets).")
    world, out = checked_paths(world, out)
    xmin, zmin, _, _ = checked_bounds(bounds)
    geonexis, blender = executable(geonexis), executable(blender)
    importer = Path(__file__).with_name("blender_import.py").resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix=".geonexis-studio-", dir=out.parent) as temp:
        folder = Path(temp)
        obj = folder / "crop.obj"
        scene = folder / "scene.blend"
        status("1/3 · Export de la géométrie Minecraft…")
        rust = report(command("Animatic Studio", [
            geonexis, "export", world, obj, *bounds, face_mode, "--local-origin", *height_flags(y_range), *caves, *rule_flags(rules),
        ], folder))
        expected = rust.get("quads")
        if type(expected) is not int or expected < 1 or not obj.is_file():
            raise PipelineError("La sélection ne contient pas de géométrie exportable.")
        status("2/3 · Import et enregistrement dans Blender…")
        result = report(command("Blender", [
            blender, "--background", "--factory-startup", "--disable-autoexec", *thread_flags,
            "--python-exit-code", 1, "--python", importer, "--", obj, scene, expected,
            xmin * 16, zmin * 16, *preset,
        ], folder), "GEONEXIS_STUDIO ")
        if (result.get("quads") != expected or result.get("meshes") != 1
                or type(result.get("vertices")) is not int or result["vertices"] < 4
                or not isinstance(result.get("blender_version"), str)):
            raise PipelineError("L'import Blender n'est pas conforme au rapport de géométrie.")
        verify_scene_preset(result, scene_preset)
        verify_blend(scene)
        status("3/3 · Publication du fichier .blend…")
        publish(scene, out)
    return {
        "blend": str(out), "meshes": result["meshes"], "quads": result["quads"],
        "vertices": result["vertices"], "blender_version": result["blender_version"],
        "origin_xz": [xmin * 16, zmin * 16], "open_requested": open_result,
        "merge_faces": not no_merge_faces,
        "hide_enclosed_caves": hide_enclosed_caves, "rules": rules,
        "scene_preset": scene_preset,
        "open_launched": launch_gui(blender, out) if open_result else False,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("world", type=Path)
    parser.add_argument("out", type=Path, metavar="OUT.blend")
    parser.add_argument("bounds", nargs=4, type=int, metavar="CHUNK", help="min-cx min-cz max-cx max-cz")
    parser.add_argument("--engine", "--geonexis", dest="engine", required=True, help="chemin du binaire Animatic Studio")
    parser.add_argument("--blender", required=True, help="chemin de l’exécutable Blender")
    parser.add_argument("--open", action="store_true", help="lancer Blender sur la scène livrée")
    parser.add_argument("--rules", help="Filtres Rust de blocs et de volumes")
    parser.add_argument("--xz-range", nargs=4, type=int, help="X Z min et max inclus en blocs")
    parser.add_argument("--y-range", type=parse_height_range, help="bornes Y inclusives en blocs : MIN,MAX")
    parser.add_argument("--no-merge-faces", action="store_true",
                        help="mode proxy : garder les faces visibles séparées, sans ajouter les faces cachées")
    parser.add_argument("--hide-enclosed-caves", action="store_true",
                        help="mode proxy en un fichier : ne pas exporter les parois des cavernes fermées")
    parser.add_argument("--scene-preset", choices=SCENE_PRESETS, default="raw",
                        help="scène brute, aperçu éclairé ou cadrage isométrique")
    parser.add_argument("--assets", type=Path, help="JAR client Java ou dossier de ressources, export texturé")
    parser.add_argument("--pack", type=Path, action="append", default=[],
                        help="pack ZIP ou dossier ; le dernier pack prime sur les précédents")
    args = parser.parse_args()
    try:
        result = convert(args.world, args.out, args.bounds, args.engine, args.blender,
                         args.open, args.assets, args.pack, args.y_range, no_merge_faces=args.no_merge_faces,
                         scene_preset=args.scene_preset, hide_enclosed_caves=args.hide_enclosed_caves, xz_range=args.xz_range, rules=args.rules)
    except (OSError, PipelineError) as exc:
        status(f"Animatic Studio : {exc}")
        return 1
    except KeyboardInterrupt:
        status("Export interrompu.")
        return 130
    print(json.dumps(result, ensure_ascii=True), flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
