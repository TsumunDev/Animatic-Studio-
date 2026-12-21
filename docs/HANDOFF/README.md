# Animatic Studio · Resume here

## Current restart

**[2.2.0-beta · Animatique](2.2.0-beta.md) and [2.1.2-beta · Fidélité](2.1.2-beta.md) are in joint local review.** The current roadmap and integration audits were published in [`41e421b`](https://github.com/TsumunDev/Animatic-Studio-/commit/41e421bf265e794e93bd3d94a41dbdebde15f36f). That publication was documentation-only. Use the [version plan](../SPRINTS/README.md#version-plan) as the sprint order. Recheck Git status, the installed package and the live entry points when resuming. Preserve pending local supporting docs and existing project work.

[Rehearsal evidence](2.0.0-beta.md) · [Shared specification](../SPRINTS/SPRINT-STUDIO.md) · [Roadmap](../feuille-de-route-java.md#current-studio-order) · [Development workflow](../SPRINTS/DEVELOPMENT.md) · [Prompt for a new chat](../RESTART-STUDIO.md#resume-sprints-in-a-new-chat)

Resume on the [Animatique recipe](../utilisation.md#edit-an-animatic) and check the remaining [Coquelicot qualification](2.1.2-beta.md#evidence-and-gaps). Keep the [Accueil](2.1.0-beta.md) and [Atelier](2.1.1-beta.md) packages for comparison. The director paused after Animatique for this review. [Plateau et Blender](../SPRINTS/2.0/STAGE-AND-BLENDER.md) follows it in the roadmap. Keep **Navigation 8 × 8** optional.

The agent runs the complete sprint recipe and records the evidence. Keep later integration work in its assigned sprint and keep commit, push and release tied to explicit authorization for the current change.

**Historical context.** The rehearsal build used the root launcher. Earlier beta work covered workspace clarity, storyboard timing and recoverable Blender transfer. The earlier package locations and checks below remain available as comparison and rollback references.

## Creative agreement

| Workspace | Responsibility |
|---|---|
| Codex | Talk through the scene in French, inspect available tools and propose reversible edits. The director sees and approves the result. |
| Geonexis | Compact, dark, configurable ImGui-style workspace for scouting, blocking, comparison, storyboard, timing and approval. Respect direct manipulation and manual overrides. |
| Minecraft Java and Welt | Read a closed world and the chosen pack order. Keep the editable terrain and the exported snapshot separate. Never write into a source save. |
| Blockbench | Author models, UVs, textures, skeletons and clips. Geonexis directs instances and performances. |
| Blender | Own production geometry, materials, lights, manual refinements and final render. Work through separate, reviewable copies. |
| ArtCraft | Finish editing, sound, effects and images in their respective tools. Verify each exchange independently. |

For New World, Coquelicot is the visual reference, Strates is the comparison and Racines supplies the new scenario. Choose terrain after writing. The river exercise and Vallée are test material. They establish neither story canon nor map coordinates. Use the old Blender scenes read-only. Prioritize readable silhouettes, correct framing, responsive controls and stable playback. There is no mandatory 30 fps target.

## Studio evidence across releases

| Question | Observed through 1.8.0 | Still needs proof |
|---|---|---|
| Can I recover the correct project? | Project identity, duplicate and relocation flows, conflict diagnostics and XZ trajectory warnings exist. | Fresh map, long names, two physical display scales, a deliberately off-crop entrance and a moved project on the director’s setup. |
| Can a host see my stage? | A real local app-server read the shared scene at frame 184, shot 3, camera 9. It returned to `not_shared` after withdrawal. | A fresh conversational turn with the connector present. Discover tools again in the new chat. |
| Can I compare a cut? | P01 +8 and an alternate camera were reviewed beside the original, applied together, reopened and undone on the 58-frame sequence. A local comparison works without sharing. | A physical narrow-screen test and a fresh conversation with the correct version. |
| Can it edit an actor safely? | Root and bone proposal, preview, approval, stale peer rejection and undo were exercised. Proposal and accepted images match. Undo reproduced the start. | Repeat on an externally changed Blockbench rig. Broad control of shots, sets and animation is a goal. |
| Can I trust the picture? | The 1.7.0 two-shot stage reported 349,465 faces, 112 PNGs and zero missing chunks. Dry model families and moving shadows were exercised. | 37 texture fallbacks on this fixture. Compare with Java at the same camera. Check connected shapes, waterlogged states, biome tint and block light. |
| Can I direct motion? | World/local translation, yaw, uniform instance scale and highest-surface placement. Two tracking modes, terrain coverage and overlapping scratch audio. | Overhangs, full rotations, retiming linked actions and hardware playback sync. |
| Can I hand off a shot? | Blender 5.3.1 reopened a new camera copy. Perspective and orthographic errors were below 0.000001. Source take unchanged. | The continuity check preserved a lamp. Check edited rigs, revised cameras and the returned composition on real production. |

[Poursuite](1.8.0.md) separates remembered saves from projects. Use the two-shot 1.8.0 copy to test aim and travel. Check live sound on a real device and compare a returned sequence to its stored reference.

[Mouvement](1.7.0.md) adds shared moving shots, a saved pose shelf and a checked Blender frame jump. Revue now creates stage MP4s, a FilmCraft timeline, SoundCraft markers or aligned WAV tracks and an EffectCraft shot. The editable stage remains authoritative for revisions. The previous manual workflow is still available.

The [1.6.0 exchange exercise](1.6.0.md#local-exchange-exercise) reopened a moving review, a sound spotting session and a 26-frame composition in standalone app processes. The exchange helpers live under benchmarks. Native return is still an explicit link.

In an isolated 1.6.0 host the studio inventory was `scene_context`, `list_cameras`, `list_actors`, `list_shots`, `scene_dependencies`, `preview_frame`, `propose_camera`, `propose_pose` and `propose_shot`. The persistent registration still targets 1.5.1. Explicit-project sessions have a different contract. [Review the scope](../utilisation.md#share-the-current-stage) before testing. A host inventory alone proves neither conversational access nor write authority.

## Local recovery

- From the ERE II workspace enter `Development/NewWorld/Geonexis`. Read applicable instructions and [the repository guide](../../README.md). Check `git status -sb` and `git log -1 --oneline` before assuming the baseline is unchanged. The documentation reorganization follows the published code commit. Preserve pending local edits.
- Previous Windows entry point was `releases/1.5.1-plateau/bin/geonexis-native.exe`. Its SHA-256 starts with `41CECA85`. The engine starts with `0F58DBE7`. Both matched on the documentation pass. See [full hashes, invocation and opt-ins](1.5.1.md#source-cleanup-and-publication-checks).
- Use `releases/1.5.1-plateau/Shortcuts/Gizmos 1.5.1 - Repetition.lnk` on the rehearsal project. Keep the original Vallée draft and all source assets intact. The launchers, client, saves, private demos and QA captures are local. A fresh clone needs its own resources.
- The previous renamed build remains in `releases/2.0.0-beta-animatic-studio`. The original rehearsal package is in `releases/2.0.0-beta-repetition`, and the river exercise lives in `examples/Studio-2.0.0-beta`.
- Robustesse remains in `releases/1.9.4-robustesse`. Its example is in `examples/Studio-1.9.4`. Keep the separate 1.8.5 launcher and example for the director. Use separate copies for rollback. Older readers reject new editorial records. Preserve 1.8.1 Poursuite and the original `examples/Studio-1.8.0`. Keep `releases/1.7.0-mouvement` and its own example for the director’s ongoing test. Keep `releases/1.6.0-contrechamp` for the parallel director test. Keep `releases/1.5.3-reperes` as rollback. Keep `releases/1.5.2-atelier` and the director’s edited 1.5.2 example separate. The static two-shot rehearsal lives in `examples/Studio-1.6.0`. Preserve the 1.5.3 demo.
- Atelier rollback is `releases/1.5.1-plateau`. Preserve the Java baseline and the archived 1.4 builds. Check running host paths before assuming the newest package is the one in use. Do not terminate an existing session for a brainstorm.
- The publication run passed 92 engine/CLI and 173 desktop tests by default, plus 65 Python tests. The default runs skipped 31 desktop and 21 Python tests. Selected GPU, connector and Blender paths ran separately. These results belong to the [published build](1.5.1.md), with human checks still open.

## Find the right record

For Codex, read the [local live and saved-project audit](../SPRINTS/2.0/BACKGROUND-WORK.md#what-exists-today) and [integration evidence matrix](../SPRINTS/2.0/TOOL-BRIDGES.md#integration-audit). They identify the installed rehearsal package, the available tools in the audited host and the remaining work for closed-window production.

| Need | Read |
|---|---|
| Decide what 2.0 must demonstrate | [Roadmap](../feuille-de-route-java.md#proposed-20-acceptance-for-new-world) · [Discussion sheet](../SPRINTS/BRAINSTORM-2.0.md) |
| Trace behavior or resume engineering later | [Sprint guide](../SPRINTS/README.md) · [Engineering map](../SPRINTS/SPRINT-STUDIO.md#engineering-map) · [User paths](../utilisation.md) |
| Reproduce current behavior | [1.9.0 Découpage](1.9.0.md) · [1.9.1 Continuité](1.9.1.md) · [1.9.2 Production](1.9.2.md) · [1.9.3 Orchestration](1.9.3.md) · [1.9.4 Robustesse](1.9.4.md) |
| Previous camera and asset checks | [1.8.2 Confort](1.8.2.md) · [1.8.3 Matière](1.8.3.md) · [1.8.4 Interprétation](1.8.4.md) · [1.8.5 Cinématographie](1.8.5.md) · [1.8.1 Poursuite](1.8.0.md) · [1.7.0 Mouvement](1.7.0.md) · [1.6.0 Contrechamp](1.6.0.md) · [1.5.3 Repères](1.5.3.md) · [1.5.2 Atelier](1.5.2.md) · [1.5.1 Plateau](1.5.1.md) · [1.5.0 Staging](1.5.0.md) |
| Investigate projects, live context, packs, models or camera framing | [1.4 through 1.4.6](1.4.md) |
| Trace early project, camera and storyboard decisions | [1.1 through 1.3](1.1-1.3.md) |
| Investigate the exporter, entities, USD, terrain or recovery | [Java](JAVA.md) · [Rivage](RIVAGE.md) · [Measured exports](../export-071.md) |

Keep this page short when the baseline changes. Put measurements and reproduction commands in the relevant version file. Put accepted requirements in the existing sprint section and priority changes in the roadmap. Record only explicit director decisions as settled.
