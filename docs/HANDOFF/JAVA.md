# Java export · Creatures, materials and terrain

[Current handoff](README.md) · [Sprint](../SPRINTS/SPRINT-STUDIO.md) · [Roadmap](../feuille-de-route-java.md)

Historical record. Paths, installed versions, permissions and next actions describe that run. Use the current handoff for new work.

## Saved creatures

Run `releases/0.9.2-faune-dev/bin/geonexis-native.exe` with the adjacent engine and studio folder. Use a fresh export. Older .blend files keep their original objects. [Desktop controls](../utilisation.md#saved-creatures) and the [preset](../../fixtures/mobs.json) cover nine opt-in species. Use the same Blender 5.3.1, local client, PowerShell and Python variables as [the workshop](#equipment-and-motion). Choose a new output directory outside every save. The [synthetic dimension](../../fixtures/generate_mobs.py) is only for the exporter.

~~~powershell
$r = (Resolve-Path releases/0.9.2-faune-dev).Path
$env:GX_PIPELINE = "$r/studio/pipeline.py"
$env:GEONEXIS_BIN = "$r/bin/geonexis-studio.exe"
$env:BLENDER_BIN = $env:GEONEXIS_BLENDER = $b
$env:GX_ASSETS = $env:GEONEXIS_TEST_CLIENT_JAR = $jar
$env:GX_WORLD = "$out/World"
$env:GX_GALLERY = "$out/Scene"
$bg = @('-b','--factory-startup','--disable-autoexec','--offline-mode','--python-exit-code',1)
& $py -B fixtures/generate_mobs.py $env:GX_WORLD
cargo test --locked --release --manifest-path native/Cargo.toml animated_mobs_usd -- --ignored
$file = "$env:GX_GALLERY/Gallery.blend"
& $b @bg $file --python benchmarks/check_mobs.py -- --render "$out/stills"
& $b @bg $file --python benchmarks/check_mob_usd.py -- "$env:GX_GALLERY/Gallery-usd-animation/scene.usdc" --fixture
& $b @bg $file --python benchmarks/check_mobs.py -- --render "$out/reel" --clip --gpu
ffmpeg -nostdin -n -framerate 24 -start_number 1 -i "$out/reel/frame-%04d.png" -frames:v 48 -c:v libx264 -crf 15 -pix_fmt yuv420p -movflags +faststart "$out/Faune.mp4"
~~~

The render helper changes the camera and lighting in memory for inspection. Omit `--gpu` on machines without OptiX. [The reader](../../src/world/entities/models.rs) keeps age, variant, shearing and wool dye where applicable. [Anatomy](../../studio/mob_shapes.py) uses per-part dimensions, pivots and texture nets for the selected Java models. [The Blender rig](../../studio/mob_rig.py) binds each vertex rigidly to one bone. [Motion](../../studio/mob_motion.py) samples a deterministic in-place cycle into separate pose actions. The exporter reads textures from the local client and pack stack. No assets are shipped. Armature data can be shared across identical anatomy. Pose changes are local to the individual. Baby humanoid equipment uses scaled attachment points. Pack-specific controllers, AI, spawning, attacks and movement through the world remain unsupported.

The native desktop route on 26.3 exported 22 actors including five young ones, 158 bones, 22 actions and zero entity substitutions. Earlier probes exposed an uninitialized pose on repeated anatomy, upward spider legs and a missing bow. The current [fixture check](../../benchmarks/check_mobs.py) verifies rest contact within half a model pixel on all eight spider legs, one rigid weight per vertex, independent actions and matching endpoints. Check the static and idle paths as well. Use 26.3 for static and the local 26.4 client for idle. Both returned 22 rigs with zero substitutions on the synthetic dimension.

~~~powershell
$types = 'cow,pig,sheep,chicken,zombie,skeleton,creeper,spider,enderman'
foreach ($mode in 'static','idle') {
    $assets = if ($mode -eq 'idle') { $client4 } else { $jar }
    $motion = if ($mode -eq 'idle') { @('--motion','idle','--timeline',1,49,24) } else { @() }
    & $b @bg --python "$r/studio/blender_compact.py" -- "$out/World" "$out/$mode.blend" -1 -1 0 0 --geonexis $env:GEONEXIS_BIN --assets $assets --origin 0 1 0 --entity-types $types --entity-models --scene-preset isometric --xz-range -7 -5 6 4 --y-range=0,5 --no-instances @motion
    & $b @bg "$out/$mode.blend" --python benchmarks/check_mobs.py -- --mode $mode
}
~~~

### Creature exchange and closed saves

[USD composition](../../studio/usd_shot.py) adds `shot.usda` with one relative payload to `scene.usdc`. The [round-trip check](../../benchmarks/check_mob_usd.py) verified load, unload and five content choices in OpenUSD 0.26.8, the blue wool Preview Surface multiplier, 22 skeletons and animation schemas, 24 skin image digests, scale and Z up. Blender reimport matched 4,396 skinned vertices and UV corners plus 940 corners on three bone-mounted objects at frames 1, 7, 13, 19, 25, 31, 37, 43 and 49. Maximum matched error was below 0.000002 m in both sets. This does not certify every MaterialX reader or identical rendered shading. The [workshop check](../../benchmarks/check_gallery.py) also passed through the packaged bridge with 34 meshes and six actions. Its USD reimport retained 1,015 faces and 28 textures.

Run `& $py -B benchmarks/check_saved_mobs.py $dimension --regions 10 --reopen` on a closed local dimension with its own region and entities directories. [The sampler](../../benchmarks/check_saved_mobs.py) checks hashes of the sampled entity files and both region files used by the selected crop. Four local Java 26.3 Overworlds (DataVersion 5023) provided 3,359 matching records across the ten largest entity regions per save or fewer where unavailable. One 64 × 64 block crop per save reopened with 21, 13, 13 and 18 independent idle actions, totaling 65 rigs, no substitutions and unchanged hashes. These samples cover the nine species collectively at inventory time. Neither this run nor the 26.4 client fixture establishes 26.4 save compatibility.

## Equipment and motion

Use `releases/0.9.2-faune-dev/bin/geonexis-native.exe` with its matching engine and studio directory. All entity and motion options default to off. See the [usage guide](../utilisation.md#equipment-and-motion). Earlier pose and exchange builds are historical. Re-export a fresh .blend to obtain the revised meshes.

The [reader](../../src/world/entities/models.rs) forwards bounded state, pose, flags, transforms, RGB dye and trim IDs for selected models. [The rig](../../studio/entity_models.py) parents held objects, armor and wood to the six stand joints. [Equipment surfaces](../../studio/entity_armor.py) use distinct unfolded texture rectangles and mirrored left limbs. Empty texels are cut out, adjacent cells merge into rectangles and exposed edges have recessed lips. The [resource reader](../../studio/entity_materials.py) applies leather layers and redirects trim cells to the client palette. Frame models come from the selected client and pack stack. Glowing frames and their items have dedicated emission. Text displays intentionally render a plaque with no text.

Use PowerShell 7 on Windows from the repository root, an empty local output folder `$out`, Blender 5.3.1 `$b`, a Python 3.13 interpreter `$py` and the matching Java client `$jar`. Use a new output folder for each run. The [workshop generator](../../fixtures/generate_gallery.py) spans four chunks across zero. This is a standalone exporter fixture. Do not load it as a playable save.

```powershell
$r = (Resolve-Path releases/0.9.2-faune-dev).Path
$env:GX_PIPELINE = "$r/studio/pipeline.py"
$env:GEONEXIS_BIN = "$r/bin/geonexis-studio.exe"
$env:GX_ASSETS = $env:GEONEXIS_TEST_CLIENT_JAR = $jar
$env:BLENDER_BIN = $env:GEONEXIS_BLENDER = $b
$env:GX_WORLD = "$out/armory"
$env:GX_GALLERY = "$out/showcase"
& $py -B fixtures/generate_gallery.py $env:GX_WORLD
& $env:GEONEXIS_BIN entities $env:GX_WORLD -4 0 -2 4 5 3 armor_stand --models
cargo test --locked --release --manifest-path native/Cargo.toml animated_gallery_usd -- --ignored
$bg = @('-b','--factory-startup','--disable-autoexec','--offline-mode','--python-exit-code',1)
$file = "$env:GX_GALLERY/Gallery.blend"
& $b @bg $file --python benchmarks/compact_validate.py
& $b @bg $file --python benchmarks/check_gallery.py -- "$out/reel" --clip
& $b @bg $file --python benchmarks/inspect_armor.py -- "$out/closeups"
ffmpeg -nostdin -n -framerate 24 -start_number 1 -i "$out/reel/frame-%04d.png" -frames:v 96 -c:v libx264 -crf 16 -pix_fmt yuv420p -movflags +faststart "$env:GX_GALLERY/Gallery.mp4"
& $b @bg $file --python benchmarks/check_gallery.py -- "$out/reelArmor" --clip --armor
& $py -B -m unittest discover -s studio/tests
& $py -B -m unittest discover -s studio
```

[The native test](../../native/src/studio/selection/tests.rs) loads the [gallery preset](../../fixtures/gallery.json), starts an export, changes the live options and checks the captured options. [The reopen test](../../benchmarks/check_gallery.py) checks the helmet opening, gold Sentry and Spire trims, leather dye 0xAA2824, the waist, frame materials and emission, attachment matrices, display transforms, packed images and the absence of private text. The 9 × 6 workshop has eight selected records, 27 entity meshes and seven terrain meshes. Six Blender actions animate the head, right arm, one item and three plants. The matrices at 1 and 97 match within 0.00001, as do both visits to frame 31. The rendered clip contains 96 frames at 24 fps. [Close views](../../benchmarks/inspect_armor.py) use disposable cameras. The exported scene keeps the original isometric preset.

Both 26.3 and 26.4 client JARs passed the workshop route. The generator writes a synthetic older terrain format. This proves resource resolution only for the tested content. The scripts do not simulate mobs, import arbitrary controllers or recreate every pose and custom item transform. Nonstandard atlases may keep transparency in the shader. Detailed trims require the supported Java palette layout. The arm and body can intersect in extreme poses. Verify equipped stands in an actual save before claiming visual parity.

### Static armor collection

The [lineup check](../../benchmarks/check_armor_sets.py) uses a bare support and seven sets in this order, leather, chainmail, copper, iron, gold, diamond and netherite. A first render exposed a transparent lower leg on the bare stand. The final atelier build adjusts the UV offsets of one shin and one post. The check verifies the opacity of every referenced wood texel, nine attached mesh parts per full set, zero substitutions and no actions. For inspection the script places a soft light and an orthographic camera in the disposable process. The .blend remains unchanged. The studio package differs from the preceding armor package only in the wood UVs. Both Rust binaries are identical. The full suites and terrain checks used the armor package. The lineup, workshop, animation and USD checks were repeated with the atelier package.

```powershell
& $py -B fixtures/generate_gallery.py "$out/lineup" --lineup
& $b @bg --python "$r/studio/blender_compact.py" -- "$out/lineup" "$out/Armures.blend" -1 -1 0 0 --geonexis $env:GEONEXIS_BIN --assets $jar --origin 0 1 0 --entity-types armor_stand --entity-models --scene-preset isometric --xz-range -4 -2 4 1 --y-range=0,7
& $b @bg "$out/Armures.blend" --python benchmarks/check_armor_sets.py -- "$out/Armures.png"
```

## USD exchange

[Convert the complete scene](../utilisation.md#usd-exchange) and keep the bundle together. [The bridge](../../studio/export_usd.py) checks the scene, resource budgets and relative references and publishes the manifest with the final scene. A transient Windows sharing error during publication prompted a bounded three-second retry. Any existing destination wins. [Preset restoration](../../native/src/presets/usd.rs) cross-checks the recorded crop and validates filter syntax without resolving external paths.

```powershell
& $b @bg --python benchmarks/check_usd.py -- "$env:GX_GALLERY/Gallery-usd-animation" --source $file
& $b @bg $file --python benchmarks/check_gallery_usd.py -- "$env:GX_GALLERY/Gallery-usd-animation/scene.usdc"
& $py -B -m unittest discover -s studio/tests -p test_export_usd.py
```

The [OpenUSD and Blender checks](../../benchmarks/check_usd.py) with OpenUSD 26.08 found 1,015 faces, 28 textures, six animated prims and bounds (−4, −4, −1) to (5, 2, 3) on the workshop. [Two-way nearest vertex checks](../../benchmarks/check_gallery_usd.py) compared all 3,871 vertices at frames 1, 14, 31, 58 and 97 with a maximum distance below 0.0000005 blocks. The stage is Z-up with one metre per block. The desktop restored the selection, filters, entity list and motion settings and refused to replace the first bundle. [Separate tests](../../studio/tests/test_export_usd.py) cover two collection instances, relocation, concurrent publication and rejection of linked resources. The workshop itself contains no USD instances. Geometry Nodes repeats can be realized. Blender’s optional mesh validation can remove coincident faces on two-sided plants. The earlier legacy Mix dye node produced a MaterialX warning. Faune uses a current RGBA Mix and also writes the multiplier to Preview Surface. See the [companion payload and variants](#creature-exchange-and-closed-saves). Pixel parity, texture animation and additional importers remain unqualified.

## Java qualification

[The Windows runner](../../benchmarks/qualify-windows.ps1) uses the read-only 4,096-chunk 26.3 Overworld from the [Rivage reference](../export-071.md), its 26.3 JAR and the local GXOverride foliage pack. Use a new directory outside the inputs. The full run used the initial 0.9.2 exchange package. All cases use the raw preset, dense geometry, sector side 8, Y −64…319 and no entities. Small and pack cover chunks (128, −48)…(159, −17), origin (2303, 185, −512). Wide covers (128, −64)…(191, −1), origin (2559, 185, −512), with four foreground sectors. The validator evaluates hidden sectors as well.

```powershell
./benchmarks/qualify-windows.ps1 -Release $r -World $dimension -Client $jar -Pack $override -Blender $b -Output "$out/quality"
```

| Case | Export seconds in order | Reopen seconds in order | Largest observed Blender working set, MiB | Stored / evaluated quads | Packed terrain images |
|---|---|---|---:|---:|---:|
| 512² | 22.29 / 21.58 / 20.89 | 6.88 / 6.99 / 8.44 | 1,480 | 637,931 / 4,410,700 | 228 |
| 1,024² | 54.81 / 52.42 / 50.38 | 14.11 / 14.78 / 13.89 | 3,781 | 1,860,664 / 18,220,245 | 346 |
| 512² with GXOverride | 24.48 / 30.70 / 34.73 | 8.65 / 8.08 / 9.82 | 2,200 | 682,087 / 6,899,250 | 236 |

Times include process startup. Other tests ran concurrently. Memory covers the Blender process during export and reopen, sampled every 200 ms, excluding child processes, GPU and comparison passes. Treat these numbers as reproducibility checks. No process reached the 11,776 MiB or 300-second limits. The [buffer comparison](../../benchmarks/compact_buffers.py) matched pass one for each subsequent pass, including transforms, vertices, indices, UVs, material assignments and packed bytes. Input hashes were unchanged. Raw mode still reports debug cube substitutions and unsupported fluid height, flow and waterlogged overlays even with zero missing PNGs. The 1,024² result exceeds the current USD face limit. Use a smaller selection.

A fourth pass with `0.9.2-armor-dev` after the equipment and sector-padding changes matched the first pass of each case. Use the same command with `-Passes 1` and a new directory. Compare each `small-1.blend`, `wide-1.blend` and `pack-1.blend` with its earlier counterpart via `& $b @bg --python benchmarks/compact_buffers.py -- $first $current`. The respective fingerprint prefixes were `4507deb80c7d`, `1de428f7444e` and `72141aacd551`.

**Faune regression.** With `0.9.2-faune-dev`, one additional pass of the same three cases (`-Passes 1`) reproduced all three full fingerprints against the first reference pass. Input hashes were unchanged. During concurrent QA and Cycles rendering the export/reopen pairs were 47.44/18.63 s for small, 113.14/28.91 s for wide and 55.21/19.14 s with GXOverride. Peak Blender working sets per pair were 1,610, 3,713 and 1,989 MiB. Use the buffer results to check correctness. This was not an isolated performance run.

**Closed saves.** The [saved item probe](../../benchmarks/check_saved_items.py) runs on an explicitly selected dimension. Run `& $py -B benchmarks/check_saved_items.py $dimension --reopen` with the environment above. Four local Java 26.3 Overworlds (DataVersion 5023, up to ten largest entity regions per save) yielded 12, 15, 434 and 123 dropped items with no other matches among the eight non-creature types queried. The first matching chunk in each exported and reopened with 1, 2, 1 and 1 moving items respectively, no substitutions. The probe checked input hashes and discarded temporary outputs. Previously nine sampled regions failed allocation checks. [The shared Anvil reader](../../src/world.rs) now allows missing padding only at the end of the last sector while requiring the entire declared payload. The regression test rejects a missing byte and an extra allocated sector. Do not equate launcher profile names with save data versions. A genuine 26.4 save (DataVersion 5136) and equipped stand comparison against the game remain open.

**Faune validation.** Both locked release suites, formatting, all-target checks and Clippy with warnings denied passed (92 engine and 80 desktop tests). The opt-in desktop routes above ran separately. The [64-sector cancellation procedure](RIVAGE.md#rivage-recovery) again reused one confirmed sector, rejected reuse on all four input changes and matched the fresh 372,308-quad output (fingerprint prefix `8fd6e7a1a6a2`). The 53 bridge tests plus two [mob tests](../../studio/tests/test_mobs.py) and 25 pipeline tests passed. Windows did not allow the symlink test. The local 48-frame H.264 loop decoded without errors. Blender reported three unfreed memory blocks (0.000069 MB) on exit from the separate OptiX preview process. No corresponding failure was observed during export or reload.

**Recovery and local checks.** Repeating the [64-sector cancellation procedure](RIVAGE.md#rivage-recovery) with the armor build confirmed and reused one sector. Changing a pack file, a copied terrain chunk, the origin or fusion invalidated all previous sectors in each trial. The fresh and resumed exports matched across 732 buffer entries, 145,996 stored polygons, 211,244 instance points and 372,308 evaluated quads. The four source region hashes were unchanged. The following commands passed on both manifests. Release tests ran 84 library, 6 CLI and 79 desktop tests. Twelve environment-dependent desktop tests were excluded from the default run. The gallery and recovery routes ran separately. The Python suites above reported 52 passes and 25 passes with one skip respectively.

```powershell
foreach ($manifest in 'Cargo.toml','native/Cargo.toml') {
    cargo fmt --manifest-path $manifest -- --check
    cargo check --locked --all-targets --manifest-path $manifest
    cargo clippy --locked --all-targets --manifest-path $manifest -- -D warnings
    cargo test --locked --release --manifest-path $manifest
}
./build-windows.ps1
```

The packaged executables and 22 studio files matched their release artifacts and sources. The stable 0.7.1 launcher was left unchanged. This is a local development handoff. Full Java and cross-application qualification remain open.

## Saved entity anchors

Historical anchor-only build. Run `releases/0.9.1-poses-dev/bin/geonexis-native.exe` with its own bin and studio folders. See [the controls](../utilisation.md#saved-entity-anchors). The [reader](../../src/world/entities.rs) shares the terrain sector and decompression bounds and limits the scan to 6,144 chunks, 16,384 top-level records per chunk and 4,096 matching anchors. The [Blender bridge](../../studio/compact_entities.py) checks dimensions, IDs, numeric values and slots. It reads fresh data on every requested export before building the terrain. Terrain checkpoints never store entity records. Missing entity files count as empty. The old terrain-only path skips this process entirely.

Use the same 26.3 client and Blender 5.3.1 as the map test. Set `GX_PIPELINE` to this build's studio/pipeline.py, `GEONEXIS_BIN` to its bin/geonexis-studio.exe and the client and Blender variables as in [water and biomes](#water-and-biomes). Run the following in a fresh output directory with `GX_WORLD` pointing to a new child directory and `GX_DEST` to a new sibling .blend. The native test also needs `BLENDER_BIN` and `GX_ASSETS`.

```powershell
python -B fixtures/generate_entities.py $env:GX_WORLD
& $env:GEONEXIS_BIN entities $env:GX_WORLD -2 1 -1 1 1 2 'armor_stand,item_frame'
python -B -m unittest discover -s studio/tests -p test_compact_entities.py
$env:GX_TEST_ANCHORS = '1'
cargo test --locked --release --manifest-path native/Cargo.toml real_block_selection -- --ignored
Remove-Item Env:GX_TEST_ANCHORS
```

For a second probe, keep the same generated world and set `GX_REGIONS` to a new directory path. Load [the two-region preset](../../fixtures/entity-regions.json) with **Ajouter un lot JSON…** or run the commands below. Both cuts cover the same 16 columns. The first file should contain the stand and frame and the second a painting, block display and dropped item. A second attempt in the same folder must refuse replacement.

```powershell
cargo test --locked --release --manifest-path native/Cargo.toml saved_entity_regions -- --ignored
& $env:BLENDER_BIN -b --factory-startup --disable-autoexec --offline-mode --python-exit-code 1 --python benchmarks/check_entity_regions.py -- $env:GX_REGIONS
```

The [four-chunk fixture](../../fixtures/generate_entities.py) exercises legacy and modern equipment, frame rotation, pose angles, a painting, a display, vertical and horizontal cuts and a negative coordinate seam. The [reopen test](../../studio/tests/test_compact_entities.py) expects 48 exposed unit faces, two non-rendering arrows, no actions and no embedded text. With XYZ origin (−1, 9, 0), the armor stand should be at (−0.25, 0.5, −7.5) and the frame at (2.75, −2.5, −8). The stand's left arm has angles (15, −20.5, 85) and the frame has three eighth turns. A damaged region must prevent publication when enabled and have no effect when disabled. The reference Overworld contains terrain only. See the [subsequent workshop checks](#equipment-and-motion) and [closed-save probes](#java-qualification).

**0.9.1 local verification.** The two locked manifests passed formatting, all-target checks, Clippy with warnings denied and release tests (82 library, 6 CLI, 76 desktop). Both Python suites passed 41 and 25 tests respectively with one Windows symlink skip on the anchor build. The two entity tests passed again with the pose package. The native selection test exercised this package with both stone packs. Reopening confirmed the top PNG, the pose and frame rotation after changing the selection, pack order and checked types while the export was running.

On the reference map the [packaged motion check](#map-and-selection) recorded 139 out of 180 frames with one-block center coverage. The overview drew 33 tiles including 16 detailed tiles. [Recovery](RIVAGE.md#rivage-recovery) confirmed one sector before cancellation and reused two completed sectors. The second was written before shutdown. All four invalidation probes reused zero. Reopening the resumed and fresh files produced the same 732 buffers and 372,308 quads. The four source region hashes remained unchanged.

All eleven opt-in desktop tests were also exercised separately. The [batch probe](../../benchmarks/check_entity_regions.py) reopened both files and found exactly two and three expected arrows, 48 unmerged unit faces per file and the same origin. On the real terrain the independent [alignment check](../../benchmarks/check_regions.py) found no height differences across the 36 shared columns. For the other three bridge tests use the reference world with `GX_PY` and `GEONEXIS_PYTHON` set to Blender's Python, `GEONEXIS_PIPELINE` set to `GX_PIPELINE` and separate new `GX_DEST` paths. Run `real_single_tiled`, point `GX_LOT` at its .secteurs folder for `real_bridge`, then run `compact::tests::real_compact` with `-- --exact --ignored`. Run `real_regions` with a separate new `GX_REGIONS` directory.

The package's two executables matched the original release build and all 16 studio files matched the sources. Rebuilding the desktop binary after adding the test-only batch probe changed three bytes, all in the Windows PE timestamp and checksum. Comparing both files with those two header fields masked in memory confirmed otherwise identical bytes. The tested package was retained.

## Regions and viewport relief

The following checks used `releases/0.9.0-relief-dev/bin/geonexis-native.exe`. The [controls](../utilisation.md#regions-and-viewport-relief) are opt-in. The root launcher still selects Rivage. Each installation keeps its own bridge. The [relief operator](../../studio/blender_relief.py) is compiled into the native launcher. No Python from the selected scene, an adjacent folder or a preset is executed.

**Region alignment.** Set the same engine, pipeline, client, Blender and closed Java 26.3 Overworld as in the recovery test below. Set `GX_REGIONS` to a new directory. Run `cargo test --locked --release --manifest-path native/Cargo.toml real_aligned_regions -- --ignored`, then `blender -b --factory-startup --disable-autoexec --offline-mode --python-exit-code 1 --python benchmarks/check_regions.py -- <GX_REGIONS>`. The [batch](../../native/src/studio/regions.rs) reloads JSON and applies (2191, 100, −512) to both jobs for this export only. Independent sector sizes 2 and 1 and Y ranges −64…319 and −32…240 survived. The [reopened probe](../../benchmarks/check_regions.py) found the same peak on all 36 overlapping columns, maximum difference zero. The [review](../../native/src/studio/regions/layout.rs) compares pre-filter boxes and limits the displayed examples to eight pairs.

**Relief.** Use the settings below with a new output directory, Blender 5.3.1, the Java 26.3 client and the same closed Overworld. The [interactive check](../../benchmarks/check_relief.py) runs in its own Blender process and closes it. Use a fresh report name and folder. It temporarily changes render settings in memory and saves screenshots and test renders only.

```powershell
$r = 'releases/0.9.0-relief-dev'
$b = $env:BLENDER_BIN
$base = @('-b','--factory-startup','--disable-autoexec','--offline-mode','--python-exit-code','1')
$flags = @('--origin',2191,100,-512,'--geonexis',"$r/bin/geonexis-studio.exe",'--assets',$env:GX_ASSETS,'--scene-preset','isometric','--focus','--dense')
& $b @base --python "$r/studio/blender_compact.py" -- $env:GX_WORLD "$out/small.blend" 135 -34 138 -31 @flags --y-range=-64,319 --side 2 --foreground 0 0 --xz-range 2161 -543 2222 -482
& $b @base --python "$r/studio/blender_compact.py" -- $env:GX_WORLD "$out/wide.blend" 132 -40 147 -25 @flags --y-range=48,220 --side 4 --foreground 1 1 --foreground 2 1 --foreground 1 2 --foreground 2 2
foreach ($name in 'small','wide') {
    & $b --factory-startup --disable-autoexec --offline-mode --enable-event-simulate --window-geometry 40 40 860 610 --python-exit-code 1 "$out/$name.blend" --python benchmarks/check_relief.py -- "$out/$name.txt"
}
```

On Vulkan the 62 × 62 cut produced 192 relief cells, the 256 × 256 cut 3,072. The latter keeps four detailed foreground tiles and draws the other twelve with shaded triangles. Both probes observed actual viewport pixel changes. Workbench at 320 × 240 gave identical decoded pixels with and without relief for each file. Hiding the background from the render changed the pixels in both controls. Escape removed the draw handler, object and mesh counts and authored visibility stayed unchanged. The relief does not represent interiors, exact foliage heights or textured surfaces.

Repeat the small interactive command with fresh report names, appending `CYCLES` or `BLENDER_EEVEE` after the report path. At two samples, Cycles matched exactly. In EEVEE, 117 of 76,800 decoded pixels differed between the first and second controls before enabling relief. The second control, both restored controls and the relief render matched exactly. Removing the background changed 12,956 pixels. Cold EEVEE reproducibility remains open.

For the [Orbit](../export-071.md) 1,536 × 1,024 focused file, pass its path in place of the small file to the same interactive check. The viewport-only probe drew 94,208 cells over 92 background sectors, left four foreground sectors intact and observed 71,645 changed pixels and four draw callbacks. Peak process working set sampled every 900 ms was 3,023,564,800 bytes. No final render was attempted at this size. Manual navigation and other datasets still need user trials.

**Local checks.** Both locked Rust manifests passed formatting, all-target checks, Clippy with warnings denied, release tests (80 library, 6 CLI, 76 desktop) and release builds. The desktop suite also has ten opt-in routes. The two Python suites described below passed 39 and 25 checks respectively with one skipped Windows symlink check. The package matches the two release binaries and the 15 distributed studio files. The 0.8.2 and 0.9.0 candidates use the same Rust engine and export scripts.

## Texture priority

Use the [texture diagnostics](../utilisation.md#texture-priority) introduced in `releases/0.8.2-assets-dev/`. With the environment for the water tests, run `python -B -m unittest discover -s studio/tests -p test_compact_priority.py`. The [test](../../studio/tests/test_compact_priority.py) reverses a directory and ZIP above the client. Two compact scenes reopened with the exact winning PNG bytes, rank 1 and shadowed rank 2 for stone, and a linked alpha threshold. Only the animated winner moved at frames 1, 2 and 1. The static winner ignored lower metadata. Diagnostics cover used PNGs, not JSON model collisions or pack overlay directories.

For the native selection test below, optionally set `GX_STONE_PACKS` to the paths of two ZIPs separated by a Windows semicolon. Each provides a different `assets/minecraft/textures/block/stone.png`. The first pack supplied the packed PNG even though the UI list was reversed during export. The report retained the order at launch. The native panel reports at most 16 example conflicts.

## Filters and occlusion

Use `releases/0.8.1-filters-dev/bin/geonexis-native.exe` with its matching engine and studio directory. The previous installations remain independent. [Filter controls](../utilisation.md#filters-and-occlusion) include family exceptions, exact block volumes and per-block separation. The [boundary table](../../src/blocks/compact/occlusion.rs) uses the intersection of full opaque sides over all variants. The journal key changed to prevent reusing older surface decisions.

Run `python -B -m unittest discover -s studio/tests -p test_compact_occlusion.py` with the water test environment. The [fixture](../../fixtures/generate_occlusion.py) crosses X 0. Five [Blender reopens](../../studio/tests/test_compact_occlusion.py) verified straight glass removal, coloured glass transitions, visible leaves and slab sides, separated glass and water objects, internal faces, and both sides of a tunnel turning toward the exterior. A second closed passage stayed hidden until an air exclusion opened the roof. Full networks beyond the one-chunk analysis halo remain unqualified.

Repeating the 64-sector recovery procedure below with 0.8.2 gave 372,308 quads, 145,996 stored polygons and 211,244 instance points after directional culling. One sector was confirmed and reused. All four invalidation cases reused zero. The resumed and fresh files matched across 732 buffer entries. The four original region checksums stayed unchanged. The two shoreline exports also reproduced the 0.8.0 water results below.

## Water and biomes

Run `releases/0.8.0-water-dev/bin/geonexis-native.exe` directly. Keep each installation together. The native palette request now includes biome IDs, and the original block-only Python CLI remains available. The [build script](../../build-windows.ps1) creates a fresh directory and refuses replacements. The launcher at repository root still opens Rivage.

The [river fixture](../../fixtures/generate_water.py) contains four chunks with a river and swamp meeting at X 0. The earlier engine put a water wall down to Y 3 through the solid bottom half of the stair at X −5. With fluids enabled the [new clipper](../../src/blocks/compact/liquid/stairs.rs) trims positions and UVs to the open half and quarters. The four projected water areas in the reopened file are 0.50, 0.25, 0.75 and 0.50 square blocks. All four orientations and five shape masks have Rust coverage. The Blender fixture uses east-facing oak stairs. Pack-specific geometry can differ from these masks.

With the matching 26.3 client, Blender 5.3.1, `GEONEXIS_BLENDER`, `GEONEXIS_BIN` and `GEONEXIS_TEST_CLIENT_JAR` set, run `python -B -m unittest discover -s studio/tests -p test_compact_water.py`. The [test](../../studio/tests/test_compact_water.py) reopens both scenes and compares two separate mesh objects at their shared edge. The pack sets river and swamp to RGB (30,50,70) and (90,110,130). The shared vertex at radius 1 receives (70,90,110). The map uses the same pack field with local depth and illumination. Compare in Minecraft and MiEx before claiming visual parity. A live pack edit requires **Actualiser les couleurs** on the map. A new export reads current resources.

### Rivage shoreline comparison

Repeat the two [Rivage shoreline exports](../export-071.md#reproduce-rivage) with `$r = 'releases/0.8.0-water-dev'` on the closed Java 26.3 Overworld. The two sector sizes gave the same 77,606 faces carrying corner data, including 560 water faces and 26 sloped water faces. The probe counted 24 colours and nine animated texture resources, with no missing textures. A biome without a matching colour definition can still use the default.

Use the [MiEx command file](../../benchmarks/qa-0.7.1/miex-1024.json) on a disposable copy with both chunk sizes set to 2, X 2160…2223, Z −544…−481 and Y −64…319. Set the offset to (2191, 100, −512) and use the [reference Java and import commands](../export-069.md) with Java 25, `-Xmx4g`, `-XX:ActiveProcessorCount=4`, BlenderEEVEE and base_resource_pack. MiEx recalculated Y as 157. Set `GX_WORLD` and `GEONEXIS_BIN` to the Overworld and matching engine for the block lookup.

```powershell
& $b @base --python benchmarks/import_miex.py -- "$mx/miex/scene.usd" "$mx/miex.blend"
& $b @base --python benchmarks/compare_shore.py -- "$out/shore2.blend" "$mx/miex.blend" 2191 157 -512
```

The [surface probe](../../benchmarks/compare_shore.py) casts a vertical ray at each of 4,096 block centres against upward water polygons only. It corrects the half-block horizontal offset of the imported MiEx scene. All 479 Geonexis hits matched one of 567 MiEx hits within 1/16 block. Absolute Y differences had median 0.00346 and maximum 0.04038 blocks. The other 88 MiEx hits were water directly under stone (74), clay (11), moss blocks (2) or coal ore (1). Geonexis omits water tops under full opaque blocks. This measures mesh surfaces, not visibility from a camera, visual parity or Minecraft pixels.

## Map and selection

The separate `releases/0.7.3-map-dev/` candidate introduced [these controls](../utilisation.md#map-and-selection). Local checks cover pointer gestures, negative block coordinates, exact preset and batch bounds, cancellation, stale results and pack changes. The synthetic library test covers standard Minecraft, Modrinth and both Prism layouts. The real 26.3 save supplies a modern spawn point. The local player shortcut reads only an embedded player record. No external player files or arbitrary POI records are scanned.

1. Run `python -B fixtures/generate_demo.py <fresh-world> --map-dimensions`. Set `GX_WORLD` to that directory, `GX_DEST` to a new .blend elsewhere, `GX_ASSETS` to the 26.3 client, `GEONEXIS_BIN` to the engine, `GX_PIPELINE` to the matching pipeline.py and `BLENDER_BIN` to Blender. Run `cargo test --locked --release --manifest-path native/Cargo.toml real_block_selection -- --ignored`. This [native route](../../native/src/studio/selection/tests.rs) replaces the file picker only. The center returned Y −119, 393 and 9 across dimensions. The exported scene retained X/Z [−2, −1, 1, 2] and XYZ origin [−1, 9, 0] after the frame changed again. The [Blender cut test](../../studio/tests/test_compact_crop.py) checks all six planes at Y 1, including both chunk seams.
2. Set `GX_SAVE` to the closed 4,096-chunk Java 26.3 world and use the same test command with `saved_map_spawn`. For `map_route` and `map_render_route`, set `MAP_WORLD` to the Overworld directory, `MAP_ENGINE`, `MAP_PIPELINE`, `MAP_ASSETS` to the corresponding paths, `MAP_PYTHON` to the interpreter and `MAP_PACK` to GXOverride. The route compares 414,208 samples with the CLI and repeats the render with a pack.
3. Use the packaged map procedure below. The 0.9.0 relief candidate drew 33 overview tiles and 16 detail tiles. For motion add `GEONEXIS_NATIVE_SMOKE_MOTION=1` to the detail run. The center had a one-block sample on 135 of 180 frames during motion. A worker may finish an overlapping frame at the same scale while waiting for the latest target. This tests coverage under movement. No fixed frame rate is required.
