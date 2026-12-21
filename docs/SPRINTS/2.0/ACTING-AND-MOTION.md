# 2.2.3-beta · Jeu — Acting and motion

**Builds on** 2.2.0 and 2.2.2. **Demonstrable result** Direct a path, reaction and handoff across cuts with one scene clock.

**Status · Local Windows candidate.** [Sprint index](../README.md) · [Roadmap](../../feuille-de-route-java.md#after-20) · [Storyboard timing](STORYBOARD-AND-ANIMATIC.md) · [Resource library](WORKSPACE-AND-RESOURCES.md)

Direct a performance on an existing set with a few visible actions. An agent can prepare a complete editable pass from the scene's staging notes. The director can adjust a destination, glance or pause directly, then open precise controls as needed.

## Confirmed workflow

- Start from the selected world area and prepared stage. Add an authored actor from the library. Its track appears immediately and suggests the next action when empty.
- Click a destination to preview a route on the terrain, adjust the proposal and apply it as one undoable edit. Drawing a route directly is also available. Both paths edit the same actor performance.
- Actor motion belongs to the scene clock and continues across camera cuts. Moving a camera cut retains the existing stride, gaze, held objects and locked cue timing. Editing motion itself identifies the affected interval and reviews.
- Use the same scene state in simple and advanced views. Agents can use precise controls within their task scope. A saved manual correction or approved decision is protected on the next pass.

## Proposed first pass

1. On a real bank, place Lye and Tsumun. Pick a destination for Lye. Preview the route, facing and expected arrival, redirect one point around a low obstacle, and apply. Show a support or collision warning at the relevant point and allow a deliberate staging exception to be recorded.
2. Add a reaction to a sound while Lye is still moving. Pick a gaze target and review when the character notices it. In advanced controls, edit body facing and head gaze independently, including transition, latency and strength. Speed, pauses and orientation remain editable on the same actor.
3. Offer the supported actions from available authored clips, including walk, run, stop, turn, wait, look, greet, point, take, give, sit, react and exit. On a missing or incompatible clip, identify the unavailable action and offer an authored replacement, manual posing or Blockbench authoring. An agent surfaces the unresolved action in the draft.
4. Preview a pass of a held object between the two actors, then place it on a table. Propose explicit contact and possession changes at the relevant frames. Preserve the object's world transform at each transfer and highlight a wrist mismatch or uncertain contact for correction. Undo restores the previous holder and placement together.
5. Save a pose with a thumbnail, source rig revision, affected joints, expression and any variant. When a bound rig changes, compare compatibility before reuse. Keep the currently pinned performance playable through the [resource update workflow](PRODUCTION-AND-PORTABILITY.md).

## Preview and failure cases

- The animatic reflects the intended action with authored Blockbench motion, timing landmarks and contact cues. Preserve that reference through the [Blender production rig handoff](TOOL-BRIDGES.md#blender-production-rigs-and-series-physics). Final rig controls and physics refinement live in Blender. Review any change that affects an approved cue or cut before adopting a revised performance.

- Toggle paths, speed, orientation, prior and upcoming poses, support and contact aids. These aids are viewport diagnostics. Clean playback and exports use the scene content.
- A route leaving the loaded crop shows the boundary and the affected segment. The director can adjust it or return to the same map selection to extend the stage. Preserve the last accepted route until the new one can be reviewed.
- If an agent prepared an edit from an older revision, identify the competing interval and preserve the current edit. Other compatible work follows the normal [draft review](CODEX-REVIEW.md).

## Acceptance evidence

1. Demonstrate a destination-driven walk and one manual correction on real terrain. Compare route, arrival, feet and facing in playback, after reopening and after undo.
2. At 24 fps, place a sound at frame 48, a head turn at 54, gaze at 65 and a body turn at 84. Move a cut across the reaction, then verify the four events remain at the same scene frames. Shift the reaction intentionally and inspect the affected range.
3. Pass one object through two authored rigs and onto a table. At the handover, inspect the world transform, wrist alignment and ownership immediately before, at and after contact. Exercise an incompatible rig or missing clip and confirm the draft clearly identifies the unresolved work.
4. Compare viewport diagnostics with the clean animatic. Switch views and replay the same performance. Reopen an approved version after a library update and confirm it retains the previous assets and timing.

## Open design decision

When two actors exchange an object, the proposed simple control is to choose the receiver and review a suggested contact frame. Advanced controls can specify hands, timing and alignment. The rehearsal should establish what the standard rigs can reliably suggest before treating the operation as production-ready.

## Proposed detail for this beta

Propose a receiver and contact frame for object transfer. Preview hands and alignment while both characters remain editable. Treat the prop as a single scene item throughout. Leave hand selection, alignments and release timing accessible on demand.

**Witness case.** Record a transfer whose contact is partly obscured by one camera. Verify the other angle and inspect the same world pose immediately before and after the handoff. Fail cleanly when the required rig attachment is absent.


## Current implementation

- **Jeu · trajet et regard** in the actor inspector starts from the current scene
  frame. Choose a destination on the loaded ground. The route can take a bounded
  detour around abrupt steps. Add or remove a waypoint, select a locomotion clip
  and adjust travel speed before applying. Existing future actor keys, unsupported
  ground and distances beyond the scene window give an explicit refusal. The
  arrival and editable root keys use scene frames across camera cuts.
- A gaze cue selects a visible item, then adds a head turn with delay, fade and
  strength. The optional body turn follows after 19 frames. Existing keys in
  the proposed reaction, unknown head bones and linked or approved material
  keep their existing state.
- An already held prop can pass to a compatible arm or hand or release onto the
  sampled surface. The contact preview gives the gap in blocks. Close contacts
  preserve world position and orientation at the event and use the new holder
  afterward. Existing static bindings remain readable. A timed prop exports as
  world-space animated samples so its earlier holder cannot affect the later
  pose. An older build cannot edit a document containing the new handoff events.
- The native route uses the chosen loaded surface and author-selected animation.
  Whole-body collision, IK, terrain below an overhead layer and complex
  multistage prop pickup remain separate work. The recording of a handoff keeps
  manual camera edits intact and can be undone through the existing scene history.

## Local verification

- The native route rehearsal used the closed Baie copy. It applied an arrival
  after the first cut, shifted that cut from image 12 to 11, kept the actor
  track unchanged, then exercised undo, redo, save and reopen.
- Native tests check a detour around a high block, refusal at a missing support,
  a scene reaction at frames 54, 65 and 84, and preservation of the held prop's
  world transform through the handoff and release. An invalid receiver is refused
  when validating saved state.
- Blender 5.3.1 reopened a temporary take with static props, an ordinary parented
  prop and a world-space animated prop. The source take hash stayed fixed.
  Physical foot contact and an artist-validated pass between two authored rigs
  are still open.

Use `releases/2.2.3-beta-jeu-r2` for the verified local package. The launcher
SHA-256 was `50BE464E4C41125DDF85EFC4AB8D0417A20AF8C3A3EDEB7A703120DE712AB308`
and the native app SHA-256 was
`8783C4171BF22B656B3B8B80B0AF57EBAC33297209738E3F56063F676DFEC9E9`.
The r2 launcher reopened Home and the stage. Strict Clippy, 309 native tests,
the timed route rehearsal and the Blender animation check passed.
