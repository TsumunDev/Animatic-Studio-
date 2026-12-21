# Benchmarking Animatic Studio

## River rehearsal

Use an isolated Windows profile and read-only local sources. The technical example is deliberately untracked. Start with a trusted `examples/Studio-1.8.0/Vallee` copy, a closed Java world and its matching assets. Use `verify-windows.ps1` for the two release suites. Run named opt-in cases with `cargo test --manifest-path native/Cargo.toml --release --locked NAME -- --ignored --nocapture`. Keep one test per fresh profile, no normal user profile and no source projects as write targets.

1. Point `GX_BETA_DIR` at a new `target/qa20` directory and `GX_BETA_MODELS` at the trusted studio model folder. Run `prepare_river_models`, then `py -B benchmarks/prepare_river.py`. The latter exclusively creates `Rive2` and uses the normalized fox, chest and previous player sources. Preserve prior outputs separately before rerunning.
2. With `GX_CAST_DEMO` pointing to this disposable project, set `GX_PIPELINE`, `GEONEXIS_BIN`, `GX_STAGE_CLIENT` and `BLENDER_BIN` to the installed pipeline, engine, Java client and Blender executable. Run `bake_valley`. On additional copies run `river_sleeve_and_renamed_socket_keep_contact`, `river_move_both_ways_on_a_checkpoint`, `valley_river_door_and_east_extension_retain_the_source`, `slab_faces_touch_and_clip_across_negative_chunks` and `stage_texture_priority_matches_take`.
3. Open the delivered Cameras.blend in Blender background mode with factory startup, offline mode, scripts disabled, Python exit code 17 and `--python benchmarks/render_river.py -- --eevee OUTPUT`. Supply a new empty OUTPUT directory. Set `GX_RETURN_DIR` to its P03 folder for `beta_p03_trim_and_reload`. Run `check_production.py` on a separate project copy with its take and complete plateau sidecars.
4. For GPU tests, change `GX_SHOT_DEMO` to the river project, `GEONEXIS_PROFILE` to an unused absolute directory and `GX_CAST_DEMO` to its uncreated Cast child. Set `GX_CODEX_CLI` to the installed trusted CLI and `GX_MCP_CANDIDATE` to the matching beta executable. Run `rehearse_river_timing`, `rehearse_river_review`, `rehearse_river_groups` and `rehearse_exchanges` separately. Read [expected results](../docs/HANDOFF/2.0.0-beta.md) and inspect the actual outputs.
5. For the r3 startup measurement use `./benchmarks/river_startup.ps1` from the repository root with the installed beta and local example. Only JSON and guide audio are copied for this test. The timer includes capture and process shutdown. Use a separate profile with `GX_WORLD` pointing to a closed archive for `reopen_large_world_after_clean_exit`.

## Windows comparison for 1.9.4

Use the local two-shot baseline on a trusted workstation. From the repository directory run the following command.

```powershell
& ./benchmarks/windows_rehearsal.ps1 -Source examples/Studio-1.8.0/Vallee -Baseline releases/1.8.5-cinematographie/bin/geonexis-native.exe -Candidate releases/1.9.4-robustesse/bin/geonexis-native.exe
```

This runs three pairs per package, alternating order. Each pair gets a fresh copy under a path with spaces and accents, a new profile and an immediate repeat. The script captures a fixed viewport via GX_STAGE_PNG. Timings include process startup, scene load, the 1.8 s capture wait, PNG write and shutdown. Memory is the process peak working set sampled every 40 ms. A warm profile does not imply a cleared OS cache on the first run. CSV files and captures stay under the ignored target directory. See [measurements and limitations](../docs/HANDOFF/1.9.4.md).

For Blender, run `check_production.py` in factory background mode with auto-execution disabled. Pass a disposable `plateau-1` folder after `--` containing cameras.json, performance.json and Cameras.blend with an adjacent copy of the relative takes tree. The exercise creates sibling trials. Keep the delivery source and its accepted manifests outside the test directory.

## Two-target shot

Use the untouched 1.8.0 example for [check_tracking.py](check_tracking.py). For the 1.8.5 rehearsal, duplicate the project and its take, change only shot 1 to aim at actor 1 with actor 2 as secondary, height 1.5, equal weights and transition [6, 26]. Keep shot 2 unchanged. Use a second copy for 9:16. Export each through the native `bake_valley` rehearsal. Never target a production file.

```powershell
& $env:BLENDER_BIN -b --factory-startup --offline-mode --disable-autoexec $blend --python-exit-code 17 --python benchmarks/check_two_shot.py -- $project
```

The check reopens the actual cameras. It reconstructs the linear motion and subject positions from the project, uses the imported pixel aspect and measures the maximum projected error on both anchors and the intended centre through frames 0 to 31. It revisits transition samples backwards. The limit is one reference pixel and 0.0001 block of relative camera translation. See [the local record](../docs/HANDOFF/1.8.5.md).

See the [0.7.1 protocol](../docs/export-071.md), [recorded results](qa-0.7.1/) and [MiEx comparison](../docs/export-069.md). Worlds, older binaries and benchmark scenes remain local.

## Check a returned effects sequence

Run `py -B benchmarks/check_return.py REVIEW EFFECTS PNG_FOLDER RECEIPT --record` once for a trusted edited copy. Use the directory containing plans.json and montage.edl, the original directory containing plate.json and frames, and a separate PNG directory numbered like the original shot. The receipt must be a new local file. Run the same command without `--record` to check for changes. Make a fresh review after an edit and compare with that review. The utility checks file and revision identity, size limits and non-interlaced RGB or RGBA scanlines. It leaves the desktop untouched. See the [worked example](../docs/HANDOFF/1.7.0.md#edited-sequence-verification-after-packaging).

## Studio 1.8.0 and 1.8.1

See the [Poursuite checks](../docs/HANDOFF/1.8.0.md). The host rehearsal combines a target, intermediate keys and a shifted cut, checks invalid actor IDs and verifies a single undo. Always use an isolated profile for a world reopen test. Use `check_tracking.py` on the original Poursuite Blender rehearsal. Use `check_action_move.py` with the original blend open and the reordered blend after `--` to compare camera and bone matrices by shot and local frame. Both scripts run in background Blender with auto-execution disabled.

## Studio 1.7.0

See the [Mouvement reproducibility record](../docs/HANDOFF/1.7.0.md). The shared contract now checks nine tools on the installed candidate. Use fresh profiles. Use a separate project copy for each test that changes camera selection or lock state.

### Editorial review from fresh plates

In Storyboard, choose **Revue → Créer avec les images du plateau**. Use trusted local CLI executables, closed project copies and a new output directory for each command. Invoke these helpers from the repository root. Read each script's help with `-h`. The output is local and no script changes the active host registration.

~~~powershell
py -B benchmarks/check_review.py create $film $review $stillCut
py -B benchmarks/check_review.py moving $film $review $motionCut $ffprobe --clip $master 0 --clip $master 32
py -B benchmarks/check_review.py verify $motionCut
py -B benchmarks/check_sound.py $sound $review $spotting
py -B benchmarks/check_plate.py $effects $ffmpeg $review $blenderFrames $composite --shot 2
~~~

- **Stills.** The helper reads freshly rendered, individually identified PNGs and checks each digest. Old reviews still need one explicit local path per shot. A storyboard cache slot is never an ID.
- **Moving review.** Each `--clip` supplies an explicit local H.264 video-only MP4 and the number of frames preceding the native source. The example uses one 58-frame Blender preview twice. The second shot starts 32 frames into this file. For individual files with no handles use zero. The effective source in is this lead plus the saved trim. Each clip must be 24 fps from zero, at most 64 MiB, 14,400 frames and 1,920 pixels per axis. The check decodes timestamps with ffprobe, reconstructs the video EDL and reopens the new project. It checks lengths, positions and moving source in/out. Use `verify` to detect manual changes. A failure can leave an incomplete new folder. Preserve it for diagnosis and retry elsewhere.
- **Spotting.** SoundCraft gets three empty tracks, shot ranges, cue names and scene markers at 48 kHz. Locked and relative positions are labelled. The script refuses cues outside the edit, caps locations at 999 and ignores all WAV paths. Select and mix sounds separately.
- **Composition.** Supply an explicit Blender preview folder with `image-0001.png` numbering, starting at frame one of the whole edit. The helper selects the chosen shot's complete interval, copies every PNG, checks a new composition and compares both rendered endpoints byte for byte after RGBA decoding. Limit the range to 600 matching 8-bit RGB/RGBA frames, 512 MiB total, 8 MiB each, 1,920 pixels per axis. Keep the shot reference and digest list alongside the composition. These checks cover unmodified plates. A deliberately graded or composited return needs a separate visual decision.

## Studio 1.5.1

Run the [installed checks](../docs/HANDOFF/1.5.1.md#studio-151--plateau) with fresh output directories. The [shared MCP contract](mcp_contract.py) has moved on since this eight-tool release. Use the matching contract when reproducing an older build. The scene and slab checks open explicit project sessions. The host check exercises the configured app-server. Run each script directly with Python assertions enabled. Keep project fixtures and generated images local.

## Studio 1.4.1

Generate a local textured variation with `python benchmarks/prepare_stage_owl.py CLIENT.jar DESTINATION.bbmodel` from the repository root. Supply your own client and a fresh destination. The [generator](prepare_stage_owl.py) embeds eight PNGs and rotates the ear tufts. Keep resource files, the resulting model, project copies and captures local. Inspect the archived model on a second placement and check both wings in a reopened Blender copy.

The [owl fixture](fixtures/Chouette.bbmodel) is an original, untextured model with 43 cubes, six bones and two looping clips. The [native tests](../native/src/stage/performance/blockbench/tests.rs) check import, scene persistence and both wing chains. The [Vallée procedure](../docs/HANDOFF/1.4.md#studio-14--scene) covers the real stage. Run the independent [performance](check_stage_performance.py) and [linked terrain](check_stage_candidate.py) checks in a disposable Blender session.

### FilmCraft still review

Run the [headless check](check_review.py) on your own local inputs. Use an absolute path to the trusted FilmCraft CLI, an existing review folder, a fresh output directory and one small PNG per shot in timeline order. The tested CLI is 0.21.1. The check compares the manifest and EDL, imports the fixed-format EDL, links the images in a separate project, fits them to frame and checks boundaries after reopening. Select the stills yourself. Cache slot names can be reused.

```powershell
python -B benchmarks/check_review.py create $cli $review $newDirectory @images
python -B benchmarks/check_review.py verify $newDirectory
```

The verify command checks for changes since creation. Preserve any manual edits and use a new directory for the next cut. Keep all project media together. This check covers silent timing and framing only.

## Java qualification

[Windows reference runs](../docs/HANDOFF/JAVA.md#java-qualification) use [qualify-windows.ps1](qualify-windows.ps1) to export and reopen three cuts, compare each pass with the first and record process times, memory and input hashes. Keep logs, input paths and local pack details private. See [the workshop](../docs/HANDOFF/JAVA.md#equipment-and-motion) for equipment close-ups, loop checks and [USD verification](../docs/HANDOFF/JAVA.md#usd-exchange).

[Saved creature checks](../docs/HANDOFF/JAVA.md#saved-creatures) use [the Blender fixture](check_mobs.py), [the USD skin and socket comparison](check_mob_usd.py) and [the closed-save sampler](check_saved_mobs.py). Keep all client textures, binary scenes, save files and rendered evidence local.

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

Use Python 3.9 or later with assertions enabled. From the repository root, build in release mode. Generate a synthetic world in a new directory. You can substitute a world or region directory for `demo-world` in the export commands. Use new output names. On Windows, use `python` and `target/release/animatic-studio-engine.exe`. Coordinates are inclusive chunk bounds.

```sh
cargo build --release --locked
python3 fixtures/generate_demo.py demo-world
python3 benchmarks/run.py target/release/animatic-studio-engine demo-world -1 -1 0 0 --warmups 1 --runs 5 --exact-surface --label demo --output results.json
target/release/animatic-studio-engine export demo-world demo.obj -1 -1 0 0 --greedy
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
- **USD** is a potential production workflow. References, layers and composition could reuse terrain across shots and add episode lighting separately. Test variants and Blender compatibility before committing to the integration and validation cost. Animatic Studio does not ship a USD exporter. See the [OpenUSD introduction](https://openusd.org/release/intro.html).
