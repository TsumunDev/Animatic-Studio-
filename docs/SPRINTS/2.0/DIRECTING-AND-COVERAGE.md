# 2.2.2-beta · Réalisation — Directing and coverage

**Builds on** 2.2.0. **Demonstrable result** Build editable camera coverage from written staging instructions.

**Status · [Local candidate](../../HANDOFF/2.2.2-beta.md).** [Sprint index](../README.md) · [Roadmap](../../feuille-de-route-java.md#after-20) · [Storyboard and animatic](STORYBOARD-AND-ANIMATIC.md) · [Codex review](CODEX-REVIEW.md)

The authors write the episode and define how it should feel and what the audience should understand. Agents normally prepare the staging, camera coverage and edit from that material. The director can review the whole draft and change a camera or a cut directly. The result remains editable.

## Implementation boundary

The storyboard inspector accepts a written intention and a structured subject or reveal choice. It previews saved cameras against the loaded terrain and existing performance. The normal shot split, validation and undo own the accepted edit. Existing camera keys, tracking and cinematography controls remain available for precision after adoption.

## Director decisions

- The production pass begins with the finished script revision explicitly handed over by the director. During writing, the director can enable the [optional live animatic preview](EPISODE-ORCHESTRATION.md#optional-live-preview-during-writing) for exploratory staging and timing.

- The normal route starts with the written scene and intentions, the real area on the world map, and its prepared scene set. The director and collaborators own the writing and staging direction. Routine camera construction and assembly can be delegated within the authorized scope.
- Provide both a simple directing view and an advanced view. Keep the same scene, edit, playhead and approval state when switching. Common actions appear in the simple view. Advanced controls give the director and appropriately scoped agents precision without requiring manual setup for every shot.
- Let the scene decide how a camera is built. Offer a recorded manual take for improvisation and editable start and end framing for directed motion when useful. Neither technique is mandatory for every shot. Preserve the actual camera path and its approval rather than forcing it through a single preset.
- Keep any locked intention in the primary draft. A separate, clearly identified alternative may deliberately explore a different choice. Review and adoption are described in [Screening and alternatives](SCREENING-AND-ALTERNATIVES.md).

## Example

The written scene says the audience should discover Lye only when Tsumun turns. Begin with the existing scene area and actor performance. An agent prepares a playable draft with a provisional camera that holds the reveal. At review, the director can move the cut or try another camera directly. Keep the timing of the turn, original asset versions and approved story constraint available throughout the comparison.

## Simple and advanced paths

| Action | Simple view | Advanced view |
|---|---|---|
| Frame an actor or a group | Choose the subject or captured view and preview the proposed framing. | Edit projection, lens, focus, camera path, safe areas and visibility. |
| Move a camera | Choose a destination framing or record a take when working by hand. | Refine keys, interpolation, tracking targets, easing and the raw recording. |
| Assemble coverage | Review the playable scene, reorder or trim an identified shot and compare an alternative. | Adjust precise boundaries, trims, camera joins and source range. Preserve stable actor and cue timing unless explicitly moved. |
| Review and hand off | See the current scene, aspect, language, pending choices and output status. | Inspect camera and shot revisions, edit dependencies and transfer details. Preserve the Blender approval boundary. |

## Acceptance

1. Prepare one playable scene from written intentions and a real set without asking the director to configure each camera. Show the provisional choices and the first frame where a reveal becomes visible.
2. Switch between simple and advanced views and change one cut. Verify that the edit, playhead and source references remain shared. Check both aspect ratios and their independent coverage.
3. Compare a camera recorded by hand with a path built from key views. Reopen either as editable work. Check shared actor motion, occlusion and last useful frame.
4. Preserve a manual director correction and a protected story constraint when preparing another proposal. Deliver only through the agreed review and Blender workflow.

## Proposed detail for this beta

When the intended move is blocked by the real set, propose a playable fallback in the draft and flag the visual intent it changes. Preserve locked reveals or request a decision if the available alternatives require overriding one. Keep the raw manual camera take available when refining it.

**Witness case.** Use a simple camera change around a blocked move and switch to advanced editing to inspect aim, easing and clearance. Play the entire scene and compare the reveal and adjacent cuts on both aspects.
