# Changelog

[Documentation](README.md) · [English translations of historical commits](#historical-commit-messages)

## 0.7.1 Rivage

- Test mesh bounds within sectors during close navigation. Limit temporary prototype lookups to 32,768 points at a time.
- Add optional sloped water and lava, biome colour blending, plant displacement and adjustable cave filtering for compact Java exports.
- Add material controls, animated texture keyframes and [MiEx preset mappings](parite-miex.md#rivage-import-contract). Preserve the previous static appearance by default.
- Keep the Orbit installation separate. See the [test report](export-071.md) for measured performance and remaining limitations.

## 0.7.1 Orbit — large world navigation

- Explore a close-up view while keeping the full world available for rendering. The launcher anticipates camera rotation and temporarily hides sectors outside the view and orbit. Press **Esc** to restore the initial foreground.
- On a 1,536 × 1,024 block map, median close-up performance increased from 9.07 to 18.51 FPS on the same file. Peak RAM dropped from 8.23 to 5.67 GiB. The full panorama reached 12.11 FPS. Large camera jumps can still take several seconds. See the [Windows benchmarks and limitations](export-071.md).
- Reuse small textured rectangles in Geometry Nodes and select the Anvil reader count based on available memory.
- Recover completed Rust mesh batches after interruption. Geonexis validates the grid and palette again, then Blender rebuilds the scene.
- Save and reload up to 128 independent regions, each with its own output file. Import the MiEx `runRaytracingOptimiser` setting. Ray tracing partitions are optional.
- Read four decoration slots from Java pot NBT and use the matching client textures.

### Earlier 0.7.1 builds

- Adaptive navigation reached 11.51 FPS and a median peak of 8.35 GiB across three openings of the 1,536 × 1,024 map. Merge offset planes and UV strips along compatible axes, reuse subsets of prototypes and adjust loading batches to available Windows RAM.
- Add texture-specific merge exclusions and partial support for MiEx `runOptimiser`, `runFaceOptimiser` and `noFaceOptimisation`.
- Introduce the 8 × 8 navigation profile, group frequent unit faces by block and load zones progressively. The original navigation build reached a median of 21.15 FPS over three openings of the full 1,024² map in Blender 5.3.1.
- Save completed sector visibility in an optional work directory and select a named region from MiEx JSON settings.
- Estimate active and full-scene costs before export. Support compact selections up to 6,144 chunks within content budgets.
- Merge equivalent tiles and compatible cutout foliage. Share rectangles with repeating UVs and remove the model index after Geometry Nodes selects the instance.
- Use flat shading to avoid black patches on opposing leaf faces. [Validation and comparisons](export-071.md).

## 0.7.0 — maps of 4,096 chunks

- Read Anvil chunks concurrently in deterministic order and compress sections losslessly in memory. Repeated faces can share a model after merging.
- Start with marked sectors visible while keeping the background in renders. Track progress by sector and cancel before publishing. Native presets store the new options. [Windows results](export-070.md).
- Build a static seated copper golem statue from Java client assets when a pack supplies no geometry.

## 0.6.9 — large textured Java scenes

- Use a shared Rust grid, repeating UVs, a prototype library and one Blender session per selection. Preserve slanted and overhanging pack geometry.
- Export a self-contained compact scene while retaining the tiled workflow. [Windows tests](export-069.md) · [Roadmap](feuille-de-route-java.md).

## 0.6.8 — selection, filtering and single-file export

- Filter by family, identifier, block volume, sector and cavity. Select individual blocks, custom origins and presets.
- Add static Rust models for chests and skeleton skulls while preserving explicit pack models.
- Assemble Blender scenes automatically, share compatible images and generated materials, compress losslessly and verify the file before publication.
- Use conservative occlusion for selected block overrides and skip Blender launches for empty filtered sectors. [Results](export-068.md).

## 0.6.7 — native map navigation

- Connect the Anvil reader directly to the Rust window. Share a bounded surface cache per dimension across tiles and close zoom levels.
- Read every column at close range in Balanced and Detail modes. Add four-neighbor relief, water depth, biome tints and fallback colors for tinted materials.
- Add an elevation view, block coordinates on hover, precise teleport coordinates, scale and framing controls. [Windows tests](carte-067.md).
- Keep 0.6.5 as a separate fallback. The intermediate 0.6.6 build added reopening of sector batches. The 0.6.7 tests focus on the map.

## 0.6.5 — map profiles and parallel sectors

- Add Economy, Balanced and Detail profiles. Balanced is the default. Profiles affect 2D loading, refinement and caching only.
- Process one sector at a time by default or two when resources allow. Scene quality stays unchanged. Comparable timing data was unavailable.
- Separate UI, preview tasks and export dispatch in the Rust app while preserving the launcher and workflow.

## 0.6.4 — pack colors and large textured exports

- Use the average color of each resolved top face in the relief map. Hover to identify blocks. The map shows average colors rather than full texture patterns.
- Select a local client JAR automatically only when its version matches `level.dat` and the user has not already chosen base assets. Share pack order between the map and Blender.
- Split dense sectors while retaining resolution. Adapt viewport framing to scene size and bound assembly costs.
- Outstanding work included special models, geometry seams, export LOD and MiEx comparisons.

## 0.6.3 — biomes, detailed maps and cave filtering

- Refine surface tiles progressively at world scale. Display biome identifiers read from the save.
- Make Minecraft textures the default in Blender and retain the basic untextured option.
- Hide enclosed cavities in OBJ and basic Blender exports while preserving open entrances. Leave the Minecraft save unchanged.

## 0.6.2 — Blender scene presets

- Add raw terrain, daylight preview and isometric framing. Keep one editable camera and lighting setup per assembled scene. Rendering remains manual.

## 0.6.1 — map detail and export options

- Refine close previews from four to two to one block per sample while retaining the previous image. Adapt the grid to zoom.
- Add X/Z navigation, selection editing, foreground marking, foreground and background organization in Blender and partial MiEx JSON import.
- Make coplanar merging configurable for basic geometry.

## 0.6 and earlier

- **0.6** — Sample terrain from stored chunks, including at distant zoom levels, and load it in tiles.
- **0.5** — Index a Java save, list dimensions, display the world map and export Blender sectors with an assembly manifest.
- **0.4** — Introduce the native Rust window, navigation, pack selection and vertical cropping.
- **0.3** — Export the first textured Blender scenes using Java pack models and images.
- **0.2** — Open a world, select an area and create a Blender file from the prototype.
- **0.1** — Export Anvil terrain to OBJ in Rust with face culling and greedy meshing.

[User guide](utilisation.md) · [Blender guide](export-blender.md) · [MiEx feature comparison](parite-miex.md)

## Historical commit messages

These English translations link to the original French commits. Their identifiers and history are unchanged.

### [ac571d5](https://github.com/TsumunDev/Geonexis-/commit/ac571d5bda3185b4147a2606ac4f304ebce0ac64) — perf: speed up exploration and resume sector processing in 0.7.1

Prepare sectors around the view and share repeated rectangles. Adjust the reader count to available RAM and resume validated mesh generation.

Add region batches, ray tracing partitions and Java pot patterns. Document the measurements and their limitations.

### [bd840c0](https://github.com/TsumunDev/Geonexis-/commit/bd840c0aebc0b94b1b6cbae5c20df29b0d2cf0cb) — perf: optimize large map navigation in Geonexis 0.7.1

Merge planes and UV strips along compatible axes. Reduce the number of instance points and adapt loading to available RAM. Integrate visibility recovery, MiEx settings and Blender measurements.

### [65faa4d](https://github.com/TsumunDev/Geonexis-/commit/65faa4dd6e1700537cdfe194ef1e5747b446c9ab) — feat: release Geonexis 0.7.0 and its Java roadmap

Combine the Rust engine, native window and Blender bridge to export textured selections as self-contained scenes.

Document the Windows build, measurements and full-view limitations. Prepare the handoff for work on memory and export cost, including validation criteria for future versions.
