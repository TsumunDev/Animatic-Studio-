# 2.5.0-beta · Orchestre — Episode orchestration

**Builds on** 2.2.5 and 2.3.0. **Demonstrable result** Go from an explicit script handoff to a complete two-scene draft with observable progress even when the studio window closes.

**Status · Local candidate for saved-scene review passes.** [Sprint index](../README.md) · [Roadmap](../../feuille-de-route-java.md#after-20) · [Codex review baseline](CODEX-REVIEW.md) · [Directing and coverage](DIRECTING-AND-COVERAGE.md)

Give the writing team an editable episode draft assembled by agents from their script, staging direction and verified sources. Preserve direct human editing and explicit approval where artistic or production authority matters.

## Local candidate

In **Carte → Lieux et prises → Agents · Épisode**, explicitly hand over a
local script and staging instructions. The project keeps the pinned text,
in-order scene selections, linked route notes and saved shot revisions. A
separate worker verifies the selected Java chunks and prepares a review for
each scene. The panel plays timed cards using existing shot durations and
cue annotations. It can take the director back to the editable scene on
Carte. Missing terrain or missing cuts produce labelled cards. Later
handoffs can reuse compatible scene results. A superseded cut is displayed
as a conflict.

The same durable passage is available to the local connector with
`episode_passes`, `start_episode_draft` and `control_episode_draft`.
Starting and controlling a pass require explicit project edit mode. Up to
16 passes are kept in `episode-work-v1` under the bound project. The playable card review
covers saved shots and fallback beats. Live script synchronization, agent
generation of new 3D cuts, language variants and production assembly
remain open.

### Local verification

The Windows package `releases/2.5.0-beta-orchestre-r2` prepared a copy of
La vallée with two neighbouring registered frames and two saved six-shot
cuts. A local editor submitted the script, closed its connection and a
separate observer reopened the two results. Both cuts kept 432 frames
each, the pinned script and a locked cue. The linked route note was
visible in the pass record. A read-only client and a stale map revision
were refused.

In a copied task record, a worker interruption recovered the same pass
on attempt 2. A separate 12-scene pass on the copied Welt snapshot
was stopped while active and resumed under the same ID. A later handoff
changed one excerpt and reused the other
scene. A manual recut during the interrupted pass came back as a
conflict while the other scene stayed reviewable. A third scene with
missing Java terrain displayed a labelled 72-frame sketch. The two
original copied cuts and geography had identical digests at the end.
The r2 package rereads committed state after acquiring a released
worker lease, so a finishing worker is reported as ready.

The native `episode_panel_reopens_a_real_pass` rehearsal opened the
same review on Carte, played and stopped the cards, then restored
the neighbouring frame from its scene link.

## Confirmed workflow

The director wants a short path from finished writing to the final video. The storyboard and Minecraft-like animatic provide the scene-by-scene production reference for the agents. Carry the approved edit, camera, contact cues and asset versions forward through the existing Blender preparation flow. Automate deterministic work such as verifying inputs, preparing approved scopes, assembling the render queue, checking returned frames and attaching them to Projection. Expose one episode-level result, with scene details available when needed. Preserve the director's animatic review and Blender confirmation gates.

1. The director and collaborators finish writing, then the director explicitly hands the selected script revision and staging instructions to the agents for the production pass. Pin that revision to the episode draft. A later author revision starts a new production pass only when the director hands it over. Resolve the real location and scene-sized set, and identify the language, aspect, chronology and existing approvals.
2. Start the entire episode after handoff. Agents prepare the authorized staging, cameras, performance and edit, making routine provisional decisions in scope. A witness scene may be used for internal qualification when it pays for itself. Production does not wait for the director to review a test scene. Report unresolved prerequisites and protected conflicts at their scene while independent work continues.
3. Default to a single director review of the complete playable episode. The live **Agents** panel, storyboard and timeline still show work as it lands, and ready scenes are available if the director opens one. Distinguish readiness from acceptance. Surface important provisional decisions, affected outputs and asset versions. Respect intentional French and English timing differences.
4. Keep a manual editing route in the same project. The director can tweak a cut or camera in the simple or advanced view. Later agent passes must see which revision changed and preserve the director's work unless an explicit new instruction permits a change.
5. Continue toward the requested video deliverable under the authorized scope and tool boundaries. The verified Minecraft resource and pilot-look checks still apply. Blender interventions require the documented pre-approval and safe-copy workflow. A complete draft or successful local export does not imply publication.

## Optional live preview during writing

- The director can enable a provisional animatic preview while the authors write in their document. Show the script and playable animatic preview side by side, with the linked scene and the source revision used for the current image. Refresh the affected passages after an edit settles. Changes can show up directly in the storyboard and timeline while the preview is enabled.
- Default to timed storyboard cards when the real set, actor or shot preview is unavailable. Use existing references, authored sketches or clearly labelled beat cards. Once the real set and actors are ready, show the matching 3D preview at the same shot or beat while preserving timing, annotations and revision links. Choose the most useful preview available per shot. Cards are writing previews and follow the existing production export requirements when a final output is requested.
- Keep the exploratory preview visibly distinct from the episode draft based on a handed-over script. Preserve the last playable preview if a passage is incomplete, a dependency is missing or the document becomes unavailable. Highlight a pending update without interrupting playback or moving the selected scene.
- At handoff, the director selects the finished revision. Keep a playable animatic next to that exact script version and let the production pass reuse compatible exploratory work under its own review. Apply the existing Minecraft fidelity and Blender approval rules to any requested delivery.

## Task context and progress

- At handoff, check the episode inputs at the point of use: handed-over script and staging intentions, route or location, real stage coverage, cast and required clips, guide or recorded dialogue, and target output variants. Show what an agent can start immediately and which missing input blocks only a scene or delivery. Use timed cards for optional writing previews and retain the existing fidelity gate for exported media. An incomplete production input remains visible in the episode review.

- Receive individual and grouped correction requests from the same [Projection note handoff](SCREENING-AND-ALTERNATIVES.md#proposed-episode-review). Keep the original note anchors and show work through the existing **Agents** panel.

- Record the scene or episode, target version, chosen inputs, protected decisions, proposed changes and produced draft. Use project-owned records so continuation is possible after a session closes.
- Keep review notes on their original shot or range by default. The director can explicitly promote an instruction to scene, episode or series scope. Carry the original example and wording with it, then show the instruction on later agent passes where it applies. A local exception can override a broader creative preference for its own scene. Show the effective scope and source of each instruction in advanced review. Reusable guidance applies to future drafts and preserves accepted edits until a scoped revision is requested.
- Use [the episode route in Carte](WORLD-AND-SCENE-COVERAGE.md#editable-episode-routes) as directing input. Recover its ordered waypoints and notes, fill in unspecified portions as part of the complete draft and show the proposed route with the scenes. Preserve authored waypoints and flag material conflicts at the affected scene.
- Show independent scenes or operations progressing, ready scenes available to play and precise blockers. Show agent activity when the host exposes it. One readable task history remains useful without host-specific agent data.
- Use [the background job and saved-draft model](BACKGROUND-WORK.md#proposed-project-and-worker-model). Create one episode task, split only independent work, and persist the applicable script excerpt, decisions, job state and artifact IDs. An authorized task can continue with both windows closed while its runner remains available. The open studio reads the same committed records. Reopen or reconnect at the last verified step without rerunning approved or unchanged scenes.
- The director chose a live view of agent work. The storyboard and animatic timeline should visibly update as authorized draft edits land. Provide a small **Agents** entry that opens a collapsible panel, with participant activity, the current task and links to the affected scene, shot or track. Initial placement at the left is a design option. Distinguish an edit applied to the live draft, a queued proposal, a ready scene and an approved decision.
- Keep the working preview responsive at a useful cadence. Follow changes when desired or pause the visual follow while inspecting a shot, without stopping work. Keep the current selection, scroll and playhead stable unless the director explicitly follows an agent or the current target no longer exists. Avoid applying partial updates that would briefly display contradictory shot, cue and actor states.
- Reuse versions and undo rules for live work. Authorized compatible changes can update the draft in view. An agent's stale edit cannot replace a newer manual change or an approved decision. Present the competing change separately if both touch the same property or dependent time range. Resume with the last acknowledged state if the connection drops. Show actual participants and progress only when supplied by the session.
- Keep actions accessible from the scene, shot or actor they affect. Offer one reviewed, reversible operation for a compatible group. If an earlier manual correction or approval makes a proposal stale, explain the conflict and recompute only the affected scope.
- Prefer one coherent episode plan with compact shared references to the pinned script and decisions. Give each task only the relevant excerpts, scene state and dependencies. Reuse verified scene work and summaries, batch compatible corrections, and rerun only the affected scenes after review. Use local deterministic tools for scanning assets, checking timing, resolving references, preparing validated transfers and verification. Ask an agent for decisions that need creative context. Keep intermediate reports compact and avoid repeated passes over unchanged material. Show model usage only where the host actually reports it. Compare usage, repeated work and delivered quality on the same initial draft and on an isolated correction before claiming savings.

## Acceptance

### Proposed episode rehearsal

Use two neighbouring scenes on the canonical map, one finished script revision, a deliberately locked reveal and a missing source in one exploratory card. Pin the episode, script revision, location and active language or aspect in the task context. Make the first playable scene available while work continues on the second, without requesting interim approval. Label scenes **En préparation**, **À revoir**, **Bloquée** or **Validée** according to their actual state. The proposed simple view opens the complete draft for screening when ready. The advanced view exposes source versions, changed timing and conflicting edits behind the same entry.

Use the verified [closed-window scene and job](BACKGROUND-WORK.md#acceptance-and-evidence) as the prior capability. The new proof is composition across scenes. Once the draft is playable, hand the exact episode version, variants and unresolved decisions to [Projection](SCREENING-AND-ALTERNATIVES.md#proposed-episode-review). Prefer a single episode status, with scene status and affected ranges shown where the director can act on them.

On a document update, show what passage changed and reserve it for the optional writing preview. On explicit handoff, create the next production pass using that script version. In the finished draft, open a scene and recover its source excerpt, contributing task and latest playable preview. Qualify an interrupted session by restarting and following the same task state without reapplying a saved edit.

### Rehearsal cases

The script handoff is an explicit step in the rehearsal. Enable the optional preview and revise one passage while an episode draft exists. Verify that only the linked exploratory scene updates and that the active production draft retains its original source. Hand over the finished revision deliberately, then confirm the visible animatic matches that snapshot and the prior draft remains available for comparison.

Play a timed sketch or beat card for a scene whose set is pending, then attach the matching 3D preview. Verify that the shot, notes and timing remain aligned and the missing-resource state stays explicit until the source is ready.

1. Give an authorized task a short episode with two scenes, an intentional reveal and a locked line. Produce a complete editable draft, making the first scene available while the second proceeds. Verify the geographic link, approved direction and provisional decisions.
2. Manually change a cut or camera in the first scene while a later task is preparing a new pass. Verify the changed revision is detected and the edit is preserved or surfaced as a conflict. The unaffected scene can continue.
3. Pause the task or close and reopen the project. Recover the ready drafts, active scene, protected work and remaining steps from the project. Compare the returned version with the editor view and exercise undo and independent review.
4. Watch two independent draft tasks from the **Agents** panel. A storyboard card and an animatic edit should appear as their work is saved. Navigate to an affected shot, pause visual follow and verify the current playhead stays readable. Edit the same cut concurrently and verify that the conflict is shown without discarding the manual edit or the independent update. Reconnect and verify that prior operations are not applied twice.
5. From a complete episode, submit several notes that touch only one scene. Verify reuse of the unchanged scene, the handed-over script and the active decisions. Confirm the studio presents a new playable episode revision for comparison without dispatching a new pass over the unaffected scene.
