# 2.6.1-beta · Production — Production and portability

**Builds on** 2.1.1, 2.4.0 and 2.5.1. **Demonstrable result** Reopen a project from its `.animatic` file, relink a moved library once, and verify an episode delivery in the requested format.

**Status · Product design.** [Sprint index](../README.md) · [Roadmap](../../feuille-de-route-java.md#after-20) · [Workspace and resources](WORKSPACE-AND-RESOURCES.md) · [World and scene coverage](WORLD-AND-SCENE-COVERAGE.md)

## Director decision

Use the common New World library in normal production. When the library moves, relink its root once instead of fixing each episode or file separately. A self-contained copy is an explicit action for transfer or archival. Ordinary episode folders stay connected to shared sources and retain their reference to the exact version used.

Build on the resource identities established in [Atelier](WORKSPACE-AND-RESOURCES.md#folder-tree-and-libraries) and the approved episode revision established in [Projection](SCREENING-AND-ALTERNATIVES.md#proposed-episode-review). Keep the first rehearsal narrow: one movable library, an approved episode and one portable copy. Extend it to more projects only after the simple path reopens cleanly.

## Automatic saving, project saves and sessions

The director wants routine changes saved automatically and one explicit action to save the whole current working session. The current [user guide](../../utilisation.md#storyboard-and-animatic) already documents autosave for storyboard edits when idle or paused. The [Robustesse handoff](../../HANDOFF/1.9.4.md) records bounded recovery of an earlier cut. Extend these contracts without treating the existing cut recovery as a backup of all project files.

| Action | Saves | Behavior in a failure |
|---|---|---|
| Automatic save | The editable state after a completed operation. Save one drag on release rather than writing at every pointer movement. Group an accepted agent operation with its affected records and preserve its undo. | Show a saving, saved or attention-needed state near the workspace. Keep the last readable revision and preserve unsaved changes for retry. A stale writer must not overwrite newer work. |
| **Enregistrer le projet** | Flush pending edits for the active project's supported documents. | Identify the failing part and leave its last valid file available. Do not mark the project saved if the necessary writes did not complete. |
| **Enregistrer la session** | Flush writable open projects and save the list and positions of their tabs, maps, scenes, playheads and layouts as a recoverable workspace state. | Report which project or tab needs attention. Preserve the last complete session record or show partial availability explicitly on restore. Do not write to external Blender or Blockbench sources as a side effect. |
| **Version nommée** | Preserve a deliberate milestone and links to the compared source versions. | Restore as a separate candidate or on explicit review. Keep it independent of short-term recovery, normal autosave and the optional portable episode copy. |

Preserve the distinction between project edits, session state, short-term recovery history and a named milestone. Ask about retaining tabs as described in [Home and stage entry](HOME-AND-STAGE.md#tabs-and-session-recovery). Where one action touches multiple records, verify the recoverable result before reporting completion. Document what resumes after an interruption and which external dependencies still require their own backup or relink.

## Working project and shared library

- Keep a stable library identity, a configured root and relative references inside that root. Keep the known version of files used by an episode, including models, clips, audio and reference media. A path change belongs to relocation. Changed contents belong to source revision and require a separate comparison or explicit adoption when they affect approved work.
- Apply the same version pin to draft work. Relinking resolves existing references. Adopting a newer version is an explicit update with a comparison and a visible list of affected scenes. Preserve previously used versions through the library's revision or project reference flow where possible, so shared assets can evolve while approved episodes remain reproducible.
- If an episode folder moves and the library is still available, locate the episode and reopen it against the same sources. If the library moves, offer one root-level relink and show the matching, missing or different revisions before committing it. Reuse existing project identities and trusted source-folder controls.
- During a disconnected drive or missing-file case, keep the episode and its approved preview browsable where locally available. Identify the affected source, scene and output, and preserve the existing verification and export checks. An unrelated or similarly named folder must not silently replace the intended library.
- Keep original creations, linked resources, accepted deliveries and regenerable preview caches distinct in the project inspector. Treat relocating the library and changing an episode's selected source as distinct changes in the history.

## Windows project document

Treat `.animatic` as the planned project document. Double-clicking it opens Animatic Studio at the intended project context. Use a small, versioned document with a stable project identity and a resume target. Keep the existing folder structure and linked sources available. Preparing a self-contained episode remains a separate explicit operation.

- Use the Windows file association and the in-app open command to reach the same project-opening path. A project document should have a clear target: the normal saved resume state, or an explicitly chosen place such as a scene and its map, stage or animatic. A project entry does not restore unrelated windows or projects. **Reprendre la session** retains that role.
- Store relative paths to project-local content when possible. After relocating a project, validate the identity and reuse the library relink workflow. If the exact scene or frame is unavailable, explain why and offer the nearest valid project context without silently creating a new project.
- Keep compatibility with opening the existing project folder. Use a disposable project to test file association, spaces and accents, moving the project, a missing library, an unavailable target view, and reopening through an already-running instance. Show what should happen when the saved document comes from a newer Studio version.

## Prepare a self-contained copy

1. Select the episode, scene range or approved revision to transfer. Show the planned copied files, missing dependencies, approximate size and anything that remains external. Reuse the scene coverage and file delivery records instead of collecting the entire series library or Java world by default.
2. Select a separate destination. Copy only resources that can be included and retain their identified versions. Keep the original episode and shared library untouched. Report resources that cannot travel and how they must be supplied.
3. Reopen the result in a fresh context with the original library unavailable. Verify that every declared bundled reference resolves from the new root and that excluded resources are clearly shown. Keep the archive a separate copy with a traceable source revision.
4. On cancellation, unavailable storage or a failed verification, keep the previous approved project and any already verified archive available. A partial candidate must not become the active episode.

## Export the animatic or final video

Use one **Exporter** action with three ordinary choices: **Animatique** or **Vidéo finale**, landscape **16:9** or vertical **9:16**, and the active French or English editing profile. Prefill the active language, use landscape as the initial episode preset, and allow the project to remember its preferred format. Export only the requested combinations. Advanced options can select several combinations, choose a scene or excerpt, and reuse named presets. Keep preset labels and settings separate from social platform names and changing upload requirements. Thumbnail production follows its own workflow.

Use the selected language profile's timing and the requested aspect's framing. A vertical output uses a checked portrait camera or a proposed reframing that can be reviewed and saved for that aspect. Surface unavailable framing or media on the affected output. Changing the export selection preserves the montage and any existing approved camera. Show the planned type, language, aspect, range and available sources before launch.

The animatic uses the studio's native preview and its existing fidelity checks. The final video uses the approved edit and matched Blender delivery. If final media must be rendered or refreshed, open the existing [render preparation and confirmation](SCREENING-AND-ALTERNATIVES.md#proposed-episode-review). An authorized agent can submit the same structured choices within its task scope and receives the same eligibility report and output record. Reuse an existing verified output only when its approved edit, framing and render inputs match.

## Acceptance

### Finished delivery and recovery

Propose one reviewed delivery record for the approved animatic, the returned picture, the selected language and aspect, the audio mix and any subtitle or graphics files required by the delivery brief. Use the approved revision of the [language profile](STORYBOARD-AND-ANIMATIC.md#readability-playback-and-interchange) and the selected aspect. Keep exact source revisions, frame range, audio sample alignment and the matching external project links. Resolve picture, audio and effects through the existing FilmCraft, SoundCraft and EffectCraft routes when qualified. Reuse playback in **Projection** to compare the delivered picture with the approved animatic and inspect the first changed shot. The studio owns the status and provenance. The designated finishing tool owns its editable project and creative changes.

Check candidate media for missing frames, wrong variants, a changed middle frame, incorrect trim or sample alignment and unsupported colour or alpha. For an interrupted render, resume only verified compatible ranges after rechecking the exact camera, rig, look and asset revisions. Keep the previous accepted image and mix available until the entire delivery is reviewed. Treat optional uploads or publishing as separate actions.

When collecting an episode for archiving or transfer, retain completed task receipts and output provenance as project history. A copied project does not carry the original host's active scope, queue authority or connector registration. To continue work after a move, rebind the job to the verified project and inputs and obtain the new context through the [background workflow](BACKGROUND-WORK.md#scope-conflicts-and-recovery).

### Export cases

1. Open a bilingual episode with a longer English cut. Select French landscape and English portrait for the animatic. Verify that only those outputs are produced, with the right camera, frame range, audio and identity. Reopen the episode and confirm that the original timelines are unchanged.
2. Request a portrait final video without eligible portrait framing. Show what needs review. Add and approve a portrait camera, then request the final video again and confirm that any required Blender intervention follows render preparation. Verify the approved landscape output is still available.
3. Submit the same export selection from the interface and as an authorized agent. Verify identical eligibility and version identity. A failed or cancelled render preserves the last verified file. Resume without redoing independent outputs that still match.

### Portability cases

1. Open two episodes linked to the same library. Move the root to another disk or an accented path on a disposable setup, then relink it once. Verify both episode references, frame identities and pinned versions independently.
2. Present another root with matching filenames but different contents. Expose differences and preserve the old reference unless a change is approved. Verify a missing root does not invalidate unrelated local previews.
3. Move one episode while leaving the library in its original place. Reopen from the moved directory and compare the last approved work and source resolution.
4. Collect a transferable copy, disconnect the source library and reopen the result. Verify the declared dependency set, exclusion messages, size and playback. Compare recorded provenance with the approved episode before marking the copy suitable for transfer.
5. Move a camera, save an actor change and interrupt a subsequent write on disposable data. Verify recovery of the last acknowledged state, refusal by a stale session and a usable retry.
6. Save a workspace with two open projects and a standalone map. Restart, restore the session and verify each active scene, tab and playhead. Repeat with a missing drive and a failed project save. Check the per-project reports and verify that the unaffected project still opens. Confirm that autosave rolls forward without replacing the named milestone.

## Proposed detail for this beta

Propose a portable-copy preview listing what will be collected, what remains linked and which outputs are regenerable. Verify a successful package before announcing it ready. A named approved version carries a thumbnail and points at the exact resource revisions.

**Witness case.** Move the shared library, then try a disconnected drive and an interrupted copy. Verify a relink does not replace pinned assets and that the exported collection alone can open the same approved frame.
