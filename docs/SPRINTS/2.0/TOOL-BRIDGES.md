# 2.4.0-beta · Passerelles — Blender and Blockbench exchanges

**Builds on** 2.2.1 and 2.2.3. **Demonstrable result** Return a verified preview and test a selective library update.

**Status · Local Windows candidate for director review.** [Beta roadmap](../../feuille-de-route-java.md#after-20) · [Blender baseline](STAGE-AND-BLENDER.md) · [Resource versions](PRODUCTION-AND-PORTABILITY.md)

Open the correct production shot in Blender, selectively review external revisions and bring back an identified preview. The companion [Welt sprint](WELT-IN-CARTE.md) qualifies editing inside Carte on its own schedule.

## Blender and Blockbench

1. In the simple view, **Ouvrir dans Blender** opens the linked file for the selected take, camera and frame. Show the action at the shot or take. After a successful return, show the candidate preview there as **À revoir**, with access to the accepted preview. The Agents panel links to the same shot and task. These are proposed placements.
2. Before intervention, compare the accepted Blender delivery, freshly inspected source and current studio revision. Show the change and its target. The director authorizes it before an agent generates or writes a candidate. Recheck the inspected revision, use a separate copy and verify reopening before offering adoption.
3. Begin with camera properties already covered by the baseline workflow. Advanced review shows changed, missing, duplicate and conflicting objects by stable identity where supported. Preserve artist collections, links and untouched properties. Qualify objects, clips, attachments and terrain updates individually before expanding automation.
4. For Blockbench, inspect the candidate asset revision and show changes to textures, pivots, joints, clips and attachments. Use a matched scene to compare. Keep the pinned asset version until an explicit adoption. Show incompatible mappings and their affected instances rather than dropping animation silently.
5. Link preview returns to the exact scene, shot, source revision, aspect and frame range. Verify colour and alpha where relevant, timebase and sequence completeness. A stale or incomplete return remains identifiable and the accepted preview remains available. Optional companion panels need a proven recurring use case.

<a id="carte--normal-and-édition"></a>

See [Carte terrain editing](WELT-IN-CARTE.md#carte--normal-and-édition) for the current terrain workflow.

## Integration audit

| Integration | Verified or historically exercised path | Qualification still required |
|---|---|---|
| Codex and Animatic Studio | Installed beta scope and live/saved context harness passed on a copy. A second check reopened project-bound reads without the app. This conversation exposed a smaller live catalog. | [Live review](CODEX-REVIEW.md), [background draft and restart](BACKGROUND-WORK.md) and [full-episode orchestration](EPISODE-ORCHESTRATION.md) are separate levels of qualification. Discover the actual host, never infer tools from the executable name. |
| Blender | The packaged Studio bridge writes a local candidate. During this audit Blender 5.3.1 reopened a disposable copy of the river take in background mode with six camera markers, 432 frames at 24 fps and its relative terrain library present. The separate Blender MCP reported the add-on unreachable and outdated. | Retest a new local transfer with the intended production rig. Verify a final returned sequence and reopening. The optional interactive connector requires its own compatible installation and named target. |
| Blockbench | Authored local models and numeric clips were imported in the beta with known limits. The first path is the saved file and pinned revision. | Qualify the exact Blockbench rigs, textures and animations used in Coquelicot. Compare in-between frames and attachments in all three views. Evaluate a thin exporter after identifying a repeated incompatible feature. |
| Welt and WorldPainter | The manual exchange validates selected Java snapshots. It is the parity comparison route. | Prove local integrated operation, the two supported input routes, staged results, vegetation and scene refresh in [Welt in Carte](WELT-IN-CARTE.md). No live editor capability was exercised. |
| FilmCraft | Historical file exchange exercised a moving review and a nonzero trim. During this audit the installed FilmCraft CLI reported ready with the app closed and inspected the 18-second rehearsal MP4. | Round-trip the exact approved edit with media references, trim and cadence; compare selected source frames and any manual edits. Use the CLI or file exchange even without live desktop control. |
| SoundCraft and EffectCraft | Historical file delivery includes cue markers, WAV guide tracks and a plate composition. Current live tools for these applications were not visible in this chat. | Reopen and return a real mix and an effect pass with exact frame/sample range, alpha and colour where relevant. Keep the end result pinned to the approved cut and catch stale returns. |
| PhotoCraft | Planned use of an identified frame or mask set for optional promotional images. | If included in a beta, reopen the still with its approved frame and crop, return a result and verify it has no effect on the film edit. |

Use the [rehearsal record](../../HANDOFF/2.0.0-beta.md#return-timing-and-exchanges) and [1.9.4 recovery evidence](../../HANDOFF/1.9.4.md#verification) for the exercised subsets. Discovery, executable readiness, a verified local transfer and a verified creative round trip are separate claims. Prove an installed file or CLI route first when it covers the production task. Retain the package and accepted artifacts during cancellation or failure. No third-party update, service activation or publishing is part of qualification unless explicitly authorized.

The eight local [review manifest tests](../../../benchmarks/test_review.py) also passed. Current Blender and FilmCraft audit observations cover opening or inspecting existing artifacts. They establish neither a newly rendered episode nor a freshly conformed edit.

## Acceptance evidence

### Blockbench motion parity

The existing [native importer](../../../native/src/stage/performance/blockbench/source.rs) accepts versions 4.x and 5.x with a bounded set of model elements. The [motion reader](../../../native/src/stage/performance/blockbench/motion.rs) supports numeric local position, rotation and scale, four interpolation modes and the supported playback modes. Expressions, non-bone channels and certain global or quaternion rotation options can fail import. The existing [desktop transfer](../../../native/src/stage/transfer.rs) can record performance samples in a new Blender candidate. The [rehearsal record](../../HANDOFF/2.0.0-beta.md#evidence-by-milestone) proves selected real-model, prop and camera cases. Full source-to-animatic-to-Blender equivalence still needs its own run.

- Keep the authored `.bbmodel` and texture sources pinned. Before a clip is placed, inspect its exact feature requirements and show any unsupported channel, texture, joint or time setting. Keep the matching version, the original project and a way to open the source in Blockbench.
- First qualify the actual New World characters, props and clips. Compare Blockbench, the native stage, the animatic and an independently reopened Blender candidate at keys and between keys. Include hold, loop boundary, first and last frame, negative or near-zero scale when present, speed or trim and a chest contact. Compare pivots, UVs and texture alpha along with motion and actual frame mapping. Resolve different coordinate conventions before interpreting a numeric difference. Recheck a real model revision against its previously approved take.
- For a clip with unsupported but reproducible behavior, propose a Blockbench-generated numeric bake or compare a glTF reference with known provenance. Record source clip revision, sampling rate, duration and repeat behavior. Verify the evaluated result before enabling delivery. Camera-dependent or state-dependent motion needs equivalent inputs and remains unresolved if it cannot be represented faithfully. Keep direct import as the compatible daily path and consider a versioned Blockbench export adapter only if real assets justify it.

References: [Blockbench project format](https://blockbench.net/wiki/docs/bbmodel/) · [Animation expressions and baking](https://blockbench.net/wiki/guides/animation-expressions/) · [Blockbench export formats](https://blockbench.net/wiki/guides/export-formats/).

### Blender production rigs and series physics

The studio animatic sets shot timing, cameras and the intended performance shot by shot using the authored Blockbench clips. For final animation, qualify dedicated Blender rigs by character family. Keep the approved studio performance available as a reference layer. Map the source joints and root movement to the Blender rig by versioned identity, rest pose and units. Include explicit attachment points for held items and reliable foot and hand targets. Start with one authored player rig from the late Coquelicot dialogue. Add other player variants and nonhuman rigs only as their mapping and visual result are verified.

1. Establish a fidelity baseline in Blender using the studio's approved poses, root path, framing and frame range. Compare the direct transferred reference against the mapped production rig before applying constraints. Use a separate production action or a comparable isolated layer for refinements such as hand placement, foot planting, contact and controlled secondary motion.
2. Record timing landmarks that should survive refinement, such as a contact, sound cue, cut, launch or landing. When refinement changes a locked landmark, return the affected shot and proposed timing change to the studio review rather than silently updating the edit. Blender can return a rendered preview at the same shot and frame range. Preserve the editable Blender rig in its production source.
3. Keep the series' movement and physics rules configurable. Begin with authored Blockbench timing as the reference and document the intended behaviour for grounded movement, jumps, falls, held props and any series-specific exception. Add Blender constraints or simulations where a shot calls for them. Scope physics settings by scene or shot, verify reproducible caches and preserve them when a resumed render needs them. Use a verified bake of evaluated transforms where appropriate. Blender's [Bake Action](https://docs.blender.org/manual/en/latest/editors/nla/editing/strip.html#bake-action) gives a path to evaluated keys, with mapping and interpolation still requiring a local comparison.

**Witness.** Use Coquelicot as the aesthetic, motion and character reference. Compare the approved source performance and Blender rig before refinement, then verify the refinement on an existing contact and a short movement spanning a cut. Separately test a jump with an intentional series-specific trajectory. Compare takeoff, apex, landing, nearby cuts and guide sound. Reopen and replay a render using the same rig and cache revisions. Keep an artist-owned correction intact when an agent requests another candidate.

### Transfer cases

1. Open a validated Blender take from the shot. Verify origin, model and resource links, camera and frame. Detect a manual light change, approve a scoped camera update and reopen the new candidate with the light intact. Check a stale proposal and a missing middle frame in a returned sequence.
2. Improve an authored Blockbench animation and flag an incompatible joint. Inspect the result on a witness shot. Reopen an older episode and confirm that it still resolves its original clip and rig.

## Proposed detail for this beta

For each transfer maintain one receipt with shot, camera, source revision, aspect, frame range and the verified media status. Keep unsupported comparisons visibly unresolved. Treat third-party companion panels as an optional convenience for repeated work.

**Witness case.** Transfer a take with a hand-edited light and then return previews of both aspect ratios. Check one interrupted result and one incorrectly referenced frame. Reopening retains the same accepted relation and the agent can tell which edit is still pending.

## Local candidate

Use the Windows root launcher for `releases/2.4.0-beta-passerelles-r3`. The shipped
native executable SHA-256 is `46F656128B0A1F12FF0C7DA38DADCA3005B8FB9BBC608D61619AA7AB497ED2DF`. The launcher reopened
Home, and its Animatic view showed the adopted P03 preview at scene frame 184.
**Retour de production** in the shot inspector runs the same sequence scan as
the existing Blender reference reader. Choose the first numbered frame under
the project. The receipt binds the candidate to its scene, film language,
shot, source sequence, current camera revision, aspect and absolute frame
interval. It records the film rate and consistent per-frame PNG format. A
new candidate remains **À revoir** separately from the retained reference; a
second verification precedes adoption. Reopening retains the editable cut and
the separately saved return. Adopting uses the existing cut and undo owner.

The local transfer exercise reopened a six-shot Blender 5.3.1 production.
A selective two-shot camera update kept the edited light, the other camera
signatures, the armature pose samples and the 384,835-face terrain layer.
A manual lens conflict blocked the overlapping update. The PNG return used
that real production's P03 sequence with two leading handles, a trim of two
frames and 48 editorial frames. Removing image 185 refused the incomplete
sequence. The complete candidate reopened as pending and adopted without
altering the shot duration or playhead.

The Blockbench selective model update continues to use its explicitly mapped
bindings and per-instance policy. Direct production rig and existing model
replacement checks cover the locally exercised rigs. Retargeting to a new
Coquelicot finishing rig, matching its artistic render in both aspect ratios,
and show-specific physical simulation remain separate qualification.
