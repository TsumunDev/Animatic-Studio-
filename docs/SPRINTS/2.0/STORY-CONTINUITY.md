# 2.6.0-beta · Continuité — Story continuity

**Builds on** 2.3.0 and 2.5.1. **Demonstrable result** Carry accepted state through a flashback and parallel action.

**Status · Product design.** [Beta roadmap](../../feuille-de-route-java.md#after-20) · [Map and sets](WORLD-AND-SCENE-COVERAGE.md) · [Production versions](PRODUCTION-AND-PORTABILITY.md)

Carry the state of characters, objects and places from one scene to the next and make deliberate departures readable to reviewers and agents.

## Workflow

1. Link the written scene and record its starting situation and ending state. Offer the last accepted ending as a starting reference when the chronology supports it. Show whether a fact comes from the script, an accepted scene, a draft inference or an unknown value.
2. Maintain a visual bible keyed to the same characters, objects and locations as the project. Link authored model and clip versions, outfits, props, poses, expressions, heights and visual references. Record changes such as a wound, a transfer of an item, or a damaged door at the relevant story event.
3. Keep story time separate from the cut and screen order. The simple interaction is to select a scene on the existing **Carte** tab and see its known character positions and linked [routes](WORLD-AND-SCENE-COVERAGE.md#editable-episode-routes), with the opening situation as the default. Label a flashback or a simultaneous scene when its relationship is known. Show unknown positions as unknown. Compare another linked scene on demand. A dedicated story-time scrubber is outside this increment.
4. The simple view shows the starting state, previous ending and affected differences beside the selected scene. Advanced view exposes source versions, character and prop state, time and the reason for a deliberate exception. Agents can propose an update and show the affected scenes and references. Protect approved states and deliveries until a targeted change is accepted.
5. If the input disappears or changes, retain the previous accepted state and identify the stale dependency. Refresh only what depends on that change. Distinguish a missing asset from a deliberately absent object.

## Acceptance evidence

1. Lye leaves the first scene carrying an item, enters the next scene from the expected edge and later gives the item away. Verify the proposed opening state and evidence behind it. Move a cut and verify that the story order and item ownership remain coherent.
2. Insert an earlier flashback after both scenes in the episode edit. Select it on **Carte** and verify that it shows the appropriate outfit, location and known positions at its story time. Compare a linked parallel scene. Reorder the flashback in the edit and confirm that the selected story situation and any recorded exception remain the same.
3. Change a proposed outfit or terrain version and identify only the affected scenes and outputs. Approve an isolated revision, reopen the project and verify both the new state and the previous approved delivery remain accessible.

## Proposed detail for this beta

Use a short opening-state summary sourced from accepted staging and writing. Show contradictions inline where they matter, such as a missing held item at the next scene. Let a deliberate exception carry a reason and scene scope so the same warning does not keep returning.

**Witness case.** Compare an item handoff in ordinary story order with an earlier flashback and a parallel scene. A localized cut may change the screen timing while preserving the story reference and resulting possession.
