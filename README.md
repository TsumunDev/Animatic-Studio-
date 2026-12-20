# Geonexis

**Export Minecraft Java worlds to Blender.** Explore a read-only 2D map, select an area and save it as a self-contained, textured `.blend` or a geometry-only OBJ. The native interface and engine use Rust. A Python bridge resolves Minecraft resources and builds the scene inside Blender.

[Documentation](docs/README.md) · [Release history](docs/CHANGELOG.md) · [Benchmarks](benchmarks/README.md) · [Java roadmap](docs/feuille-de-route-java.md) · [MiEx comparison](docs/parite-miex.md)

## Build on Windows

You need stable Rust with Cargo, a compatible Windows toolchain and PowerShell. The native app requires Rust 1.95 or later. Supply your own Java world, matching Minecraft client JAR, resource packs and Blender installation.

From the repository root, run the following command once.

```powershell
.\build-windows.ps1
```

The [build script](build-windows.ps1) uses both Cargo lockfiles and puts the engine, native app and Blender bridge in `releases/0.7.1-rivage/`. It refuses to overwrite an existing installation. See the [build guide](docs/architecture-pratique.md) for manual builds.

If you already have a compiled copy, double-click [Lancer-Geonexis.cmd](Lancer-Geonexis.cmd) or run `releases/0.7.1-rivage/bin/geonexis-native.exe`.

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

**0.7.1 Rivage** measured 15.95 FPS in the median of five close orbits on the 1,536 × 1,024 map below. Median peak Blender RAM was 5.36 GiB. The full panorama measured 9.02 FPS in one completed run. All 96 sectors matched the stored Orbit geometry, UVs and packed images. The 30 FPS target remains open. See [Rivage results and limitations](docs/export-071.md).

On a 1,536 × 1,024 block Java 26.3 map, Orbit reached **18.51 FPS** in a close orbit and **9.07 FPS** at the same camera position with all 96 sectors active. Median peak RAM fell from 8.23 to 5.67 GiB. The full panorama reached **12.11 FPS**. These are medians from three runs on Windows 11 with Blender 5.3.1, Vulkan and an RTX 2050 in a 1,048 × 683 textured solid viewport. See the [commands and measurements](docs/export-071.md).

Compact mode accepts up to **6,144 chunks**. Face, section and instance budgets can stop smaller exports. Fluid surfaces, biome colors, animation and some special blocks still have limitations. Decorated pots use client textures and four NBT decoration slots.

## Further reading

- [Development handoff](docs/HANDOFF.md)
- [0.7.0 baseline and test protocol](docs/export-070.md)
- [512 × 512 comparison with MiEx](docs/export-069.md)
- [Filters, exclusions and individual objects](docs/export-068.md)
