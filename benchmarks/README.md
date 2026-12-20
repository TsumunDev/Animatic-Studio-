# Benchmarking Geonexis

See the [0.7.1 protocol](../docs/export-071.md), [recorded results](qa-0.7.1/) and [MiEx comparison](../docs/export-069.md). Worlds, older binaries and benchmark scenes remain local.

## Studio 1.5.1

Run the [installed checks](../docs/HANDOFF.md#studio-151--plateau) with fresh output directories. The [shared MCP contract](mcp_contract.py) pins the expected desktop version and eight studio tools independently of the application. The scene and slab checks open explicit project sessions. The host check exercises the configured app-server. Run each script directly with Python assertions enabled. Keep project fixtures and generated images local.

## Studio 1.4.1

Generate a local textured variation with `python benchmarks/prepare_stage_owl.py CLIENT.jar DESTINATION.bbmodel` from the repository root. Supply your own client and a fresh destination. The [generator](prepare_stage_owl.py) embeds eight PNGs and rotates the ear tufts. Keep resource files, the resulting model, project copies and captures local. Inspect the archived model on a second placement and check both wings in a reopened Blender copy.

The [owl fixture](fixtures/Chouette.bbmodel) is an original, untextured model with 43 cubes, six bones and two looping clips. The [native tests](../native/src/stage/performance/blockbench/tests.rs) check import, scene persistence and both wing chains. The [Vallée procedure](../docs/HANDOFF.md#studio-14--scene) covers the real stage. Run the independent [performance](check_stage_performance.py) and [linked terrain](check_stage_candidate.py) checks in a disposable Blender session.

### FilmCraft still review

Run the [headless check](check_review.py) on your own local inputs. Use an absolute path to the trusted FilmCraft CLI, an existing review folder, a fresh output directory and one small PNG per shot in timeline order. The tested CLI is 0.21.1. The check compares the manifest and EDL, imports the fixed-format EDL, links the images in a separate project, fits them to frame and checks boundaries after reopening. Select the stills yourself. Cache slot names can be reused.

```powershell
python -B benchmarks/check_review.py create $cli $review $newDirectory @images
python -B benchmarks/check_review.py verify $newDirectory
```

The verify command checks for changes since creation. Preserve any manual edits and use a new directory for the next cut. Keep all project media together. This check covers silent timing and framing only.

## Java qualification

[Windows reference runs](../docs/HANDOFF.md#java-qualification) use [qualify-windows.ps1](qualify-windows.ps1) to export and reopen three cuts, compare each pass with the first and record process times, memory and input hashes. Keep logs, input paths and local pack details private. See [the workshop](../docs/HANDOFF.md#equipment-and-motion) for equipment close-ups, loop checks and [USD verification](../docs/HANDOFF.md#usd-exchange).

[Saved creature checks](../docs/HANDOFF.md#saved-creatures) use [the Blender fixture](check_mobs.py), [the USD skin and socket comparison](check_mob_usd.py) and [the closed-save sampler](check_saved_mobs.py). Keep all client textures, binary scenes, save files and rendered evidence local.

## Blender navigation

Use PowerShell 7 and [viewport-windows.ps1](viewport-windows.ps1) with a trusted local scene and a new report filename. See the [Rivage results](qa-0.7.1/rivage/), [Orbit results](qa-0.7.1/orbit/) and [adaptive results](qa-0.7.1/adaptive/).

```powershell
./benchmarks/viewport-windows.ps1 -Blender $blender -Scene $scene -Report $report -Mode progressive -Backend auto
```

| Mode | Measurement |
|---|---|
| `initial` | Saved opening view |
| `steps`, `full-steps` | Staged visibility changes. Each subsequent stage starts when visibility changes. |
| `all-tiles` | All tiles enabled at once |
| `progressive` | Full view after progressive loading. `open_first_draw_s` includes the wait for all zones. |
| `progressive-close` | Close-up centered at distance 160 and target Y 80 with all zones active |
| `follow` | Close-range exploration with visibility checks |
| `travel` | Camera jumps and restoration of visibility on saving a temporary copy |

Choose `auto`, `opengl` or `vulkan`. The report identifies the actual backend. The default process memory guard is 9,200 MiB. Record the limit and any early stops for each run. Use `compact_surface.py -- --group-8` to compare 2- and 8-chunk grids by grouping sectors spatially.

## Legacy OBJ benchmark

Use Python 3.9 or later with assertions enabled. From the repository root, build in release mode. Generate a synthetic world in a new directory. You can substitute a world or region directory for `demo-world` in the export commands. Use new output names. On Windows, use `python` and `target/release/geonexis.exe`. Coordinates are inclusive chunk bounds.

```sh
cargo build --release --locked
python3 fixtures/generate_demo.py demo-world
python3 benchmarks/run.py target/release/geonexis demo-world -1 -1 0 0 --warmups 1 --runs 5 --exact-surface --label demo --output results.json
target/release/geonexis export demo-world demo.obj -1 -1 0 0 --greedy
python3 benchmarks/inspect_obj.py demo.obj --exact-surface
blender -b --factory-startup --python-exit-code 1 -P benchmarks/blender_smoke.py -- demo.obj --report import-blender.json
```

### Timing and memory

Each trial starts a native process. The system cache stays warm. The benchmark alternates the order of culling and greedy modes, reports raw values and medians and retains a CLI log excerpt. Timings include writing to the temporary volume and the final `sync_all`. Subsequent Python reads and checks are outside the timed interval and exporter memory measurements. Close Blender and other demanding programs. Record the OS, CPU, storage, RAM, Cargo profile and compiler version.

Peak resident memory covers the exporter process. VRAM and individual Rust allocations are outside this metric. Linux uses `VmHWM` from `/proc/self/status` after export, macOS uses per-child `wait4` and Windows CPython uses `PeakWorkingSetSize`. Unsupported readings remain `null`. On Unix, `subprocess_wait_peak_bytes` can include launcher memory before exec. Linux uses the exporter’s own reading. Keep missing values distinct from zero.

### Geometry and Blender checks

The inspector checks indices, nondegenerate rectangles, bounds, surface totals by material, axis and direction, and byte identity across runs of the same mode. For small selections, `--exact-surface` compares oriented unit surface cells by position and material independently of tessellation. It stops above 250,000 unit faces. Without this option, only surface totals are compared. The Python inspector retains vertices and, in exact mode, cells in memory.

The Blender smoke test imports through `bpy` and checks meshes, quads, bounds, axis-aligned normals, area and flat shading. It does not evaluate textures, artistic fidelity or animation performance. OBJ uses one unit per block, Y up and world coordinates by default. With Forward −Z and Up Y, Blender uses (x, −z, y). Beyond approximately 2²⁴ units, floating-point positions can no longer distinguish every block. Use `--local-origin` to subtract the selection’s X/Z anchor. OBJ comments record the offset.

### Comparing against MiEx

Use a frozen copy of the same world, matching bounds, water, transparency, shapes, cavities, textures and LOD. Record software versions, hardware, build profile and power settings. Measure total size including assets, triangles after import, object and material counts, import time and Blender RAM. Compare images at the same camera position. The synthetic fixture tests functionality. It cannot establish performance on a 2,500 × 2,500 map or visual parity with MiEx.

## Format trade-offs

- **OBJ** uses one-based absolute vertex and quad indices. Vertices are shared within sections without a global in-memory index. The flat-shaded object records material identifiers in comments. ASCII is easy to inspect and costly for very large scenes. See the [Blender OBJ manual](https://docs.blender.org/manual/en/4.2/files/import_export/obj.html) and [import settings](https://docs.blender.org/api/latest/bpy.ops.wm.html#bpy.ops.wm.obj_import).
- **GLB** is a proposed format. It packages JSON and binary buffers for indexed geometry, primitives, PBR materials and textures. Quads require triangulation. Prepare metadata for buffer lengths and ranges. Separate tiles avoid the 32-bit total length limit in the GLB header. See the [Khronos glTF 2.0 specification](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html).
- **USD** is a potential production workflow. References, layers and composition could reuse terrain across shots and add episode lighting separately. Test variants and Blender compatibility before committing to the integration and validation cost. Geonexis does not ship a USD exporter. See the [OpenUSD introduction](https://openusd.org/release/intro.html).
