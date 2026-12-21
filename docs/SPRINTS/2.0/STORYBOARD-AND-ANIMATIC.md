# 2.2.0-beta · Animatique — Storyboard and animatic

**Builds on** 2.1.1 and 2.1.2. **Demonstrable result** Cut across one continuous performance with matching sound, timing and scene state.

**Status · [Local candidate with open qualification](../../HANDOFF/2.2.0-beta.md).** [Sprint index](../README.md) · [Roadmap](../../feuille-de-route-java.md#before-stable-20) · [World and scene coverage](WORLD-AND-SCENE-COVERAGE.md) · [Workspace and resources](WORKSPACE-AND-RESOURCES.md)

Bring a scene from its known place through staging, framing and a playable animatic. Keep the existing storyboard recognizable. Routine changes should take one understandable action. Advanced precision remains available to the director or to authorized agents without becoming a recurring manual task.

## Implementation boundary

The existing Cut owns profile-specific timing and the shared cast. Board edits, validation, undo and atomic storyboard storage remain the only publication path. Timeline gestures and the inspector use the same roll and key edits. Cards retain references by local frame. The audio reader verifies candidate PCM and the review manifest identifies the active film profile. Personal language settings are separate.

## Confirmed workflow

- For normal New World production, use the written scene and canonical map, select its real area, and prepare the matching Blender set before blocking. Keep the map selection linked to the stage and animatic. An offline board can still hold an early idea or reference before a location is ready.
- When a real actor is placed, give it one named timeline row immediately. Detailed controls are revealed on demand. Leave the row empty until the director adds performance.
- Use a continuous performance across camera cuts as the ordinary workflow. Place a scoped movement or clip once on the scene timeline and choose which camera sees it. A cut adjustment retains the existing actor track, clip phase and locked contact sound. When changing the action itself is the goal, show that as a separate editable action with an impact preview.
- Keep common controls direct. Expose precise path, pose, clip and frame controls for fine adjustments when needed. Authorized agent proposals use the same operation as the corresponding UI action and identify which object, range and dependencies are affected. Approval scope for group edits is still open.
- For a walk, the simple action is to click a destination, see the proposed path and adjust it before applying. Also allow drawing the route directly when the path itself matters. Both views edit the same performance. The simple controls should remain sufficient for normal directing. Offer finer timing and motion controls in an advanced view and through the same scoped operations for authorized agents.
- Give the French and English versions their own editing profiles. Each keeps its dialogue takes, cut timing, pauses, subtitle or chat timing when used, approvals and export identity. Share the scene intent, shot and story-beat references, and reusable assets. Selecting the interface language leaves the active film profile selected.

## First scene walkthrough

1. Choose the beach scene on the map, open its stage and add Lye. The timeline displays a single compact Lye row. Place a compatible walk as one movement across the scene, using existing poses or clips where possible. If a necessary movement is unavailable, identify the missing source and retain the scene setup.
2. Frame a wide camera and a closer camera and create the intended cut. Replay the movement across the change. The same stride crosses both images. Save or create a card from an identified camera moment without overwriting existing notes.
3. Use **Inspecter le plan** or its eventual equivalent to see action, camera, duration, current notes, script reference, dialogue, sound and source status. Keep common controls in the Inspector and in discoverable context actions. A clip, a shot, a still reference and a camera remain separate selectable objects.
4. Move the cut around a planted foot. Preview the outgoing and incoming camera, the frame numbers and the audible contact. The current action stays at the same time. Undo in one action and confirm that the original cut and references return.
5. Deliberately change the performance itself. Preview the affected part of the walk, its contact, both camera views and any dependent sound. Identify what needs a fresh review before accepting the change. Keep author-owned manual edits outside the proposed range.

## Direct timeline editing

Select a shot, clip or track with one click and show the corresponding object in the inspector. Use the body of a clip for a move and the visible boundary for a trim or cut adjustment, according to what was selected. Preview the target track, resulting frame and any affected links while dragging. Show guides for snapping to cuts, playhead and markers. Keep frame entry and keyboard nudges available for precision, with the same operation and undo as a drag. Use the shared [interaction settings](WORKSPACE-AND-RESOURCES.md#customization-and-inspection) for snapping, track sizing and feedback.

For an ordinary cut adjustment, keep acting and locked audio in place. A deliberate move of linked items shows the affected range and selections before committing. Finish a valid drag on release as one undoable operation. Escape or an incompatible drop restores the preceding state. When an edit would cross a locked cue or invalidate an approved choice, explain the affected item at the timeline and let the director review the consequence through the existing review workflow.

## Readability, playback and interchange

- The normal stage and animatic use the [native Minecraft Java appearance](JAVA-FIDELITY-AND-COQUELICOT.md#director-decision). Playback, paused view and approved native capture share the same visual inputs and animation state. A returned Blender preview presents the cinematic Coquelicot finish against the matching cut, frame and camera.

- Guide audio drives provisional timing until a recorded take is accepted as the reference for that line or group in its language profile. A newly imported recording is a candidate. If the accepted take needs a different duration, preview a local timing adjustment in that language, including nearby cuts, pauses, locked cues and relevant on-screen text. An authorized agent can propose the adjustment in the episode draft. A change to an approved choice returns for review, and a shared performance change lists all affected profiles before it is applied. Use [Projection](SCREENING-AND-ALTERNATIVES.md#corrections-shared-across-language-versions) to compare and approve shared framing corrections in the affected cuts. Review portrait and landscape readability independently. The [export selection](PRODUCTION-AND-PORTABILITY.md#export-the-animatic-or-final-video) specifies language and aspect for each requested output.

- Use the same scene state and time for live stage playback, board previews and exported animatic. A timeline may show camera cuts and actor tracks together while preserving their different owners. Make linked time behavior visible. A locked line or sound must give a clear reason if an edit conflicts with it.
- Test pause, direct seek, looping, reopening and skipping around a cut at real playback speed, then step frame by frame across the actual contact. Compare the stage, both previews and the eligible export at the same aspect and scene frame. Skip or stale cache conditions require visible feedback. Keep approved capture and the last verified export recoverable.
- Test more than one board image inside one plan. Adding a drawing, opening reference or final pose does not create a camera cut. Reference and drawing identities stay attached to their intended moment when adding a real source.
- Landscape and portrait share the performance and story references. Each format can have its own deliberate camera choice. Report the affected outputs if an edit changes an approved camera or a shared animation. Verify audio position and frame mapping on actual transfers without assuming a single project cadence for all tools.
- Keep final sound work and final editing in their specialized applications. Use [the fidelity sprint](JAVA-FIDELITY-AND-COQUELICOT.md) for material and export quality refusal.

## Acceptance evidence

1. The ordinary flow from actor placement to a continuous movement and two camera views is demonstrable without manual keys in both shots. Count the necessary actions and identify the first unnecessary repetition.
2. Drag a cut before and after the same contact. Verify the previewed target frame, saved cut, pose against both views and locked audio. Repeat with a keyboard nudge and undo. Move a clip separately between compatible targets, cancel one preview and attempt an incompatible drop. Check that a committed edit changes only its intended interval.
3. Create and follow a plan card from a live shot. Reopen the linked storyboard and return to the same map area and stage state. Test an early board reference with no bound model.
4. Compare paused, scrubbed, running and exported frames and the timing of the corresponding guide sound. Repeat after reopening and in both aspects where present.
5. Show a deliberate refusal or a stale proposal, then correct the source and verify the preview and undo. Record the test scene, scope, revised frame and outstanding human review in the current sprint handoff.
6. On a bilingual scene with an approved French cut, import a longer English recording. Verify that import alone leaves guide timing in place. Accept the English take as the timing reference, preview a local timing adjustment and check any locked cue it touches. Compare both cuts and the shared action at the matching story beat. Verify that the French cut and its approval are preserved and that review and export identify the right dialogue and timing. Reopen, change only the interface language and verify that the active film profile stays selected.

## Proposed detail for this beta

Keep source playback, scene time and review frame identity explicit when editing. A cut moves the camera boundary, while a move of a performance or audio cue previews its own affected range. Give a clear difference between the board’s current image and a deliberately pinned comparison still.

**Witness case.** On a real sequence, insert a new cut while a character crosses the boundary and a guide sound overlaps. Reopen, step around the start and end and check the same event in the French and English edits where timing differs.
