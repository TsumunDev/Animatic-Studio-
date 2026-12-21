# 2.5.1-beta · Projection — Screening and alternatives

**Builds on** 2.5.0 and follows [Fichiers](FILES-WORKSPACE.md). **Demonstrable result** Review a whole episode, compare a variation and keep one decision across a recut.

**Status · Local Windows candidate.** [Sprint index](../README.md) · [Roadmap](../../feuille-de-route-java.md#after-20) · [Directing](DIRECTING-AND-COVERAGE.md) · [Episode orchestration](EPISODE-ORCHESTRATION.md)

Review a playable scene and make a precise decision about its story, framing or performance. Keep the primary decision visible and preserve the ability to explore a different version.

## Local candidate

Open **Carte → Lieux et prises → Projection**. Select a completed Orchestre
pass whose scenes have native saved cuts, name the version and choose
**Préparer la projection**. The project keeps the scene order, the current
saved language, the camera and cut values, the selected crop, and the relief
revision. Each native view checks the captured Java inputs when it loads.
The screening plays the sealed episode at 24 frames per second with the
saved witness cues. Opening the screening leaves the editable scene
documents available in their existing workspace.

**Comparer** aligns a second sealed version by scene, shot identity and
shot-local frame. Each side shows its own frame, format and revision. A
shorter corresponding shot displays its last frame. A missing corresponding
shot is shown as unavailable. For edits in the current version, choose the
story cue or marker at the playhead with **Ancrer au repère**. **Revue des
notes** pauses when crossing an unresolved current or moved anchor. Image
notes on an affected scene remain available with an *Ancre à revoir* status.

**Garder ce cadrage** records the camera decision independently of the episode
approval. **Garder cette version de l’épisode** preserves the selected
screening by identity. A changed kept camera or an extension beyond its
reviewed range requires a new framing decision. A later Orchestre pass can
be prepared as a separate version. The first candidate reviews the active
saved language for each cut, with native Java images and text notes. Batch
retouch handoff, guidance drawings, linked Blender frames, render
preparation and combined language approvals remain planned.

### Local verification

The Windows package `releases/2.5.1-beta-projection-r2` opened Home
and the Vallée animatic on a fresh isolated copy. The Rust engine and
desktop suites, strict Clippy and the Python suites passed. The native
episode rehearsal used read-only copies of both original edits and their
resource bindings.

The disposable Vallée episode used two registered scenes. The initial
screening had two 432-frame cuts. The recut added 12 frames and changed
the first camera in the second scene. During episode playback, **Revue
des notes** stopped at frame 504. The event note subsequently resolved to
frame 516 in the recut. The exact-image note stayed available with
**Ancre à revoir**.

The native interaction rehearsal
`projection_screens_compares_and_restores_a_recut` retained the untouched
scene's framing and approved the recut. At the same shot time, both renders
of the untouched scene produced identical PNGs before and after the recut.
The matched revised shot produced a visible camera difference. The review
reopened on the approved version, with the original version still
available. The copied cut and geography records matched their bytes
before the screening edits.

A first comparison exposed map palette timing leaking into the camera
preview. Projection now reads block and biome colors from the sealed
scene's Java client and pack order. Normal episode playback prepares the
next scene while the current scene plays, and waits for the image at a
scene boundary if it is still loading. The Fichiers regression reopened
Markdown, followed a heading link and played the copied MP4.

## Director decision

An intention can be locked for the primary draft, and an identified alternative may still explore a deliberate departure. Keep both versions reviewable. The alternative names the intention it changes and why it is worth seeing. It cannot replace the primary version or unlock a constraint until the director chooses it. Preserve an alternative that is still useful for comparison and protect an approved screening reference.

Allow explicit approval by decision, alongside full-scene approval. For example, **Garder ce cadrage** protects the reviewed camera and framing for the identified shot, aspect and relevant range while timing and the other shots stay editable. Record the version and authority of that decision. Keep **Valider la scène** available for a whole-scene review. If a duration or cut change exposes frames outside the reviewed range or changes the reveal, show that consequence for review. Preserve the accepted camera values until the director explicitly approves a camera change.

## Corrections shared across language versions

When a framing correction affects French and English, prepare one review proposal with the result visible in each cut. Align the previews by story beat and show each cut's actual frame range, transitions and selected aspect. The director can approve both reviewed results together or adopt the correction for one language. Apply the same workflow when both cuts already have approved revisions and keep those revisions available for comparison and recovery.

Record the accepted correction against each selected profile, aspect and reviewed revision. A stale or incomplete preview prevents approval for that scope. Refresh the affected preview or explicitly narrow the approval to the current one. Keep each profile's cut timing, sound and unrelated approvals intact. Flag only the delivery variants affected by the accepted change for a fresh render check.

## First use

The script asks the director to hide Lye until Tsumun turns. Show the complete primary draft with the reveal protected. Offer a separate candidate that reveals Lye early, with its deliberate difference identified before playback. Play and compare the same story moment in both choices, retaining a simple full-scene reading.

1. Select the scene, chosen take, language and aspect. Show which version is the current approved reference, which is a working proposal and whether the preview is current.
2. Play the entire scene with the nearby cuts for context. Pause and compare identified frames, or run the alternatives in sync when their timing matches. For different durations, align by a story moment or selected markers and show both local times.
3. Place a note on a shot, frame or story moment and record the precise revision seen. Provide an option to attach a drawing or an actionable text note. A new cut can move an anchored note or make its reference obsolete. Show what happened before anyone acts on it.
4. Keep a draft choice, adopt a compatible part deliberately or decline the alternative. If adopting it would break a locked decision, identify the affected rule and require a conscious override. Keep approval wording specific to the scene and scope being accepted.
5. After a later change, mark only the affected preview or approval as due for review where the evidence supports that distinction. Keep unaffected notes and the prior accepted take visible. Allow simple whole-scene review with optional approval of a specific framing, timing or acting decision where its dependencies can be identified.

## Acceptance

### Proposed episode review

Continue the existing Orchestre rehearsal from its completed draft. Preserve the same episode and source revisions, then issue one correction affecting only one scene. The revised episode is the next screening candidate, with the original still playable. Verify which shot windows need review again and which existing checks and assets can be reused.

In the simple view, start playback of the complete episode with its selected language and aspect fixed for that review. Make the current plan and active note apparent in the timeline and keep the selection stable when resuming playback. Reuse the [workspace interaction feedback](WORKSPACE-AND-RESOURCES.md#drop-gestures) for markers and controls. Keep the clean screening image free of editor feedback. From a pause, add a note at the playhead or open an alternative from the active scene. Return to the cut at the matching story moment. Before keeping a version, show pending notes, affected locked choices and whether the preview is current. Keep scope explicit for **Valider la scène** and a proposed **Garder cette version de l’épisode**. Both restore the accepted reference by identity after reopening.

In the advanced view, show the source revision, exact image or story-event anchor, comparison frames and the dependencies behind partial adoption. Separate a note that has moved with its story event from a note whose image no longer exists. Keep an alternative editable and visibly labelled while the accepted cut plays independently.

**Confirmed playback behavior.** Default to uninterrupted playback with markers. Offer an optional **Revue des notes** mode that pauses at the next unresolved note for the selected cut. At the pause, show the note and its scene context, with options to resolve it, leave it open and continue, or return to continuous playback. Present notes anchored to the same moment together. A stale image anchor stays available for inspection with a warning and does not cause a pause at an unrelated moment.

**Proposed agent handoff.** Use one action, **Confier les retouches**, from the existing review notes. After screening, it takes the selected notes as a batch. During a pause, the same action can use just the current note. Both entry points show the affected scene and source revision and create the same kind of reviewed task in the existing **Agents** panel. A note remains open until its correction is reviewed. Preserve approved choices and show a stale or conflicting note at its original context before applying any proposed change.

**Render handoff.** After episode review, offer approval alone or approval followed by [render preparation](STAGE-AND-BLENDER.md#from-accepted-animatic-to-render). The combined shortcut opens the same preparation view with the exact episode version selected. The director confirms the render scope after reviewing the required interventions and can leave the animatic approved for later. The same preparation accepts the selected language, aspect and range from [Exporter](PRODUCTION-AND-PORTABILITY.md#export-the-animatic-or-final-video).

### Rehearsal cases

1. Play the primary and alternative reveal at full speed. Confirm that comparison leaves the locked primary untouched and that the difference is clearly identified in the alternate.
2. Compare two cuts of different duration by the selected event and test both language or aspect variants where present. Confirm frame stepping, last frame and audio alignment for each.
3. Leave one note anchored to an event and one to a particular image, recut around them, and verify that the studio reports moved and stale references separately.
4. Approve the framing while leaving timing open. Move a cut without changing the camera, then extend it into an unreviewed frame range. Verify the camera remains protected and the affected framing review is flagged. Also test a change outside the accepted decision, and retain the prior reviewed version.
5. Play the same episode in continuous and note-review modes. Verify that only note review pauses and that two unresolved notes at one moment appear together. Resolve one, leave one open and continue playback. Verify that a stale anchor and notes on another cut or aspect do not trigger the wrong stop.
6. Submit a batch after screening, then use the same action for a single note from a paused frame. Reuse the same underlying notes and task state, refuse a stale correction and expose progress in **Agents**. Open the returned correction from either view and review it against the same approved reference.
7. Approve an episode and close render preparation, then reopen it from the approved version. Compare that request with the screening shortcut. Introduce a manual Blender edit before launch and verify that the affected intervention requires a fresh review while the prior approved animatic and verified render remain available.
8. Prepare a shared framing correction for already approved French and English cuts with different cut boundaries. Compare it in both, accept it once for both and verify both review records and affected deliveries. Repeat with one language selected and with a stale preview in the other. Reopen and verify the untouched profile and both earlier approved versions are still available.
