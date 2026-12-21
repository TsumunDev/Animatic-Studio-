# 2.2.1-beta · Plateau et Blender — Stage direction and Blender handoff

**Builds on** 2.2.0. **Demonstrable result** Open the correct frame and preserve the original Blender work through a verified camera update.

**Status · [Local candidate](../../HANDOFF/2.2.1-beta.md).** [Sprint index](../README.md) · [Roadmap](../../feuille-de-route-java.md#before-stable-20) · [Codex review](CODEX-REVIEW.md) · [World and scene coverage](WORLD-AND-SCENE-COVERAGE.md)

Open the relevant stage or production scene quickly, retain the artist's work and keep camera and scene changes reviewable across the handoff. Animatic Studio historically demonstrated selective camera delivery in a verified separate Blender copy. Use that result as a regression case rather than assuming general merging or reliable detection of every Blender property.

## Implementation boundary

The cast's evaluated rig supplies the temporary actor-eye lens. The free view, shot registry and playhead keep their existing owners. Editorial approval records the active cut and language under its scene and project lock. The production panel continues to inspect, open and selectively revise Blender copies through the existing verified transfer.

## Director decisions

- The director validates an intervention in Blender before it is applied. Offer a read-only diagnosis and describe the proposed change, its source scene, its affected objects and its destination before requesting approval.
- Preserve project data and manual Blender work. Use a distinct working candidate for changes to a delivered production file. Keep the approved file and its dependencies recoverable. Approval of a proposed intervention does not automatically make its output the new reference.
- Manual editing in Blender will be infrequent in the normal workflow. When it happens, agents need to recognize the change, know which Blender scene and revision were inspected, and avoid acting on an outdated assumption. Surface uncertain or unsupported differences as such.

## Ordinary opening and inspection

1. From the map or stage, open the relevant verified production scene, camera and frame. Show the file being opened and the scene referenced by the command. Do not write to the scene when opening it for inspection.
2. Keep the actor-eye view separate from the shot camera. Inspect a subject from its current eye position at the playhead and return to the exact previous view. Moving or leaving this view must not edit the actor, a shot camera or an existing Blender file. Capture an alternate framing with a distinct explicit operation.
3. If an agent is preparing an intervention, compare the last accepted Blender delivery, the currently inspected Blender file and the current Animatic Studio proposal. Describe notable changes by stable scene and object identity where supported. Start with cameras and the fields needed for safe selective delivery. Distinguish Blender-owned edits on unaffected objects, conflicting changes on the same property and changes that cannot be classified.

## Updating a manually edited scene

| Step | What the director can see | What the system must preserve |
|---|---|---|
| Detect | A manual lighting or camera change was found since the last accepted revision, or the file differs and the change could not be classified. | Inspect through a read-only path. Identify the inspected revision. An unsaved live change must not be presented as a verified on-disk state. |
| Propose | Which scene, camera and frames an intervention would change. Show the expected effect on the portrait and landscape where applicable, the known manual work and any conflict. | Keep the current delivery and links available. Do not generate or modify a production candidate before approval. |
| Approve and apply | Confirm the identified scope and destination once. Report progress and failure at the point of use. | Recheck the inspected source and approved parameters. Refuse stale approval after any relevant change. Work on a separate candidate and preserve original files and dependencies. |
| Verify | Reopen the result in a separate Blender process. Compare camera, origin and time and verify the covered artist edits and external links. | Keep the accepted file available on error, cancellation or partial result. Do not silently drop unsupported data or adopt a candidate with unresolved conflict. |
| Adopt | Compare the candidate and then explicitly select it as the new reference if wanted. | Retain the prior accepted revision and its recoverable relationship to the project. Expose which previews and outputs need a new review. |

Use the reviewed existing Blender copy and transfer path where it supports the requested operation. A file-level difference can invalidate an old proposal even when the studio cannot name every changed property. Do not advertise a merge guarantee until relevant Blender data, external dependencies and reopen behavior are tested. Keep viewport inspection and agent progress separate from any permission to mutate.

## Acceptance

### From accepted animatic to render

Offer **Valider l’animatique** as an immediate action that records the selected episode revision. Offer **Préparer le rendu…** from the accepted animatic. A shortcut at the end of screening can record the approval and open the same preparation view. Both paths use one render preparation workflow.

Show the language, aspect, exact shot ranges, output destination, matching Blender versions and the scope of any required Blender intervention. Present fidelity blockers and external edits before launch. The director can exit with the animatic approved, confirm eligible operations as a batch, or open a specific conflict for review. Bind the confirmation to the shown sources and destination, and recheck them before writes. A later source change invalidates the affected approval for intervention. Reuse verified takes when eligible and make changed production files through the existing separate candidate workflow. Keep the prior verified render and stage a new delivery until it is complete.

Carry the approved edit, scene frame mapping, Blockbench clip revisions and verified motion samples to Blender alongside the exact referenced models, textures and terrain. Apply the Coquelicot cinematic lighting, atmosphere and grain in the Blender production path. Restarting a render must resolve the same inputs. Keep compressed review media and preview caches separate from full-quality inputs. Confirm the Blender candidate reproduces required poses at the intended frames, including intermediate motion and contacts where relevant. Block the affected delivery if a required movement, resource or frame mapping fails verification.

Show the approved animatic alongside the matching returned image in **Projection**. An identified shot change can queue only the affected range and required handles once compatibility with unchanged outputs has been verified. A changed global look, rig or pack can affect more than the selected scene. Explain the scope before starting and keep colour, alpha, timing and variant checks from the [finished delivery recipe](PRODUCTION-AND-PORTABILITY.md#finished-delivery-and-recovery) attached to the candidate.

### Rehearsal cases

1. From a stage with two saved cameras and a playhead inside a shot, inspect the actor-eye view, return, and confirm the same selection and shot camera. Open the corresponding verified Blender scene at the intended frame without saving it.
2. Change a light in a disposable Blender working file. Have a new agent session detect the issue against the last accepted revision and prepare a camera proposal. Confirm that its read-only inspection has not modified the source.
3. Approve a camera change, reopen the candidate, compare the updated camera and the preserved light, and verify the original remains available. Check both aspect ratios where affected and keep manual texture, rig and cache work outside the approved scope.
4. Change the Blender file again after approval. Refuse the stale application and show the next comparison or approval action. Separately test a manual edit to the very camera property that Animatic Studio is trying to update.
5. Test cancellation, a missing linked source or an interrupted candidate build. Preserve the verified predecessor. Reopen after saving and check that agents can distinguish the approved version, the candidate and the revision they actually inspected.

## Proposed detail for this beta

Treat opening at a shot as inspection. If the matching take is absent or outdated, offer the last verified take and an explicit preparation action. Show the selected camera, frame, aspect and source revision before asking permission to create a candidate.

**Witness case.** Use a clean project and a received Blender copy with a resized camera or manual light. Verify downtime and reopening paths through the installed launcher. A failed transfer leaves the prior Blender reference openable from the same shot.
