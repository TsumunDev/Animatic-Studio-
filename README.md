# Geonexis

**Direct a Minecraft animatic and hand the scene to Blender.** Explore a read-only 2D map, select an area and save it as a self-contained, textured `.blend` or a geometry-only OBJ. The native interface and engine use Rust. A Python bridge resolves Minecraft resources and builds the scene inside Blender.

[Documentation](docs/README.md) · [Release history](docs/CHANGELOG.md) · [Benchmarks](benchmarks/README.md) · [Java roadmap](docs/feuille-de-route-java.md) · [MiEx comparison](docs/parite-miex.md)

## Studio 1.5.1 · Plateau

Select an actor in **Décor et acteurs**. Drag the gold **Lacet** ring to turn, drag its centre vertically to resize the entire instance, choose **Monde** or **Locaux** to move, or hold **Ctrl** while dragging X or Z to follow the ground. **Shift** snaps, **Esc** cancels and **Ctrl+Z** undoes a gesture. Compare a [proposed pose](docs/utilisation.md#share-the-current-stage) in the free view and monitor before applying it. Inspect the opening through a door or trapdoor with a compatible Java client. Switch **Jour** to **New World** or **Aube** for directional terrain shadows and adjustable shadows from moving actors and props.

Point at a step and press **G** to orbit around it. Toggle the monitor margins in **Disposition**. Check the framing in **Jour**, **Nuit** or **Silhouettes**. Dry stairs now use compatible Java models, including inner and outer corners. Share a clean 3D still from **Vue libre** or **Moniteur** with the local Codex host. The director controls each capture. See [sharing and withdrawal](docs/utilisation.md#share-the-current-stage).

Open a Java world directly. **F6** shows places and takes. **F7** opens export, resource packs and the PNG conflict check. **Interface** provides seven accents and RGB controls. On a shared stage, ask for the camera list and resource health. **Inspecter** follows the pointed face through dry slab openings.

Use **Ctrl+F**, the arrow keys and **F4** to find a project and inspect its sources. In **Plateau 3D**, **Partager avec Codex** exposes the live stage to the configured local host until stopped. Dry Java slabs can now use their client models and pack textures, with fractional foot placement.

Compare shared sets, locate a moved production by identity and try a different terrain frame without losing the map draft. **Inspecter** identifies the loaded surface and its pack. The optional [local connector](docs/utilisation.md#local-connector) reports saved and live cameras separately. Review a proposed camera on the stage before applying it. [Evidence and remaining checks](docs/HANDOFF.md#studio-151--plateau).

[Current studio priorities](docs/feuille-de-route-java.md#current-studio-order) · [Full sprint](docs/SPRINT-STUDIO.md) · [Restart prompt](docs/RESTART-STUDIO.md)

Right-click a project card or use **…** for library actions. Start `releases/1.5.1-plateau/bin/geonexis-native.exe` to browse local projects. Open a project, frame an area on the map and choose **Plateau 3D**. Fly through the Java terrain, press **C** and keep the shot visible in its own monitor. The [stage guide](docs/utilisation.md#project-library-and-3d-stage) covers camera controls and checked Blender copies. The native preview uses simplified block geometry for framing.

Switch to **Décor et acteurs** to [stage a performance](docs/utilisation.md#sets-and-actors). Place props and actors on the terrain, pose bones, attach props, play clips and follow the same frame through the stage monitor and the edit. The preview samples the registered client and packs. Choose a Java skin, archive a textured Blockbench model, brush the surface or reopen a matching Blender set in a fresh copy. The map groups tools by task. Use **Interface** to resize the bar or change the accent colour.

Choose **+ Plan** or open **Planche** to build a [storyboard and animatic](docs/utilisation.md#storyboard-and-animatic). Scrub the same 24 fps sequence on the stage, inspect a cut, roll it one frame and replay the movement in the camera monitor. **Revue** writes a versioned shot list and a 24 fps video EDL.

## Java 1.0 and Studio 1.1

The local Java 1.0 distribution keeps the tested Faune exporter, including the native application, matching engine and Blender bridge. Start `releases/1.0.0-java/bin/geonexis-native.exe` where installed. See the [Java validation record](docs/HANDOFF.md#java-qualification) for the tested cases and gaps.

The [Studio development build](docs/utilisation.md#studio-projects) adds a compact immediate-mode desktop, scouting, saved locations and checked Blender takes. [Local MCP](docs/utilisation.md#local-connector) and [Welt](integrations/welt/README.md) are optional. The ordinary Java explorer still runs on its own.

## Build on Windows

You need stable Rust with Cargo, a compatible Windows toolchain and PowerShell. The native app requires Rust 1.95 or later. Supply your own Java world, matching Minecraft client JAR, resource packs and Blender installation.

From the repository root, run the following command once.

```powershell
.\build-windows.ps1
```

The [build script](build-windows.ps1) uses both Cargo lockfiles and puts the engine, native app and Blender bridge in `releases/1.5.1-plateau/`. It refuses to overwrite an existing installation. See the [build guide](docs/architecture-pratique.md) for manual builds.

Run `releases/1.5.1-plateau/bin/geonexis-native.exe` for [saved creatures and Blender skeletons](docs/utilisation.md#saved-creatures), [visible equipment and motion](docs/utilisation.md#equipment-and-motion), [USD exchange](docs/utilisation.md#usd-exchange), [saved entity anchors](docs/utilisation.md#saved-entity-anchors), [aligned regions and viewport relief](docs/utilisation.md#regions-and-viewport-relief), [texture conflicts](docs/utilisation.md#texture-priority), [filters](docs/utilisation.md#filters-and-occlusion), [water and biomes](docs/utilisation.md#water-and-biomes), [precise selection](docs/utilisation.md#map-and-selection) and [interrupted exports](docs/HANDOFF.md#rivage-recovery).

## Export your first textured scene

The current interface is in French. The labels below match what you will see in the app.

1. Close the world in Minecraft. In **Monde…** (World), open a copy of the save and select a Java dimension. Drag on the map or enter inclusive chunk coordinates in **Bornes…** (Bounds).
2. Select the matching client JAR and any resource packs. The first pack wins. Set the Blender executable under **Outils** (Tools) if needed. Compact export uses Blender’s bundled Python. Other workflows may require a separate Python interpreter.
3. Choose **Blender (.blend)** and **Textures Minecraft**. Keep compact mode enabled. Start with a small area. For a large map, select **Navigation 8 × 8** and **Préparer l’ouverture progressive** (Prepare progressive loading). Geonexis uses your marked foreground or defaults to the center.
4. Check **Estimation avant export** (Export estimate), especially the memory estimate for the full view. Click **Exporter…** and choose a new file outside the save directory.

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

- [Development handoff](docs/HANDOFF.md)
- [0.7.0 baseline and test protocol](docs/export-070.md)
- [512 × 512 comparison with MiEx](docs/export-069.md)
- [Filters, exclusions and individual objects](docs/export-068.md)
