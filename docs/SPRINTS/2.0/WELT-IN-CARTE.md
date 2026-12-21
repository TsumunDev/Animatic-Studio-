# 2.4.1-beta · Welt — Integrated terrain editing

**Builds on** 2.3.0 and its two-tile qualification reference. **Demonstrable result** Use a Welt operation in Carte, then verify terrain revision and draft refresh.

**Status · Product design.** [Beta roadmap](../../feuille-de-route-java.md#after-20) · [World and scene coverage](WORLD-AND-SCENE-COVERAGE.md) · [Existing Welt exchange](../../../integrations/welt/README.md)

Give the director an optional Welt terrain editor inside Carte. Use the existing generated world for ordinary episodes and keep scene overlays visible during editing.

## Product target and implementation direction

The director wants the full WorldPainter terrain-authoring workflow inside **Carte → Édition**, with the look and shared controls of Animatic Studio. Functional parity comes before ideas that extend WorldPainter. Use a fixed WorldPainter reference version and an explicit coverage inventory before claiming parity. Rust is the preferred long-term implementation for the studio interface and terrain core. The first beta is an end-to-end proof of the shared editing workflow, followed by coverage of the remaining tool families.

Keep the interface and terrain document owned by the studio. Compare a native Rust implementation of the first operation with equivalent Welt or WorldPainter behavior. A supported reference adapter can help measure compatibility or support a missing interchange step. Record its runtime, licensing and distribution implications separately before making it a dependency. The upstream [integration guide](https://www.worldpainter.net/trac/wiki/CodingAgainstWorldPainter) and [scripting API](https://www.worldpainter.net/trac/wiki/Scripting/API) describe Java world operations and scripting. They justify testing specific supported exchanges. Compatibility of the complete editor, file formats and tool semantics with a native Rust implementation remains to be demonstrated.

## Functional parity inventory

| Area | Work to qualify |
|---|---|
| Brushes and relief | Raise, lower, flatten and smooth terrain. Paint and erase with shaped or custom brushes. Compare strength, limits, filters, boundary handling and undo. Include the effects of brush input supported by the reference version. |
| Water, dimensions and terrain types | Fill and drain fluids, paint surface materials and biomes, and edit selected dimensions. Inspect transitions around neighbouring tiles and verify retained terrain details. |
| Layers and objects | Paint, combine and configure layers for vegetation, ground cover, custom structures, cave or tunnel features and other supported layered effects. Preserve deterministic placement or record how the reference differs. |
| World inputs and outputs | Create terrain, import selected existing-world or heightmap inputs, handle reusable materials and brushes, and verify export and merge semantics on copies. Treat project round-trip, layer interchange and scripting compatibility as separate items with explicit evidence. |
| Working inside the studio | Share selection, zoom, annotations, actor overlays, history, undo and scene links with **Carte**. Surface protected areas, proposed terrain differences and the effect on draft scenes before adoption. |

Use the [WorldPainter manual](https://www.worldpainter.net/trac/wiki/Manual) as the starting inventory and the pinned application as the comparator. For each family, record representative inputs, matching output behavior and any unsupported path. Editing an existing Java save is a distinct case from generating a new world. The [WorldPainter import and merge guidance](https://www.worldpainter.net/trac/wiki/FAQ#HowdoIeditexistingMinecraftmaps) describes protected chunks and potential loss of structures. Compare at least one existing build and underground feature in the Chronogenesis case, keeping the original world read-only and retaining untouched chunks in the staged result.

## Confirmed entry paths

| Source | In Carte | Preservation and feedback |
|---|---|---|
| Existing Java world, including the Chronogenesis world | Open its map and start a terrain draft from the selected area and dimension in **Édition**. | Keep the original save read-only. Verify existing builds, underground features and adjacent chunks on the staged result. Report protected or unsupported changes before accepting a new terrain revision. |
| Existing WorldPainter project | Open a trusted `.world` and continue editing in **Édition**, with its layer stack and settings available. | Qualify the reference version, dimensions, materials, layer parameters and external objects. Show anything missing or unsupported before committing an import. Keep the original editable file and the last usable studio draft available. |

Both entry paths use the same terrain controls, undo, scene overlays and draft review. Start with one representative existing Java save and one authored WorldPainter project containing custom layers and a referenced object. Reopen each converted draft, edit it and compare its output with the source expectations. Track backwards export to `.world` as a separate interoperability capability. Opening an existing project does not establish a lossless two-way round trip.

## Carte · Normal and Édition

- The director chose two modes in the existing **Carte** tab. **Normal** is for navigation, scouting, scene selection and export. **Édition** uses Welt's terrain capabilities inside Animatic Studio, with the studio's typography, panels and controls. The normal workflow stays inside the studio. Preserve the active area, zoom and linked scene across mode changes. The first operation qualifies the integration before the brush and layer set expands.
- In Édition, keep episode selections, season and arc filters, scene footprints, actor positions and trajectories visible as optional overlays. Open the linked scene or take from a footprint and return to the same view. Terrain and markers use the same world coordinates. Surface the scenes affected by a terrain revision and distinguish planned positions from approved ones.
- The director is the primary builder and terrain editor. **Édition** gives direct access to the terrain tools in **Carte**. Agents normally inspect the selected bounds, scene overlays and terrain revision to prepare coverage. When authorized by the task, they can make a small script- or brief-driven correction on a terrain draft through the same scoped operations, with an affected-area preview. Preserve newer manual edits if the agent's source revision is stale. Record and undo an edit as one action and keep the canonical save and verified takes recoverable. Show actual progress and link agent tasks back to the affected map area.
- A custom Chronogenesis Java 26.3 world is the intended New World baseline. Keep terrain authoring optional. For a special episode with a terrain brief, qualify a Welt brush for Minecraft trees and vegetation. In the simple view choose a compatible vegetation preset, paint the requested area and preview it in the scene. The proposed advanced controls include tree or vegetation palette, density, footprint and a reproducible seed. Compare the studio and Blender views using the declared Java assets and pack order. Start from the existing growth and leave unrelated chunks intact.
- An accepted edit automatically refreshes affected unpinned draft scenes using that terrain. Keep accepted takes fixed to their source revision. See the [map revision rules](WORLD-AND-SCENE-COVERAGE.md#director-decisions) for advanced overrides and recovery.
- Treat editable source, validated Java snapshot and Blender take as distinct records. Validate the output before associating it with a scene. Show the affected scene and take links when a new snapshot is available. Keep accepted terrain and prior deliveries recoverable. Preserve ordinary Java-map use when external editors are unavailable.
- The [reviewed Welt build](https://github.com/Ruralpainter857/Welt/blob/a99140d2e8fd49fdbcebb7801407c98768e71d88/BUILDING.md) documents a Java Swing editor and Rust terrain kernels invoked through JNI. This verifies separable operations in Welt. An embeddable editor or supported standalone editing API remains unverified. Start by assessing whether one Welt height operation can run behind the studio's native controls with a pinned integration, potentially through a local process without a separate window. Check licensing and distribution boundaries before selecting the integration. Preserve upstream installations.
- Use the existing manual Welt exchange only as a qualification reference. On a copied world, compare the integrated operation with the same operation in Welt, including shared tile boundaries, undo, snapshot output and reopening. Then qualify smoothing, terrain materials, water and layers according to production needs.

## Acceptance evidence

### Proposed qualification sequence

| Step | Evidence to collect | Result if the step fails |
|---|---|---|
| Compare the existing handoff on a copied world | Export the same two adjoining tiles together and separately. Record the tool version, source snapshot, crop, margins and visible seams. Use an authorized representative Chronogenesis area when available. | Diagnose the source or comparison before claiming an integrated terrain result. |
| Run one Welt height operation from **Carte** | Compare the same stroke against Welt using the same bounds and inputs. Show the overlay, undo and save/reopen behavior. Record time to first useful preview and verify cancellation on a copy. | Keep ordinary map use available. Preserve the last terrain draft and prior verified take. Record the missing callable surface or compatibility failure. |
| Add one vegetation brush preset | Compare the changed tile, neighbouring dependencies, visible trees and preview in the actual stage and Blender crop. Verify a repeated preview can reproduce the same planned placement. | Mark the affected preview as unavailable or out of date. Keep the prior terrain revision and give a precise reason. |
| Accept a draft revision | Check which drafts refresh, one pinned draft and one approved take. Restart and verify all four outcomes including the unrelated scene. | Use the previous usable revision and report the exact blocked scene or candidate. |

### Rehearsal cases

1. On a disposable terrain project, export two adjoining tiles across zero and compare against individual exports. Check heights, water, biomes and vegetation at the seam. Return to the exact selected crop in **Carte** and open the linked Blender take. Record the actual editor and Java versions, elapsed time and manual steps.
2. Cancel a terrain export, then try incomplete and incompatible snapshots. Keep the current map and approved take available.
3. In **Carte**, switch to **Édition** and use one integrated Welt operation on a bank. Keep the episode crop, actor positions and linked footprints visible throughout. Inspect an affected take, return and undo the stroke. Preview the same operation from an authorized agent, reject stale input, reopen the draft and recover the last accepted world and take.
4. On a disposable copy of a representative generated world, leave an ordinary episode on the existing terrain. For a special episode, paint vegetation across a selected boundary, accept the edit and check the matching stage and Blender crop. Verify that two overlapping unpinned drafts refresh, an unrelated draft and an approved take retain their revisions, and the previous terrain can be restored.
5. Prepare a small agent correction from a written scene brief and submit it after the director edits the same area. Verify that the studio preserves the director's stroke, shows the conflict on **Carte** and keeps a separate comparison available. Recheck that the agent can still prepare other scene regions.
