# Animatic Studio native app

[Animatic Studio 2.2.2-beta](../docs/HANDOFF/2.2.2-beta.md) uses Rust, eframe, egui and wgpu. Launch without arguments for the [project library](../docs/utilisation.md#project-library-and-3d-stage) or pass `--project DIR --stage` for an existing frame. Use `--project DIR --storyboard` or `--project DIR --animatic` to open the [sequence](../docs/utilisation.md#storyboard-and-animatic) directly. The [scene editor](../docs/utilisation.md#sets-and-actors) shares the cut, the local texture atlas, the GPU depth buffer and the camera timeline. Map navigation calls the local Rust library. Exports use the engine and Blender bridge from the same distribution. See the [Windows build instructions](../README.md) and [development handoff](../docs/HANDOFF/README.md).

## Start the app

From the `native` directory, replace the placeholders with local paths.

```sh
cargo run --release -- --engine ENGINE_PATH --world WORLD_DIRECTORY
```

On Windows, you can place `animatic-studio-native.exe` next to the engine. If detection fails, set paths in **Outils** (Tools) or pass `--blender EXE --python EXE --pipeline studio/pipeline.py` with the appropriate paths. OBJ export needs only the engine.

## Use the map

- **F6** toggles places and takes. **F7** toggles export and pack priority. On a narrow map choose one at a time. Use **Analyser** to compare two or more packs before export. **Interface** controls accent swatches and RGB.
- **Monde** (World) opens a Java save or region folder in read-only mode.
- Drag with the left button to select an inclusive area. Drag with the right button to pan. Zoom with the wheel or +/−. **Aller à des coordonnées…** accepts block coordinates, including negative values. **Bornes précises…** takes four coordinates in the current selection unit.
- Select a local client JAR or assets directory, then add resource packs as ZIP files or folders. Higher packs take precedence over lower packs and the base assets.
- Choose OBJ, basic Blender, compact textured Blender or tiled export. Compact mode accepts up to 6,144 chunks within the [scene budgets](../docs/export-071.md). The eight-chunk threshold applies to classic textured export. Existing outputs are protected.
- Map views include relief, biomes, elevation and resource pack colors. Preview quality is independent of 3D detail. Vertical cropping is optional.

## Test the app

Run `cargo test --locked`. To test the actual window on a graphical desktop, set `GEONEXIS_NATIVE_SMOKE_WORLD` to a test world with visible terrain and `GEONEXIS_NATIVE_SMOKE_REPORT` to a new JSON path. The app loads the map, records sample counts after the first valid preview and closes the window. The report also records failures and timeouts.

## Existing installations and projects

The Windows package includes `Animatic Studio.exe`, `animatic-studio-native.exe`
and `animatic-studio-engine.exe`. The executable search also accepts older
engine filenames. Use `--engine` to override it. The former `--geonexis`
flag and the `GEONEXIS_BIN`, `GEONEXIS_PYTHON` and `GEONEXIS_PIPELINE`
variables are accepted by the current app. Their new names are
`ANIMATIC_STUDIO_ENGINE`, `ANIMATIC_STUDIO_PYTHON` and `ANIMATIC_STUDIO_PIPELINE`.

New profiles default to `%LOCALAPPDATA%/Animatic Studio` on Windows and
`$XDG_STATE_HOME/animatic-studio` or `~/.local/state/animatic-studio` on Linux.
If there is no profile at the new location and the corresponding older directory
exists, the app continues to use that directory in place. Both
`ANIMATIC_STUDIO_PROFILE` and the former `GEONEXIS_PROFILE` accept an absolute
profile path, with the current name taking precedence.

Open existing project folders directly. The `geonexis.json` manifest, stored
Blender properties, the USD root prim and exchange schema identifiers retain their
original spelling. New Blender scenes display Animatic Studio collection names.
USD exports include the names of the source terrain collections. The scene and
USD readers recognize both generations of these terrain names. The checkout
path remains `Development/NewWorld/Geonexis`.
