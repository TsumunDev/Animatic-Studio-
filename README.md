# Animatic Studio

**Direct a Minecraft animatic and hand the scene to Blender.** Explore a read-only 2D map, select an area and save it as a self-contained, textured `.blend` or a geometry-only OBJ. The native interface and engine use Rust. A Python bridge resolves Minecraft resources and builds the scene inside Blender.

[Documentation](docs/README.md) · [Release history](docs/CHANGELOG.md) · [Benchmarks](benchmarks/README.md) · [Java roadmap](docs/feuille-de-route-java.md) · [MiEx comparison](docs/parite-miex.md)

## Studio 2.5.1-beta · Projection

Use **Carte → Lieux et prises → Projection** to screen a saved episode,
compare two versions and keep a framing decision across a recut. See the
[screening workflow](docs/utilisation.md#screen-an-episode).

## Studio 2.5.0-beta.1 · Fichiers

Open a folder from Home or use **Fichiers** inside a project. Read Markdown,
inspect photos and local media, and keep file tabs beside the folder tree.
The Home toolbar wraps at compact widths and the session bar provides
back, forward and file search. See the [file workspace guide](docs/utilisation.md#read-documents-and-media).

## Studio 2.5.0-beta · Orchestre

Use **Carte → Lieux et prises → Agents · Épisode** to hand over a local script
for the current episode. Follow scene preparation and reopen the same pass
to read its timed cards or return to an editable scene. See the
[episode handoff](docs/utilisation.md#prepare-and-review-an-episode).

## Studio 2.4.1-beta · Welt

In **Carte → Édition**, raise or lower the natural surface in the current
selection. Preview a stroke, accept it for the **Plateau 3D**, or restore the
previous accepted relief. **Échange .world…** opens the separate Welt bridge.
See the [terrain workflow](docs/utilisation.md#edit-terrain-in-carte).

## Studio 2.4.0-beta · Passerelles

Use **Retour de production** in the shot inspector to check a Blender PNG
sequence, compare it with the current reference and accept it explicitly.
A complete check and its receipt remain available on reopening. **Exporter
l’image…** on the storyboard saves a PNG of the selected panels using the
board’s layout. See the [local rehearsal and current scope](docs/HANDOFF/README.md).

## Studio 2.3.0-beta · Décor

Open **Carte → Lieux et prises → Itinéraire et scènes** to mark the departure,
save scene footprints and draw an annotated route. Select a planned frame or
reopen the exact coverage of a verified Blender take. The source Java save is
read-only. **Tâches** can verify a saved stage in a separate process. See the
[route and scene coverage guide](docs/utilisation.md#map-an-episode)
and the [current handoff](docs/HANDOFF/README.md).

## Studio 2.2.2-beta.1 · Explorateur

Open **Fichiers** in a project to browse its real folder tree. Preview a PNG, WAV
or Blockbench file, keep it in a dedicated tab and return to the same stage or
storyboard. See [the workflow and local checks](docs/SPRINTS/2.0/PROJECT-EXPLORER.md#local-verification).

## Studio 2.2.2-beta · Réalisation

The Windows candidate adds a directing proposal in the shot inspector and carries the temporary actor-eye view and verified Blender workflow from Plateau et Blender. See the [directing recipe](docs/utilisation.md#direct-a-shot-and-open-blender) and the [current handoff](docs/HANDOFF/README.md).

## Studio 2.2.0-beta · Animatique

The Windows launcher opens the local Animatique candidate with checked native media export, direct camera cuts, separate FR and EN edits and a new-tab button in the project bar. See the [recipe](docs/utilisation.md#edit-an-animatic), [Animatique evidence](docs/HANDOFF/2.2.0-beta.md) and [Fidélité evidence](docs/HANDOFF/2.1.2-beta.md).

## Studio 2.1.1-beta · Atelier

The local Windows candidate includes Accueil and Atelier. Start **Animatic Studio.exe**, open a stage and use **Ajouter un personnage**. See the [workspace guide](docs/utilisation.md#first-actor-and-resources) and [local verification](docs/HANDOFF/2.1.1-beta.md). Keep a project copy when testing new storyboard references with older builds.

## Studio 2.1.0-beta · Accueil

Open a Java world, select a rectangle and choose **Plateau 3D**. The project and the map keep separate entries. See [getting started](docs/utilisation.md#start-on-a-new-map) and [local verification](docs/HANDOFF/2.1.0-beta.md).

## Studio 2.0.0-beta · Répétition générale

**Rehearsal baseline · Beta 2.0.** The alpha phase is complete. Beta milestones continue with 2.1, 2.2, 2.3, 2.4 and later versions. The director decides when to begin release qualification.

Open the local **La rive - Répétition générale** shortcut under `examples/Studio-2.0.0-beta`. The rehearsal uses six shots over 18 seconds. In **Storyboard → Revue → Répétition générale**, go to the line at 168, the chest contact at 240 or the last image at 431. Use **Mémoriser cette reprise** to save the playhead and selection. See the [rehearsal record](docs/HANDOFF/2.0.0-beta.md) for what was verified and what needs director review.

## Studio 1.9.4 · Robustesse

Use shot cards and a contact sheet to direct a cut. Compare location states, try one revised camera in a Blender copy and review grouped camera alternatives. Recover an earlier cut from its project card. See the [five local handoffs](docs/HANDOFF/1.9.4.md) for limits and acceptance checks.

Resume a saved crop, compare the stage with a Java screenshot, audition a Blockbench performance and hand the camera from one subject to another. See the [release checks](docs/HANDOFF/1.9.4.md).

Reopen a world before your first export, follow an actor across a camera move, check the edge of the loaded terrain, reuse an actor's pose and open the current frame in a checked Blender copy. Use **Revue** to export a silent or sound-reference MP4 or a working copy for FilmCraft, SoundCraft or EffectCraft. Try the two-target example in `examples/Studio-1.9.4`. The original travel test remains in `examples/Studio-1.8.0`.

Compare two framings at the same instant in **Scène → Essayer un raccord…**. Test a new cut, discard it or publish both decisions together. A shared proposal can open the same viewer. In **Storyboard → Revue**, generate fresh stills for an editorial review.

Open **Animatic Studio.exe** at the repository root. Start in **Plateau 3D**. Drag a local Blockbench file to the ground, choose a clip and save a starting point with **Scène → Définir la situation initiale…**. Use **F** to find the actor, **0** to cycle cameras and **V** to return to the free view. Right-click a shot in the storyboard or timeline to edit it. Use **Blender** for a checked scene copy. See the [director’s test](docs/HANDOFF/2.0.0-beta.md) and [remaining 2.0 work](docs/SPRINTS/SPRINT-STUDIO.md).

## Stage controls

Select an actor in **Décor et acteurs**. Drag the gold **Lacet** ring to turn, drag its centre vertically to resize the entire instance, choose **Monde** or **Locaux** to move, or hold **Ctrl** while dragging X or Z to follow the ground. **Shift** snaps, **Esc** cancels and **Ctrl+Z** undoes a gesture. Compare a [proposed pose](docs/utilisation.md#share-the-current-stage) in the free view and monitor before applying it. Inspect the opening through a door or trapdoor with a compatible Java client. Switch **Jour** to **New World** or **Aube** for directional terrain shadows and adjustable shadows from moving actors and props.

Point at a step and press **G** to orbit around it. Toggle the monitor margins in **Vue → Disposition**. Check the framing in **Jour**, **Nuit** or **Silhouettes**. Dry stairs now use compatible Java models, including inner and outer corners. Share a clean 3D still from **Vue libre** or **Moniteur** with the local Codex host. The director controls each capture. See [sharing and withdrawal](docs/utilisation.md#share-the-current-stage).

Open a Java world directly. **F6** shows places and takes. **F7** opens export, resource packs and the PNG conflict check. **Paramètres → Interface** provides seven accents and RGB controls. On a shared stage, ask for the camera list and resource health. **Inspecter** follows the pointed face through dry slab openings.

Use **Ctrl+F**, the arrow keys and **F4** to find a project and inspect its sources. In **Plateau 3D**, **Partager avec Codex** exposes the live stage to the configured local host until stopped. Dry Java slabs can now use their client models and pack textures, with fractional foot placement.

Compare shared sets, locate a moved production by identity and try a different terrain frame without losing the map draft. **Inspecter** identifies the loaded surface and its pack. The optional [local connector](docs/utilisation.md#local-connector) reports saved and live cameras separately. Review a proposed camera on the stage before applying it. [Evidence and remaining checks](docs/HANDOFF/1.5.1.md#studio-151--plateau).

[Current studio priorities](docs/feuille-de-route-java.md#current-studio-order) · [Full sprint](docs/SPRINTS/SPRINT-STUDIO.md) · [Next chat](docs/RESTART-STUDIO.md) · [2.0 brainstorm](docs/SPRINTS/BRAINSTORM-2.0.md) · [Resume here](docs/HANDOFF/README.md)

Right-click a project card or use **…** for library actions. Start `Animatic Studio.exe` to browse local projects. Open a project, frame an area on the map and choose **Plateau 3D**. Fly through the Java terrain, press **C** and keep the shot visible in its own monitor. The [stage guide](docs/utilisation.md#project-library-and-3d-stage) covers camera controls and checked Blender copies. The native preview uses supported Java block models and local pack textures for framing, with a fallback for unsupported blocks.

Switch to **Décor et acteurs** to [stage a performance](docs/utilisation.md#sets-and-actors). Place props and actors on the terrain, pose bones, attach props, play clips and follow the same frame through the stage monitor and the edit. The preview samples the registered client and packs. Choose a Java skin, archive a textured Blockbench model, brush the surface or reopen a matching Blender set in a fresh copy. The map groups tools by task. Use **Interface** to resize the bar or change the accent colour.

Choose **+ Plan** or open **Storyboard** to build a [storyboard and animatic](docs/utilisation.md#storyboard-and-animatic). Scrub the same 24 fps sequence on the stage, inspect a cut, roll it one frame and replay the movement in the camera monitor. **Revue** writes a versioned shot list and a 24 fps video EDL.

## Java 1.0 and Studio 1.1

The local Java 1.0 distribution keeps the tested Faune exporter, including the native application, matching engine and Blender bridge. Start `_archive/1.0.0-java/bin/geonexis-native.exe` where installed. See the [Java validation record](docs/HANDOFF/JAVA.md#java-qualification) for the tested cases and gaps.

The [Studio development build](docs/utilisation.md#studio-projects) adds a compact immediate-mode desktop, scouting, saved locations and checked Blender takes. [Local MCP](docs/utilisation.md#local-connector) and [Welt](integrations/welt/README.md) are optional. The ordinary Java explorer still runs on its own.

## Build on Windows

You need stable Rust with Cargo, a compatible Windows toolchain and PowerShell. The native app requires Rust 1.95 or later. Supply your own Java world, matching Minecraft client JAR, resource packs and Blender installation.

From the repository root, run the following command once.

```powershell
.\build-windows.ps1
```

The [build script](build-windows.ps1) uses both Cargo lockfiles and puts the engine, native app and Blender bridge in `releases/2.4.0-beta-passerelles-r3/`. It refuses to overwrite an existing installation. See the [build guide](docs/architecture-pratique.md) for manual builds.

Run `Animatic Studio.exe` for [saved creatures and Blender skeletons](docs/utilisation.md#saved-creatures), [visible equipment and motion](docs/utilisation.md#equipment-and-motion), [USD exchange](docs/utilisation.md#usd-exchange), [saved entity anchors](docs/utilisation.md#saved-entity-anchors), [aligned regions and viewport relief](docs/utilisation.md#regions-and-viewport-relief), [texture conflicts](docs/utilisation.md#texture-priority), [filters](docs/utilisation.md#filters-and-occlusion), [water and biomes](docs/utilisation.md#water-and-biomes), [precise selection](docs/utilisation.md#map-and-selection) and [interrupted exports](docs/HANDOFF/RIVAGE.md#rivage-recovery).

## Export your first textured scene

The current interface is in French. The labels below match what you will see in the app.

1. Close the world in Minecraft. In **Monde…** (World), open a copy of the save and select a Java dimension. Drag on the map or enter inclusive chunk coordinates in **Bornes…** (Bounds).
2. Select the matching client JAR and any resource packs. The first pack wins. Set the Blender executable under **Outils** (Tools) if needed. Compact export uses Blender’s bundled Python. Other workflows may require a separate Python interpreter.
3. Choose **Blender (.blend)** and **Textures Minecraft**. Keep compact mode enabled. Start with a small area. For a large map, select **Navigation 8 × 8** and **Préparer l’ouverture progressive** (Prepare progressive loading). Animatic Studio uses your marked foreground or defaults to the center.
4. Click **Exporter…**, review any **Export étendu** warning and choose a new file outside the save directory. If unavailable, check the selection and required tools in the export inspector.

## Customize a compact export

In **Eau, biomes et grottes**, enable sloped fluids, Java biome colours, plant offsets or cave analysis. **Matériaux et animation Java** controls sidedness, overlapping surfaces, tint, transparency, emission and texture playback. These options are off or neutral by default. See the [Rivage guide](docs/utilisation.md#rivage-settings-in-the-compact-textured-exporter) and [MiEx mappings](docs/parite-miex.md#rivage-import-contract).

## Navigate large maps

| Goal | Action |
|---|---|
| Explore at close range | Select **Explorer de près…** on a recent compact export with a foreground. Geometry Nodes evaluate the sectors around your view and anticipated orbit. Press **Esc** to restore the initial foreground before editing. |
| See the entire map | Select **Ouvrir toute la carte par zones…**. Blender adds zones progressively. Press **Esc** to stop loading more zones. |
| Keep the saved visibility | Open the `.blend` directly in Blender. |

Close-range exploration temporarily hides off-screen objects and sectors outside the anticipated orbit. All sectors stay in the file and remain available for rendering. Large jumps can take several seconds to settle. **Fusion par texture** lets you disable face merging for selected textures. The [export guide](docs/utilisation.md#export-071) covers independent regions, ray tracing partitions, MiEx settings and interrupted exports.

## Measured performance and limits

**0.7.1 Rivage** measured 15.95 FPS in the median of five close orbits on the 1,536 × 1,024 map below. Median peak Blender RAM was 5.36 GiB. The full panorama measured 9.02 FPS in one completed run. All 96 sectors matched the stored Orbit geometry, UVs and packed images. See [Rivage results and limitations](docs/export-071.md).

On a 1,536 × 1,024 block Java 26.3 map, Orbit reached **18.51 FPS** in a close orbit and **9.07 FPS** at the same camera position with all 96 sectors active. Median peak RAM fell from 8.23 to 5.67 GiB. The full panorama reached **12.11 FPS**. These are medians from three runs on Windows 11 with Blender 5.3.1, Vulkan and an RTX 2050 in a 1,048 × 683 textured solid viewport. See the [commands and measurements](docs/export-071.md).

Compact mode accepts up to **6,144 chunks**. Face, section and instance budgets can stop smaller exports. Fluid surfaces, biome colors, animation and some special blocks still have limitations. Decorated pots use client textures and four NBT decoration slots.

## Further reading

- [Development handoff](docs/HANDOFF/README.md)
- [0.7.0 baseline and test protocol](docs/export-070.md)
- [512 × 512 comparison with MiEx](docs/export-069.md)
- [Filters, exclusions and individual objects](docs/export-068.md)
