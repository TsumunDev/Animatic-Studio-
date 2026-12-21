# Welt terrain snapshots

The optional **Welt / WorldPainter** window links a trusted editable `.world`
file to the active series and location. It records the absolute path in
`geonexis-welt-<location hash>.json` in the project directory. Keep that file private if it
contains a local path. Choose your separate Welt installation's executable
and confirm trust before pressing **Ouvrir dans Welt**. Open trusted files
only. Welt deserializes Java objects when it opens a `.world`. Animatic Studio
passes the file path as an argument to the executable you choose.

## Export selected tiles

1. Use a project directory outside Minecraft saves and a trusted Welt project
   containing the intended terrain. In Animatic Studio, select the desired rectangle
   of chunks, then open the Welt window. A Welt tile is 128 × 128 blocks
   (8 × 8 chunks). The window lists the inclusive X/Z tile coordinates and the
   exact Animatic Studio crop in chunks. Enable the optional one-tile margin when
   needed for generation. The total is limited to 16 tiles.
2. Press **Préparer un dossier d’export neuf**. Copy its displayed path.
   The new directory is a child of the project and starts empty.
3. In Welt, choose a supported Java Anvil format. In **Export as Minecraft
   map**, set the export directory to the path from Animatic Studio and choose
   **Test Export…**. Select only the surface (Overworld), enable **export
   subset of tiles**, then click **select tiles**. Select every tile in the
   displayed rectangle, including any requested margin. Leave the generation
   steps enabled for a seam comparison.
4. Wait for Welt to report success. The staging directory should contain
   one new child world. Leave that world closed in Minecraft and Welt. Press
   **Export terminé · Vérifier et ouvrir dans Animatic Studio**. Animatic Studio checks
   `level.dat`, the Overworld Anvil layout, the exact tile coverage and
   the data version of every requested chunk. It opens the validated world at
   the original chunk selection for inspection and normal export.
5. In Animatic Studio, select the Minecraft client JAR matching the displayed data
   version before exporting a textured scene. Welt writes `WorldPainter` as
   the version name in `level.dat`. Export each Blender take to its own
   destination outside the world. For Studio takes select **Créer…** and choose a new project directory outside the original project and snapshot. The new project binds the validated snapshot.

For each terrain revision, prepare a new staging directory and repeat the
export. Keep the editable `.world`, the published Java snapshot, and Blender
takes in separate locations. Cancelling a check or leaving an invalid export
keeps its files for inspection. Use a fresh directory for the next attempt.
Completed snapshots can also be reopened as ordinary Java worlds.

## Scope and qualification

The reviewed Welt source at [a99140d2][welt] exposes selective tile export in
the [GUI][dialog]. A local Java export qualified the two adjacent tile
snapshots with the installed build. See the [Welt candidate](../../docs/SPRINTS/2.0/WELT-IN-CARTE.md#local-candidate)
for the observed comparison and remaining Blender evidence. Animatic Studio ships no Welt component. This workflow
uses the local UI and reads the resulting Anvil snapshot. There is no MCP
action for launching the editor or creating a Welt export.

- Java data versions admitted by this bridge are 4671 (1.21.11), 4786
  (26.1), 5023 (26.3) and 5136 (26.4). The reviewed Welt source offers
  1.21.11 and 26.1 as its latest export formats. The check compares the stored
  versions and validates readable geometry chunks. With the WorldPainter
  generator label and a 4786 header, the checked reference exporter can use
  2860 for every selected chunk. Other admitted snapshots require exact
  header and chunk version equality. The check rejects mixtures. Keep
  the snapshot closed during inspection and export.
- With a fixture containing at least two adjoining tiles across zero, select
  chunks X −8…7, Z 0…7. Verify the panel requests Welt tiles (−1, 0) and
  (0, 0) with the margin disabled. Export together and compare with two
  individual runs. Inspect shared-edge heights, water, biomes and vegetation
  with the matching assets. Also export a crop such as X −3…2, Z 0…3 and
  confirm the Animatic Studio selection stays at that crop after opening the snapshot.
- Cancel an export in Welt, then press **Abandonner ce dossier** in Animatic Studio.
  The current world stays open. Use a stage containing a second world
  directory and then a separate stage with a missing tile. The check must
  reject each one. Retry in a newly prepared directory and verify the source
  files and older snapshots are still intact.

Run the local synthetic Anvil and path tests from the Animatic Studio root with
`cargo test --locked --manifest-path native/Cargo.toml welt::`. These fixtures
cover tile alignment, coverage across zero, mixed data versions, unexpected
chunks, a second child directory, cancellation and staging isolation.

[welt]: https://github.com/Ruralpainter857/Welt/tree/a99140d2e8fd49fdbcebb7801407c98768e71d88
[dialog]: https://github.com/Ruralpainter857/Welt/blob/a99140d2e8fd49fdbcebb7801407c98768e71d88/WorldPainter/WPGUI/src/main/java/org/pepsoft/worldpainter/ExportWorldDialog.java
