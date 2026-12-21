"""Convert a self-contained Animatic Studio compact scene to a portable USD folder."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path, PurePosixPath
import sys
import tempfile
import time

import bpy
from pxr import Sdf, Usd, UsdGeom, UsdShade, UsdUtils


SCHEMA = "geonexis-usd-v1"
MAX_BLEND_BYTES = 4 * 1024**3
MAX_FACES = 12_000_000
MAX_ANIMATED_FACES = 60_000_000
MAX_FRAMES = 600
MAX_TEXTURES = 4096
MAX_PACKED_BYTES = 768 * 1024**2
MAX_OBJECTS = 65_536
TERRAIN = {f"{brand} {layer}" for brand in ("Animatic Studio", "Geonexis")
           for layer in ("Foreground", "Background")}
METADATA = (
    "geonexis_world_origin_xyz", "geonexis_world_origin_xz",
    "geonexis_bounds_chunks", "geonexis_bounds_blocks_xz", "geonexis_y_range",
    "geonexis_sector_chunks", "geonexis_zone_side", "geonexis_scene_preset",
    "geonexis_ray_partition", "geonexis_dense", "geonexis_focus", "geonexis_rules",
    "geonexis_tiles", "geonexis_zones", "geonexis_stored", "geonexis_quads",
    "geonexis_instances", "geonexis_prototypes", "geonexis_entity_types",
    "geonexis_entity_anchors", "geonexis_motion", "geonexis_entity_models",
    "geonexis_entity_fallbacks", "geonexis_moving_entities", "geonexis_moving_blocks",
    "geonexis_replay", "geonexis_appearance",
)


def candidate_paths(source, dest):
    if os.name == "nt" and any(path.drive.startswith("\\\\") for path in (source, dest)):
        raise ValueError("Utilise un chemin de disque local pour l’export USD.")
    source = source.resolve(strict=True)
    if source.suffix.lower() != ".blend" or not source.is_file():
        raise ValueError("Choisis un fichier .blend compact Animatic Studio.")
    if not 0 < source.stat().st_size <= MAX_BLEND_BYTES:
        raise ValueError("Fichier Blender hors de la limite USD de 4 Gio.")
    # Keep the last component unresolved so a dangling link still collides.
    dest = dest.absolute()
    dest = dest.parent.resolve(strict=True) / dest.name
    if os.path.lexists(dest) or not dest.parent.is_dir():
        raise ValueError("Choisis un nouveau dossier USD sous un dossier existant.")
    for path in (source, dest):
        if os.name == "nt" and path.drive.startswith("\\\\"):
            raise ValueError("Utilise un chemin de disque local pour l’export USD.")
    for ancestor in dest.parents:
        if (ancestor.name.lower() in {"region", "entities", "poi", "dimensions"}
                or (ancestor / "level.dat").is_file()
                or (ancestor / "region").is_dir()):
            raise ValueError("Le dossier USD doit être hors de la sauvegarde Minecraft.")
    return source, dest


def identify(source):
    digest = hashlib.sha256()
    size = 0
    with source.open("rb") as stream:
        while chunk := stream.read(1024 * 1024):
            size += len(chunk)
            if size > MAX_BLEND_BYTES:
                raise ValueError("Fichier Blender hors de la limite USD de 4 Gio.")
            digest.update(chunk)
    return digest.hexdigest()


def scene_metadata(scene):
    properties = {}
    for key in METADATA:
        if key not in scene:
            continue
        value = scene[key]
        if hasattr(value, "to_list"):
            value = value.to_list()
        if isinstance(value, str) and len(value.encode("utf-8")) <= 8192:
            properties[key] = value
        elif type(value) in (bool, int):
            properties[key] = value
        elif isinstance(value, list) and len(value) <= 16 and all(type(n) is int for n in value):
            properties[key] = value
        else:
            raise ValueError("Paramètre de scène USD invalide.")
    xyz = properties.get("geonexis_world_origin_xyz")
    bounds = properties.get("geonexis_bounds_chunks")
    faces = properties.get("geonexis_quads")
    if (scene.get("geonexis_compact") != 1
            or not isinstance(xyz, list) or len(xyz) != 3
            or not isinstance(bounds, list) or len(bounds) != 4
            or type(faces) is not int or not 1 <= faces <= MAX_FACES):
        raise ValueError("Scène compacte Animatic Studio invalide ou trop grande pour USD.")
    if (scene.unit_settings.system, scene.unit_settings.scale_length) != ("METRIC", 1.0):
        raise ValueError("L’export USD attend l’échelle Animatic Studio de 1 mètre par bloc.")
    return properties


def prepare_images(scratch):
    images = sorted(bpy.data.images, key=lambda image: image.name)
    if len(images) > MAX_TEXTURES:
        raise ValueError("Trop d’images dans la scène USD.")
    packed_bytes = 0
    for index, image in enumerate(images):
        if image.source in ("VIEWER", "GENERATED"):
            continue
        if image.source != "FILE" or len(image.packed_files) != 1 or image.file_format != "PNG":
            raise ValueError("Seules les images PNG embarquées sont prises en charge pour USD.")
        packed = image.packed_files[0]
        packed_bytes += packed.packed_file.size
        if packed_bytes > MAX_PACKED_BYTES:
            raise ValueError("Textures embarquées hors de la limite USD de 768 Mio.")
        # Give the exporter real files at known paths. Blender may otherwise
        # try to reopen the temporary original filepath of a packed image.
        path = scratch / f"geonexis-image-{index:04d}.png"
        data = packed.packed_file.data
        if not data.startswith(b"\x89PNG\r\n\x1a\n"):
            raise ValueError("Format des pixels PNG embarqués invalide.")
        with path.open("xb") as file:
            file.write(data)
        image.unpack(method="REMOVE")
        image.filepath = str(path)


def validate_blend(scene):
    if (len(bpy.data.scenes) != 1 or len(bpy.data.objects) > MAX_OBJECTS
            or bpy.data.libraries or bpy.data.cache_files or bpy.data.volumes
            or bpy.data.movieclips or bpy.data.sounds or bpy.data.texts
            or any(font.filepath != "<builtin>" and not font.packed_file for font in bpy.data.fonts)):
        raise ValueError("La scène doit être autonome, sans données liées ni scripts.")
    if any(modifier.type not in ("NODES", "ARMATURE", "SUBSURF")
           for obj in scene.objects for modifier in obj.modifiers):
        raise ValueError("Modificateur non pris en charge dans l’export USD compact.")


def group_terrain(scene):
    """Preserve compact layer, zone and tile names as USD Xforms."""
    assigned = set()

    def grouping(collection, parent):
        root = bpy.data.objects.new(collection.name, None)
        collection.objects.link(root)
        root.parent = parent
        for obj in list(collection.objects):
            if obj == root or obj.type != "MESH":
                continue
            if obj in assigned:
                raise ValueError("Le maillage appartient déjà à une autre région d’export.")
            if obj.parent is None:
                # The containers use identity transforms. Local coordinates,
                # pivot and action curves survive direct parenting.
                obj.parent = root
            assigned.add(obj)
        for child in collection.children:
            grouping(child, root)

    for collection in scene.collection.children:
        if collection.name in TERRAIN:
            grouping(collection, None)


def face_budget(scene, terrain_faces):
    terrain = {
        obj for layer in scene.collection.children if layer.name in TERRAIN
        for obj in layer.all_objects
    }
    cached = {}

    def faces(obj, depth=0):
        if obj.instance_type == "COLLECTION" and obj.instance_collection:
            if depth >= 8:
                raise ValueError("Trop de niveaux d’instances pour l’export USD.")
            collection = obj.instance_collection
            if collection in cached:
                return cached[collection]
            subtotal = 0
            for child in collection.all_objects:
                subtotal += faces(child, depth + 1)
                if subtotal > MAX_FACES:
                    break
            cached[collection] = subtotal
            return subtotal
        return len(obj.data.polygons) if obj.type == "MESH" else 0

    total = max(terrain_faces, sum(faces(obj) for obj in terrain))
    for obj in scene.objects:
        if obj not in terrain:
            total += faces(obj)
        if total > MAX_FACES:
            raise ValueError("La scène et ses instances dépassent 12 millions de faces pour USD.")
    return total


def timeline(scene, animation, faces):
    start, end = scene.frame_start, scene.frame_end
    frames = end - start + 1
    if animation and (not 1 <= frames <= MAX_FRAMES or frames * faces > MAX_ANIMATED_FACES):
        raise ValueError("Réduis la durée ou le terrain pour l’export USD animé.")
    fps = scene.render.fps / scene.render.fps_base
    if not math.isfinite(fps) or not 1 <= fps <= 240:
        raise ValueError("Cadence Blender invalide pour l’export USD.")
    return {"start": start, "end": end, "fps": fps, "source_frame": scene.frame_current}


def local_assets(path):
    """Check authored asset paths before USD resolution or payload loading."""
    sublayers, assets, payloads = UsdUtils.ExtractExternalReferences(str(path))
    if sublayers or payloads or len(assets) > MAX_TEXTURES:
        raise ValueError("Dépendances USD externes ou trop nombreuses.")
    root = path.parent.resolve(strict=True)
    for raw in assets:
        rel = PurePosixPath(raw)
        if (rel.is_absolute() or "\\" in raw or ":" in raw
                or len(rel.parts) != 2 or rel.parts[0] != "textures"
                or ".." in rel.parts or rel.suffix.lower() not in {".png", ".exr"}):
            raise ValueError("Une texture USD pointe hors du dossier d’export.")
        texture = root.joinpath(*rel.parts)
        if not texture.is_file() or texture.resolve(strict=True) != texture:
            raise ValueError("Texture USD absente ou redirigée.")
    return len(set(assets))


def stage_report(path, animation, materialx):
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from usd_shot import compose, preserve_dyes
    textures = local_assets(path)
    stage = Usd.Stage.Open(str(path), load=Usd.Stage.LoadNone)
    if (not stage or stage.GetDefaultPrim().GetPath() != Sdf.Path("/Geonexis")
            or stage.GetCompositionErrors()):
        raise ValueError("Hiérarchie USD illisible.")
    if UsdGeom.GetStageUpAxis(stage) != UsdGeom.Tokens.z or UsdGeom.GetStageMetersPerUnit(stage) != 1:
        raise ValueError("Axes ou unités USD inattendus.")
    dyes = preserve_dyes(stage, bpy.data.materials)
    meshes = instances = animated_prims = materialx_outputs = 0
    for prim in stage.Traverse():
        meshes += prim.IsA(UsdGeom.Mesh)
        instances += prim.IsInstance()
        animated_prims += any(a.GetNumTimeSamples() > 1 for a in prim.GetAttributes())
        if materialx and prim.IsA(UsdShade.Material):
            materialx_outputs += bool(UsdShade.Material(prim).GetSurfaceOutput("mtlx").HasConnectedSource())
    if not meshes:
        raise ValueError("La scène USD ne contient aucun maillage.")
    return {
        "schema": SCHEMA, "file": "scene.usdc", "settings": "settings.json",
        "composition": compose(stage, path.parent), "preview_dyes": dyes,
        "animation": animation, "mesh_prims": meshes, "instances": instances,
        "textures": textures, "animated_prims": animated_prims,
        "materialx": materialx, "materialx_outputs": materialx_outputs,
    }


def publish(stage, destination):
    if os.name == "nt":
        # Windows rename publishes the directory atomically and refuses any
        # existing target, including an empty directory.
        deadline = time.monotonic() + 3.0
        while True:
            try:
                stage.rename(destination)
                return
            except OSError as error:
                # Windows indexing and endpoint scanners can temporarily
                # hold a just-written USDC or texture open.
                remaining = deadline - time.monotonic()
                if (error.winerror not in {5, 32, 33} or remaining <= 0
                        or os.path.lexists(destination)):
                    raise
                time.sleep(min(0.10, remaining))
    # POSIX rename can replace empty directories. Claim the target name
    # exclusively and expose the settings only after all assets are present.
    destination.mkdir()
    texture_folder = destination / "textures"
    moved = []
    created_textures = False
    try:
        for item in sorted(stage.iterdir(), key=lambda p: p.name == "settings.json"):
            if item.is_dir():
                texture_folder.mkdir()
                created_textures = True
                for texture in item.iterdir():
                    dest = texture_folder / texture.name
                    os.link(texture, dest)
                    moved.append(dest)
            else:
                dest = destination / item.name
                os.link(item, dest)
                moved.append(dest)
    except BaseException:
        for path in reversed(moved):
            path.unlink()
        if created_textures:
            texture_folder.rmdir()
        destination.rmdir()
        raise


def export(source, destination, animation, materialx=False):
    source, destination = candidate_paths(source, destination)
    digest = identify(source)
    bpy.context.preferences.filepaths.use_scripts_auto_execute = False
    if "FINISHED" not in bpy.ops.wm.open_mainfile(filepath=str(source), load_ui=False, use_scripts=False):
        raise ValueError("Impossible de lire la scène Blender.")
    scene = bpy.context.scene
    metadata = scene_metadata(scene)
    validate_blend(scene)
    estimated_faces = face_budget(scene, metadata["geonexis_quads"])
    frames = timeline(scene, animation, estimated_faces)
    group_terrain(scene)

    with tempfile.TemporaryDirectory(prefix=".gx-usd-", dir=destination.parent) as temp:
        scratch = Path(temp)
        prepare_images(scratch)
        stage = scratch / "bundle"
        stage.mkdir()
        path = stage / "scene.usdc"
        status = bpy.ops.wm.usd_export(
            filepath=str(path), check_existing=False, export_animation=animation,
            export_hair=False, export_materials=True, evaluation_mode="RENDER",
            use_instancing=True, export_textures_mode="NEW", overwrite_textures=False,
            relative_paths=True, root_prim_path="/Geonexis", convert_scene_units="METERS",
            convert_orientation=False, generate_preview_surface=True, convert_world_material=False,
            generate_materialx_network=materialx,
            export_curves=False, export_volumes=False, allow_unicode=False,
            custom_properties_namespace="geonexis",
        )
        if "FINISHED" not in status or not path.is_file():
            raise ValueError("Blender n’a pas produit le fichier USD.")
        report = stage_report(path, animation, materialx)
        if identify(source) != digest:
            raise ValueError("La scène Blender a changé pendant l’export USD.")
        settings = {
            **report, "source": {"name": source.name, "sha256": digest},
            "generator": {"blender": bpy.app.version_string, "usd": ".".join(map(str, Usd.GetVersion()))},
            "coordinates": {"up": "Z", "meters_per_unit": 1.0},
            "timeline": frames, "scene": metadata, "materials": "UsdPreviewSurface",
            "estimated_faces": estimated_faces,
        }
        with (stage / "settings.json").open("x", encoding="utf-8") as file:
            json.dump(settings, file, ensure_ascii=False, indent=2, allow_nan=False)
            file.write("\n")
        publish(stage, destination)
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--animation", action="store_true")
    parser.add_argument("--materialx", action="store_true")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    report = export(args.source, args.directory, args.animation, args.materialx)
    print("GEONEXIS_USD", json.dumps(report, ensure_ascii=False), flush=True)


if __name__ == "__main__":
    main()
