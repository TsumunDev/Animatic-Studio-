# Animatic Studio · feuille de route Minecraft Java

[Current handoff](HANDOFF/README.md) · [Mesures Windows](export-071.md) · [Matrice de parité MiEx](parite-miex.md)

## Current studio order

**Release phase · Beta.** Beta 2.0 is the rehearsal baseline. [2.3.1-beta · Planches](SPRINTS/2.0/STORYBOARD-BOARDS.md#local-candidate) and [2.4.0-beta · Passerelles](SPRINTS/2.0/TOOL-BRIDGES.md#local-candidate) are the current local candidates for review. 2.1, 2.2, 2.3, 2.4 and later milestones remain in beta until the director opens [release qualification](SPRINTS/2.0/2.0.0.md). The path to 3.0 describes product capabilities, with release timing decided separately.

**Director decision • 20 December 2026.** Animatic Studio connects the director's creative tools around a Minecraft animatic. Codex is the conversational workspace. The native studio owns the visible project, staging, camera and timing decisions. Blockbench remains the model and rig editor. Blender remains the production and final rendering application. Keep detailed editing and finishing external. No fixed 30 fps target. Measure responsiveness at a stated quality.

[Complete implementation sprint](SPRINTS/SPRINT-STUDIO.md) · [Poursuite audit and tests](HANDOFF/1.8.0.md) · [Next discussion](SPRINTS/BRAINSTORM-2.0.md) · [Fresh conversation prompt](RESTART-STUDIO.md)

**21 December 2026 · Director decision.** Animatic Studio is also the visual planning space for a whole episode before any map, actor model or camera exists. Offer **Commencer un storyboard** and **Ouvrir le plateau 3D** directly from home. Both lead to the same editable project. Direct staging stays fast for an improvised cinematic. A place, one real actor, a camera and a held picture remain a useful first 3D test. The [creative handoff](HANDOFF/VISION-STUDIO.md) records the approved direction, examples, trade-offs and next discussion.

### Versions through 2.0

[Detailed sprint index](SPRINTS/README.md#version-plan) · [Shared delivery rules](SPRINTS/SPRINT-STUDIO.md#version-delivery) · [Director exercise](SPRINTS/2.0/2.0.0-beta.md)

| Target | Director outcome | Dependency to exercise |
|---|---|---|
| [1.8.1 · Poursuite](SPRINTS/2.0/1.8.1.md) | Move a shot with or without its acting | Local baseline. Preserve both reorder modes and standalone world history |
| [1.8.2 · Confort](SPRINTS/2.0/1.8.2.md) | Resume a world and an entire workspace | Two real displays, a moved project and an offline source |
| [1.8.3 · Matière](SPRINTS/2.0/1.8.3.md) | Judge a doorway, waterline and lit interior | Matched Java camera and the selected resource packs |
| [1.8.4 · Interprétation](SPRINTS/2.0/1.8.4.md) | Direct a performance through a model revision | A real rig, a revised wrist and a held item |
| [1.8.5 · Cinématographie](SPRINTS/2.0/1.8.5.md) | Compose a moving two-shot under a bridge | Surface picks, actor targets and both camera formats |
| [1.9.0 · Découpage](SPRINTS/2.0/1.9.0.md) | Edit six shots, a line and a contact | Shot, scene and clip clocks with a locked line |
| [1.9.1 · Continuité](SPRINTS/2.0/1.9.1.md) | Revisit a place in two story states | Stable origin, independent set snapshots and an adjacent crop |
| [1.9.2 · Production](SPRINTS/2.0/1.9.2.md) | Revise a Blender shot without losing artwork | Revised take, artist-owned edits and a returned sequence |
| [1.9.3 · Orchestration](SPRINTS/2.0/1.9.3.md) | Review alternatives with Codex and ArtCraft | Explicit sharing, local approval and optional file exchanges |
| [1.9.4 · Robustesse](SPRINTS/2.0/1.9.4.md) | Recover safely on a large Windows project | Recovery tests, previous reader and packaged Windows build |
| [2.0.0-beta · Répétition générale](SPRINTS/2.0/2.0.0-beta.md) | Direct a complete practice sequence | One continuous 432-frame rehearsal and human review |

**Scheduling.** 1.8.0 and 1.8.1 share the [Poursuite report](HANDOFF/1.8.0.md). The four 1.8 candidates have separate test records. Physical and visual acceptance remains open. See [1.8.2 Confort](HANDOFF/1.8.2.md) · [1.8.3 Matière](HANDOFF/1.8.3.md) · [1.8.4 Interprétation](HANDOFF/1.8.4.md) · [1.8.5 Cinématographie](HANDOFF/1.8.5.md). The next five candidates are in local review. See [1.9.0 Découpage](HANDOFF/1.9.0.md) · [1.9.1 Continuité](HANDOFF/1.9.1.md) · [1.9.2 Production](HANDOFF/1.9.2.md) · [1.9.3 Orchestration](HANDOFF/1.9.3.md) · [1.9.4 Robustesse](HANDOFF/1.9.4.md). The [beta exercise](HANDOFF/2.0.0-beta.md) records the first six-shot run and remaining checks. Keep those checks open for qualification. Reconcile actual installed releases and active source changes first. Keep director checks open while moving independent work forward. Do not equate packaging with approval.

### Product coverage

The following A–I areas identify responsibilities across versions. Use the version plan for sequencing and this table for the latest evidence and outstanding cross-checks. The Java history below remains available for targeted defects.

| Order | Result for the director | Baseline and next gate |
|---|---|---|
| [A · Library](SPRINTS/SPRINT-STUDIO.md#a-project-library-and-daily-interaction) | Manage a project without hunting through folders | 1.5.3 adds a responsive project toolbar, safer scale changes and reversible off-crop inspection. 1.8.1 shows the latest world before the demos and shares bookmarks with the world browser. Exports remain optional. Physical mixed-display acceptance remains open. |
| [B · Codex and MCP](SPRINTS/SPRINT-STUDIO.md#b-shared-context-and-mcp) | Review agent work live and let a scoped task continue from the saved project | The beta package verifies live proposals and no-window saved reads. [Arrière-plan](SPRINTS/2.0/BACKGROUND-WORK.md) qualifies playable saved drafts and durable local jobs before full episode automation. |
| [C · Java fidelity](SPRINTS/SPRINT-STUDIO.md#c-minecraft-fidelity-from-the-same-scene-data) | Judge the real Minecraft opening, pose and silhouette | 1.7.0 covers dry Java fences, walls and clear panes. 1.8.0 adds dry stained panes and iron bars. Compare the same camera in Java. Block light and waterlogged shapes remain open. |
| [D · Stage](SPRINTS/SPRINT-STUDIO.md#d-direct-manipulation-and-cameras) | Manipulate actors and cameras directly in the viewport | 1.5.3 adds temporary camera cycling, per-scene assignments and a reviewable starting situation. Check physical input and DPI changes. 1.6.0 adds independent portrait and landscape cameras. 1.7.0 adds intermediate camera snapshots and easing. 1.8.0 adds aim, travel and X/Z coverage. Check subject occlusion and competing targets. |
| [E · Blockbench](SPRINTS/SPRINT-STUDIO.md#e-blockbench-actors-and-motion) | Replace one authored model while preserving approved shots | 1.5.3 adds ground placement from a local folder and per-clip endings. 1.6.0 compares an external edit including pivots and clips. 1.7.0 saves compatible local poses. Continue with attachment remapping, equipment fit and contact |
| [F · Animatic](SPRINTS/SPRINT-STUDIO.md#f-animatic-timing-and-sound) | Reorder a shot knowing exactly what moves | 1.6.0 previews integer-frame rolls, preserves total length and distinguishes locked from relative cues. Check long playback, action ownership and device sync. 1.8.0 mixes overlapping live cues in a bounded window. 1.8.1 optionally moves actors with reordered shots. Test retiming across duration changes |
| [G · Terrain](SPRINTS/SPRINT-STUDIO.md#g-terrain-continuity-and-welt) | Revisit a set at different story moments | 1.6.0 retains six previous set versions and compares one to the local scene. Use the external two-tile trial as a baseline for integrated Welt editing in 2.4.1-beta |
| [H · Blender](SPRINTS/SPRINT-STUDIO.md#h-production-handoff-and-return) | Open the matching production shot and bring back a preview | Fresh and continuity copies exist. A controlled light survived a continuation. 1.6.0 can pin a returned still and detect changed inputs. 1.7.0 opens the corresponding frame of a verified delivery. 1.8.0 checks every returned PNG against a local reference. Prove hand-edited camera continuity |
| [I · Optional exchanges](SPRINTS/SPRINT-STUDIO.md#i-other-tools-and-outputs) | Connect verified audio, effects, edit and image tools | 1.6.0 exports fresh stage stills and 48 kHz reference positions. External checks reopen moving proxies with a 32-frame lead, a cue session and a plate composition. A saved 32-frame native trim also passed. 1.7.0 exposes video, edit, scratch stems and shot transfers in Revue. Test returned audio and an edited composition |

<a id="before-stable-20"></a>

### Work identified after the Beta 2.0 rehearsal

The [rehearsal beta](HANDOFF/2.0.0-beta.md) is delivered. Use it for regression evidence. The director's next priority is the daily path from opening a project or a Java world to directing, reviewing and handing off a shot. The table below records the work identified after the rehearsal. The numbered plan sets its delivery order. The [creative handoff](HANDOFF/VISION-STUDIO.md#after-the-rehearsal-beta) records the approved direction and open product choices.

| Proposed sprint | Director outcome | Exit scenario |
|---|---|---|
| [Identity · Delivered](SPRINTS/2.0/2.0.0.md#animatic-studio-rebrand) | Apply the public name **Animatic Studio** to the application, Windows launcher and current documentation. | The renamed local package reopened the rehearsal project on a copy and passed the connector scope check. Preserve the earlier package for rollback. |
| [Home and stage entry](SPRINTS/2.0/HOME-AND-STAGE.md) | Distinguish project covers from world icons or map previews. Resume either directly and create a stage from a selected zone. | From home, reopen a project at its last workspace and a world at its last map view. Open an unfamiliar world, select an area and create a stage without a Blender export. Explain any missing requirement at the entry point. |
| [Workspace and resources](SPRINTS/2.0/WORKSPACE-AND-RESOURCES.md) | Combine the project folder tree with quick libraries and a stage that reveals controls as content is added. Make layout, interface scale, colours, track height, viewport aids, preview quality and shortcuts configurable. | Open an empty stage, add an actor from the proposed action and compare the visible controls. Drag a model and a clip with previews and undo. Reopen with the chosen layout, check actor details and verify the clean animatic. |
| [Java fidelity and Coquelicot look](SPRINTS/2.0/JAVA-FIDELITY-AND-COQUELICOT.md) | Match in-game Minecraft Java appearance in the native stage and animatic. Match the cinematic Coquelicot finish in Blender. | Start with the late dialogue in both aspects, then the bay and relief. Compare each output to its own reference with shared framing and source assets. Refuse export when an approximate or missing Minecraft resource is visible and show where to correct it. |
| [Storyboard and animatic](SPRINTS/2.0/STORYBOARD-AND-ANIMATIC.md) | Keep the existing board, add a focused shot inspector and direct one continuous performance across cameras. | Move a cut around the same foot contact without duplicating actor motion. Compare playback, seek, loop, reopening and export. Verify both aspects and the route back to the same map selection. |
| [Stage direction and Blender](SPRINTS/2.0/STAGE-AND-BLENDER.md) | Compare shot and actor-eye views, detect manual Blender edits and require approval before an intervention. | Open the intended camera and frame, detect a manual light change, then apply an approved camera change to a separate candidate. Reopen and verify the edit, the preserved light and the previous reference. |
| [Codex review](SPRINTS/2.0/CODEX-REVIEW.md) | Review complete playable drafts with the provisional choices, affected shots and task progress visible. Broader orchestration follows after 2.0. | Share one scene, receive a complete draft with a provisional framing and review it in context. Reject stale work and undo an accepted proposal. Confirm access withdrawal with a fresh session. |
| Beta qualification | Qualify the daily workflow, migrations, offline startup, lost resources, two displays, interruptions and measured responsiveness as the beta progresses. | Reuse the [qualification checklist](SPRINTS/2.0/2.0.0.md) on copies and real scenes. Record the installed build, regressions and director feedback. |

**Cross-cutting essentials.** Use [consistent, adjustable interaction feedback](SPRINTS/2.0/WORKSPACE-AND-RESOURCES.md#drop-gestures) across the studio. Preview the target and effect of direct manipulation and preserve one-step undo for completed gestures. Apply this to actor placement, timeline edits and review controls in their owning sprints. Keep proposals reversible and independently reviewable. Preserve a minimal project memory from the first decision. Require real Minecraft assets or an explicit missing-resource state. Keep manual ownership across software boundaries. Prioritize a verified camera round trip. Broader automation follows the [capability sequence](HANDOFF/VISION-STUDIO.md#production-ownership).

**Interaction rule for all sprints.** The director approved simple, understandable controls as the normal way to work, with richer controls available on demand for people and scoped agents. Follow the [shared interaction rule](SPRINTS/SPRINT-STUDIO.md#interaction-consistency) for reuse, placement and verification across views. Each new sprint should document the ordinary action and the advanced controls only where they materially change the result.

### Proposed 2.0 acceptance for New World

The director's normal production route starts with the written scene and an identified location on the canonical pregenerated world. Keep the series spawn as a named landmark with its source revision and story reference. Prepare the real scene crop and matching Blender set before character placement and animation. Verify the scene origin against the world, and avoid exporting terrain outside the scene's coverage. Keep the optional offline board available for exploratory work.

Use one closed Java snapshot, one authored Blockbench actor, a prop and six shots at 24 fps. Pick the terrain after writing. A previous pilot can guide lighting without fixing the geography. Keep the same editable project throughout the [sprint exercise](SPRINTS/SPRINT-STUDIO.md#end-to-end-exercise). Record each source revision, the approved frames and the result after reopening. These are proposed release criteria, pending a director run.

| In sprint order | Evidence required for the first production sequence |
|---|---|
| A | Open a fresh map on two display scales, resolve a pack conflict and reopen after moving the project. Compare two set versions. Account for every actor outside the crop without moving an intentional entrance. Recover a previous revision on a copy. |
| B | From a new chat, identify the active shot, frame and rig. Compare a camera, a gesture and a cut proposal. Invalidate an old proposal with a manual edit, revoke access and reconnect. |
| C | Match the Java camera at a doorway, connected fence, bank and waterline. Check transparency, pack priority, biome colour and lighting. List every visible substitution. Require a reviewed reference for the affected shot. |
| D | Track a moving actor with an editable camera path. Repeat a local rotation and ground move across a display change. Reopen separate landscape and portrait framings. |
| E | Reimport a texture, clip and renamed joint. Compare pivots, equipment, hand contact and feet. Resolve links explicitly and keep the original performance playable. |
| F | Move a cut one frame around frame 168. Keep the voice cue fixed, overlap ambience and a footstep, and show which keys follow a reordered shot. Undo and replay after reopening. |
| G | Extend the same bank by one adjacent tile with a stable origin. Compare the seam, retain local edits and restore the old set. Qualify Welt separately on two real tiles if used. |
| H | Match the first, contact and final frames in a Blender copy. Change a light there, update one camera and retain the light. Return a preview keyed by shot, frame, aspect and revision. Change the shot and flag the stale preview. |
| I | Reopen the Windows package without source overrides. Verify backup, interrupted work and rollback. Export an identified review with its media and timebase and reopen it in the chosen review tool. |

Keep automatic rig solving, comprehensive coverage of unseen blocks, a full editing suite and additional connectors outside the first acceptance run. Record failures against A–I here and in the handoff. A tool advertised by a host still needs a successful operation on the chosen project.

**Validation scene.** Revisit a river, direct an actor and a fox, move a cut around a fixed sound, change a Blockbench model, preserve a hand-edited Blender light and return a preview. Restart both the desktop and Codex. The project must explain what changed and which shot is active. See the [full exercise](SPRINTS/SPRINT-STUDIO.md#end-to-end-exercise) and [design decisions](SPRINTS/SPRINT-STUDIO.md#decisions-for-a-real-design-session).

<a id="after-20"></a>

### Numbered beta plan through 3.0

The [version plan](SPRINTS/README.md#version-plan) owns the exact sprint order, prerequisites and results. The numbered milestones below are design targets. Beta 2.0.0 remains the delivered rehearsal. A date for stable release follows a separate director decision.

| Beta series | Delivery focus | What the director can see |
|---|---|---|
| [2.1 · Daily studio](SPRINTS/README.md#21--daily-studio) | Home, resources and image fidelity | Open a real world, build a stage and check it against the pilot look. |
| [2.2 · Scene direction](SPRINTS/README.md#22--scene-direction) | Animatic, Blender, camera coverage, acting, scoped Codex review and local background work | Direct and review one complete scene. Open a verified take, preserve manual edits and recover a scoped scene task after a runner interruption. |
| [2.3 · Episode geography and boards](SPRINTS/README.md#23--episode-geography-and-boards) | The single production map, editable routes and storyboard images | Trace where a scene takes place and share its board. |
| [2.4 · Tool integration](SPRINTS/README.md#24--tool-integration) | Selective Blender and Blockbench updates, then the first integrated Welt workflow and a WorldPainter parity inventory | Return the correct preview and edit a terrain draft in Carte. |
| [2.5 · Episode drafting and review](SPRINTS/README.md#25--episode-drafting-and-review) | Live agent drafts and screening decisions | Receive a playable episode and review a variant or a specific decision. |
| [2.6 · Continuity and production](SPRINTS/README.md#26--continuity-and-production) | Story states, versioned libraries, recovery and portable projects | Retain accepted history and reopen an episode after transferring it. |
| [3.0 · Series](SPRINTS/README.md#30--series) | Seasons, arcs and standalone projects | Follow a story across seasons on the same map and inspect a cross-season revision. |

#### Delivery dependencies and early proofs

| Start with | Build on it |
|---|---|
| Betas 2.1 and 2.2 establish one editable scene, a safe camera exchange and scoped draft review. Record project, scene, shot, location and revision identity and measure the same route at each increment. | Réalisation and Jeu extend the same camera and performance tracks. Planches reads their shot and panel data directly. |
| Décor owns one canonical map, coverage and geographic links. Exercise the existing manual Welt exchange on two tiles as a comparison baseline. | 2.4.1-beta qualifies integrated Welt editing in Carte with the production overlays still visible and a scoped agent operation. Continuité owns story state and transitions. Série composes both on the same map. |
| Reuse the beta approval, undo and revision rules for live and saved drafts. Qualify one scene and one recoverable local job in 2.2.5. | Orchestre expands to a complete two-scene rehearsal with live and background progress. Projection reviews the same snapshots and variants. Standalone storyboard images can ship on their own path. |
| Accueil verifies one project identity, a recoverable stage entry and independent map and project resume records on the existing formats. Atelier introduces reusable asset references and their exact versions before approved shots depend on them. | Production qualifies the complete library relocation, named milestones and portable archive. Série exercises those guarantees across seasons and episodes. |
| Qualify native Java appearance and a scoped camera transfer on known local data. Keep the final Blender look and production-rig checks attached to their own reference renders. | Passerelles proves motion through the dedicated Blender rig. The final render uses the approved animatic as the camera and timing reference. A missing rig qualification blocks that delivery path while native directing stays testable. |
| Establish a reproducible snapshot and a checked seam across two tiles before integrating Welt editing into Carte. | A Welt prototype can compare edits against those same tiles. Normal episode drafting can use the generated world without needing the optional editor. |

Measure preview, first usable map, opening the first shot, Blender export and first open separately. Compare the same terrain, resource packs, framing and quality. Reuse a short witness scene across betas, then add a two-scene episode and a two-season continuity run. Keep candidate qualification and release designation tied to the director's decision.

#### Cumulative rehearsal plan

The agent extends an existing disposable project or restores a verified fixture at each milestone. Keep the artifact, source versions, installed build, observed result and remaining limit in the existing version handoff. Reuse the indicated checks for affected work, including a refusal or recovery case.

| At the end of | Build and reopen | Proof carried into the next milestone |
|---|---|---|
| 2.1 · Daily studio | A stage created from an unfamiliar Java save, a separate map visit and an imported actor with a pinned clip | The same crop, actor source and recent context reopen. Compare the reproducing shot to its native Java and Blender look references. |
| 2.2 · Scene direction | One edited scene with a held prop, a locked sound cue, a hand-edited Blender light and a Codex draft | Stage, animatic and verified Blender take agree on timing and named inputs. Close both desktop windows and verify the authorized work continues. Interrupt its runner and recover the same saved task through the next client. |
| 2.3 · Episode geography and boards | One world with linked scene footprints and an editable character route. One clean storyboard image. | Open a shot from its footprint and return to the same selection. Compare the board image with the studio preview and retain a planned route segment with no Blender set. |
| 2.4 · Tool integration | A revised clip on a real Blender rig and an optional terrain draft on a copied world | Reopen the returned sequence under the original shot and restore the prior rig or terrain version. Verify the reported affected area after changing vegetation across a tile boundary. |
| 2.5 · Episode drafting and review | A complete playable episode from one handed-over script and a second revision from one round of notes | Preserve the earlier episode and its approved decisions. Compare a shared camera correction in both language cuts and approve it together or for one language. Show what changed and which unaffected scene or render ranges were reused. Prepare a render without replacing the approved take. |
| 2.6 · Continuity and production | An accepted episode and its media after a library move, with a portable copy on a separate root | Recover the exact episode version, language, timing and character state with the old library unavailable. Treat missing dependencies explicitly and retain its approved delivery. |
| 3.0 · Series | Two episodes across a season boundary and a standalone cinematic | Track the accepted ending into the next season on the same map. Inspect the impact of a deliberate change while keeping the standalone route usable. |

### End-to-end production audit

Follow one short episode through the entire numbered beta plan. Use a valid branch of the intended Chronogenesis world, the real Blockbench cast and a pinned script. Reuse the river rehearsal where it already demonstrates a capability. Qualify new production claims against the actual installed tools. The historical Java milestones below remain the detailed record for terrain and export algorithms.

**Authoring and render boundary.** Blockbench owns authored animation clips. Animatic Studio imports selected revisions and produces the storyboard and Minecraft-like 3D animatic, the agents' scene-by-scene reference for staging, camera and timing. Blender owns the cinematic finish, production rig refinements and final rendered picture. Automate the path from the handed-over script to the complete animatic, and from the approved animatic to verified Blender frames. Carry one reviewed episode revision through the handoff so the finishing job can follow the existing cut. Preserve original textures, actual asset IDs, source motion, approved camera and final look. A lightweight review preview stays separate from full-quality render inputs. A visible approximation or lost required animation detail blocks the affected delivery.

| Workflow boundary | What the existing design or evidence covers | Gap to close in the sprint |
|---|---|---|
| Workspace → project → source | Map and project resume, scoped resources and direct stage entry | Confirm one recoverable project and linked sources after interrupted creation, relinking and reopening. [Accueil](SPRINTS/2.0/HOME-AND-STAGE.md) · [Atelier](SPRINTS/2.0/WORKSPACE-AND-RESOURCES.md) |
| Script → map → set | Explicit script handoff, optional timed writing preview, annotated episode routes and crop-based sets | Before an agent starts, identify missing cast, clips, dialogue, scene coverage and required variants. Keep the affected portion actionable while independent scenes proceed. [Orchestre](SPRINTS/2.0/EPISODE-ORCHESTRATION.md) · [Décor](SPRINTS/2.0/WORLD-AND-SCENE-COVERAGE.md) · [Welt](SPRINTS/2.0/WELT-IN-CARTE.md) |
| Blockbench → native stage → animatic → Blender | Actual rig, clip, prop and contact imports have selected rehearsal evidence. Blender receives sampled motion on a new transfer. | Verify authored motion across the cut, then qualify a dedicated Blender production rig without changing approved contact timing. Review series-specific physics as a deliberate refinement. [Jeu](SPRINTS/2.0/ACTING-AND-MOTION.md) · [Passerelles](SPRINTS/2.0/TOOL-BRIDGES.md#blender-production-rigs-and-series-physics) |
| Java assets and pilot look → approved image | The ordinary Minecraft view and cinematic Coquelicot V11 are distinct references. Beta evidence lists visible residual differences. | Compare in-game appearance to the native stage and animatic, then the cinematic finish to Blender. Use shared framing, source assets and poses for still and moving comparisons in both aspects. [Fidélité](SPRINTS/2.0/JAVA-FIDELITY-AND-COQUELICOT.md) |
| Performance and script → reviewable episode | Timed cards, playable scenes, annotated storyboard images and linked drafts | Use guide audio for provisional timing and the accepted recording as the timing reference for its French or English editing profile. Protect locked cues and validate each localized cut, text cue and review state at its own boundaries. [Animatique](SPRINTS/2.0/STORYBOARD-AND-ANIMATIC.md) · [Planches](SPRINTS/2.0/STORYBOARD-BOARDS.md) |
| Screening → targeted revision → render | Complete episode review, live agent status, markers and optional note pauses, safe Blender candidate | Use the same episode revision through note handling and render preparation. Test an obscured or out-of-date Blender dependency and return the finished picture beside the approved animatic. [Projection](SPRINTS/2.0/SCREENING-AND-ALTERNATIVES.md) · [Plateau et Blender](SPRINTS/2.0/STAGE-AND-BLENDER.md) |
| Picture, sound and effects → finished delivery | Local moving review, stems and preview returns have partial evidence. Publication requires a separate action. | Qualify a real returned mix and finished cut by sample/frame range, cadence, colour and variant. Use one [export selection](SPRINTS/2.0/PRODUCTION-AND-PORTABILITY.md#export-the-animatic-or-final-video) for animatic or final video, landscape or vertical framing, and language. Test missing media and resuming a render without mixing source revisions. Let the existing finishing applications own their detailed edits. [Production](SPRINTS/2.0/PRODUCTION-AND-PORTABILITY.md#finished-delivery-and-recovery) |
| Delivered episode → archive → later season | Pinned assets, shared-library relink, portable episode copies and linked seasons have design sheets | Reopen an approved episode without the original library and connect its accepted story state to the next season while retaining independent films. [Continuité](SPRINTS/2.0/STORY-CONTINUITY.md) · [Production](SPRINTS/2.0/PRODUCTION-AND-PORTABILITY.md) · [Série](SPRINTS/2.0/SERIES-AND-ARCS.md) |

Future interface work can extend the existing appearance settings with saved Home section placement after the common workspace controls are verified.

Prefer existing surfaces for new checks. Use the asset library for Blockbench support status, the shot inspector for missing inputs and the affected frame, **Projection** for side-by-side review, and render preparation for final artifact validation. Start with a two-scene rehearsal using recorded or clearly identified guide audio. Extend it to the full episode and disconnected archive before cross-season qualification. The agent runs and repairs the complete recipe. Measure script handoff to first playable episode, approval to first verified render, correction to revised episode, and the number of manual steps. Record studio latency, Blender time and model usage separately where available. Use a same-quality repeated run and an isolated revision to prove reuse.

### Agents and integration audit

The local studio currently has two distinct entry points: live sharing for the open stage and a trusted project-bound process for saved data and selected operations. Audit both from the installed executable as well as the actual Codex tool catalog. One agent can inspect saved data without the application window. Preparing an editable animatic in that mode, recovering a job after the client exits and resuming an interrupted agent session remain separate deliverables.

| Version and boundary | Required proof |
|---|---|
| [2.2.4 · Revue Codex](SPRINTS/2.0/CODEX-REVIEW.md) | The actual host discovers the right tools, respects the current share, compares one playable draft and withdraws access without changing saved work. |
| [2.2.5 · Arrière-plan](SPRINTS/2.0/BACKGROUND-WORK.md) | A project-scoped task continues while both Animatic Studio and Codex windows are closed, recovers a known job after a runner interruption and reconnects to the same candidate in the desktop review. |
| [2.4.0 · Passerelles](SPRINTS/2.0/TOOL-BRIDGES.md#integration-audit) and [2.4.1 · Welt](SPRINTS/2.0/WELT-IN-CARTE.md) | Verify each recipient's original input, local file or tool route, return, provenance and recovery independently. An unavailable optional live connector does not invalidate a verified file route. |
| [2.5.0 · Orchestre](SPRINTS/2.0/EPISODE-ORCHESTRATION.md) | Prepare and recover the same episode scope across scenes. |
| [2.5.0-beta.1 · Fichiers](SPRINTS/2.0/FILES-WORKSPACE.md) | Read Markdown, play a local MP4 and resume project or standalone file tabs. |
| [2.5.1 · Projection](SPRINTS/2.0/SCREENING-AND-ALTERNATIVES.md) | Review the complete episode and replay only affected operations when corrections arrive. Continue independent work during a blocked scene, and recover the same review after restarting. |
| [2.6.1 · Production](SPRINTS/2.0/PRODUCTION-AND-PORTABILITY.md) and [3.0.0 · Série](SPRINTS/2.0/SERIES-AND-ARCS.md) | Open the intended project or scene from its `.animatic` document, reopen approved work after relinking, and keep project, episode and series scopes distinct when moving or comparing outputs. |

### Product benchmarks with acceptance criteria

These comparisons use documented workflows and current source. Carry the useful behavior into the owning sprint. Judge it on the Studio's project, scene and output model.

| Reference | What to adapt and verify |
|---|---|
| [Zed project panel](https://zed.dev/docs/project-panel) | Preview a library resource without taking over the working tab. Pin it when asked and reopen the same project and resource context. [Atelier](SPRINTS/2.0/WORKSPACE-AND-RESOURCES.md#ui-implementation-evidence) |
| [Storyboard Pro animatics](https://docs.toonboom.com/help/storyboard-pro-24/storyboard/getting-started/animatic.html) | Make timeable panels playable with guide sound. Replace a draft board image with a real stage image while retaining its timing, notes and shot membership. [Animatique](SPRINTS/2.0/STORYBOARD-AND-ANIMATIC.md) |
| [DaVinci Resolve Edit](https://www.blackmagicdesign.com/se/products/davinciresolve/edit) and [Blender strip editing](https://docs.blender.org/manual/en/5.1/video_editing/edit/montage/editing.html) | Differentiate moving a clip from adjusting a shared cut. Show the frame and snap target before committing, retain a precise keyboard path and check that approved sound remains in sync. [Direct timeline editing](SPRINTS/2.0/STORYBOARD-AND-ANIMATIC.md#direct-timeline-editing) |
| [Frame.io comparison](https://help.frame.io/en/articles/9952618-comparison-viewer) and [timecoded notes](https://help.frame.io/en/articles/9105251-commenting-on-your-media) | Compare a returned candidate to the approved cut and locate a note at its original frame or story beat. Verify that a retimed image anchor stays inspectable and that a two-language correction can be reviewed and approved once. [Projection](SPRINTS/2.0/SCREENING-AND-ALTERNATIVES.md) |
| [OpenTimelineIO](https://opentimelineio.readthedocs.io/en/latest/) | Consider a timeline exchange adapter only if a real finishing destination needs it. Compare range, source identity and marker survival against the existing EDL and manifest route. Media references and timeline exchange stay separate from the `.animatic` project document and portable copy. [Production](SPRINTS/2.0/PRODUCTION-AND-PORTABILITY.md) |
| [WorldPainter](https://github.com/Captain-Chaos/WorldPainter) and [Welt](https://github.com/Ruralpainter857/Welt) | Use the audited source as a comparator for parity inside Carte. Qualify the first reversible stroke, exact target-world preservation, and trusted editable project conversion, then track the remaining tool families individually. [Welt source audit](SPRINTS/2.0/WELT-IN-CARTE.md#source-audit-and-integration-choice) |

### Research triggered by production needs

The following broader capabilities remain unassigned. Revisit them when the narrower workflows above show a recurring cost.

| Later possibility | Revisit when |
|---|---|
| Full-body IK, automatic lip sync, procedural gait and physics | Repeated contact or dialogue corrections remain expensive after manual targets and clip controls |
| Live Minecraft, Blockbench or Blender synchronization | Verified snapshot exchanges and conflict handling are insufficient for a measured repeated task |
| Concurrent editing by multiple directors | Project-local versions and explicit location reuse fail a real multi-episode workflow. The 3.0 series overview remains in the numbered plan. |
| Advanced real-time rendering and exhaustive rare block coverage | A documented shot needs more than the supported visual subset and a Blender comparison |

Finishing remains with the chosen external tools. A missing visible hero prop or broken transfer in the acceptance sequence is a current defect even if the general solution belongs later.

## Historical qualification and Java backlog

The earlier targets below are retained for traceability. Checked work means the documented subset was exercised. A historical executable path identifies the measured build and may require a separate rebuild. Keep only the current studio, one known working predecessor and the independent Java baseline installed in the active release folder.

## 0.7.1 Rivage · P2 scope

The requested P2 controls are available for compact Java scenes. The broader J milestones below also cover other formats and rendering work. See the [usage guide](utilisation.md#rivage-settings-in-the-compact-textured-exporter) and [verification report](export-071.md).

| Area | Available | Remaining validation or scope |
|---|---|---|
| J17 water | Variable corner heights, flow UVs, lava, waterlogged overlays and slab limits | Complex submerged shapes and pack-specific flow orientation |
| J19 biomes | 3D quart samples, corner colours, pack colormaps, adjustable mixing, deterministic plant offsets | Custom biome rules missing from the client, swamp noise and comparison with Minecraft pixels |
| J23 caves | Two radii, energy, air and solid costs, combined hiding and filling | Compare winding cross-sector tunnels against MiEx and test missing neighbours |
| J21 materials | Double-sided display, layer separation, name limit, gamma, alpha threshold and emission | General PBR generation, gamut conversion and arbitrary pack shaders |
| J20 animation | Java texture timelines, variable duration, interpolation, phase, speed, FPS and frame interval | Animated block transforms, atlas packing and entity animation remain separate |
| J01–J06 navigation | Per-object frustum checks, bounded temporary arrays and staged activation | Document cold transitions at equal coverage. No frame rate gate. |

## Calendrier proposé

Java 1.0 is the local baseline after user acceptance of the Faune workflow. The table keeps the original J01–J35 targets, including unverified fidelity cases. [Studio 1.1 development](#codex-scene-memory-and-welt) covers J36–J40. Local checks and human acceptance are recorded separately.

| Version cible | Ce que l’utilisateur pourra faire | Critère de passage | Travaux |
|---|---|---|---|
| **0.7.1 · mémoire et diagnostic** | Connaître le coût estimé de l’export avant de lancer Blender, distinguer la scène stockée de la vue active et choisir le partage de géométrie. | Sur 512², comparer trois modes sans écart de surface. Sur 1 024², mesurer l’ajout et le retrait des zones, les pics RAM et le p95 à couverture égale. Documenter les estimations manquées et les arrêts. | J07, J29, J35 |
| **0.7.2 · exports interrompus** | Reprendre un calcul compact après annulation ou panne et choisir un répertoire de travail. | Interrompre en cours de calcul, redémarrer et comparer les surfaces au témoin. Refuser les secteurs périmés si monde, origine, packs ou options changent. Vérifier le nettoyage après réussite. | J07, J14, J29 |
| **0.7.3 · carte et sélection** | Garder une carte réactive pendant les déplacements, sélectionner au bloc et retrouver l’origine dans les dimensions atypiques. | Tester zoom et déplacement rapides, changement de dimension et de pack, coordonnées négatives et coupe au milieu d’un chunk. Contrôler que la dernière sélection seule détermine l’export. | J08 à J12, J27 |
| **0.8.0 · eau et biomes** | Exporter des pentes d’eau, des blocs immergés et des teintes cohérentes entre carte et scène. | Comparer des rives, escaliers immergés et transitions de biome aux frontières de chunks, avec et sans pack. Rejouer le même cadrage dans MiEx et Minecraft. | J10, J17, J19, J34 |
| **0.8.1 · filtres et occlusion** | Affiner les exclusions, les objets individuels et le traitement des grottes, du verre, des feuilles et des formes partielles. | Vérifier les deux côtés de chaque coupe, les cavités traversant deux secteurs, la priorité des exceptions et la conservation des faces visibles dans le fichier rouvert. | J18, J22, J23 |
| **0.8.2 · ressources et matériaux** | Diagnostiquer les conflits de packs et mieux restituer les modèles complexes, l’alpha, l’émission et les textures animées. | Inverser les packs et vérifier l’image réellement embarquée. Contrôler variantes, rotations UV, premières et dernières images, transparence et absence de scintillement. | J15, J16, J18, J20, J21, J26, J33 |
| **0.9.0 · régions et LOD** | Enregistrer plusieurs régions avec paramètres indépendants et activer volontairement une représentation allégée pour naviguer. | Recharger les préréglages, vérifier les chevauchements et les origines. Sans LOD, retrouver le détail du témoin. Avec LOD de vue, vérifier le rendu à pleine qualité. | J13, J14, J24, J25, J27 |
| **0.9.1 · entités et animation** | Choisir les entités, objets équipés, poses, mouvements et animations de blocs à exporter. | Tester listes autorisées et exclues, pivots, cadence et reproductibilité des images. Vérifier qu’aucune simulation n’est lancée implicitement. | J30 à J32 |
| **0.9.2 · USD et échanges** | Exporter une scène USD structurée et retrouver les réglages nécessaires à une reprise. | Réouvrir les références, instances, matériaux et transformations dans les logiciels cibles. Comparer les axes et l’échelle au fichier Blender. | J27 à J29 |
| **1.0 · qualification Java** | Utiliser un parcours documenté et reproductible sur des cartes de tailles et de styles différents. | Rejouer la matrice fonctionnelle et publier les écarts restants. Comparer 512², 1 024² et une carte avec packs sur plusieurs passages comparables. Signaler toute configuration hors budget. | J06, J34, J35 et écarts de la matrice |

**0.7.3 local candidate.** [Map and selection](utilisation.md#map-and-selection) covers launcher folders, saved map points, interrupted reads, palette refresh, exact compact crops and fixed surface anchors. [Reproduction and remaining checks](HANDOFF/JAVA.md#map-and-selection) include tall dimensions and the Java 26.3 map. Legacy Anvil conversion, arbitrary POI records and a ceiling cutaway remain open.

**0.8.0 local candidate.** [Water and biomes](HANDOFF/JAVA.md#water-and-biomes) covers Java stair voids and a river crossing two chunks with different biome colours. The map and compact scene read the same water colour field. The [MiEx probe](HANDOFF/JAVA.md#rivage-shoreline-comparison) compares 479 shared water columns. Minecraft and MiEx visual comparisons, pack-specific stair models and other complex submerged shapes remain open.

**0.8.1 local candidate.** [Filters and occlusion](HANDOFF/JAVA.md#filters-and-occlusion) covers family exceptions, individual objects, partial opaque boundaries, glass and two tunnels across a sector seam. General tag rules, arbitrary block entities and long cave networks still need work.

**0.8.2 local candidate.** [Texture priority](HANDOFF/JAVA.md#texture-priority) records overlapping PNGs and checks which bytes and animation settings survive a pack reorder. Wider model, overlay, emission and PBR coverage remains open.

**0.9.0 development.** [Regions and viewport relief](HANDOFF/JAVA.md#regions-and-viewport-relief) covers independent settings, optional aligned origins and a temporary coarse background in Blender Solid view. Small render controls cover Workbench, Cycles and warmed EEVEE. Variable LOD by distance, block-specific priorities, UV preservation and cold EEVEE reproducibility remain open.

**0.9.1 local candidate.** [Equipment and motion](HANDOFF/JAVA.md#equipment-and-motion) extends [saved anchors](HANDOFF/JAVA.md#saved-entity-anchors) with wearable shells, dyes, trims, frames, paintings, transformed displays, held items and optional keyframes. The stand has six pivots. Wind affects individually exported plants. [Saved creatures](HANDOFF/JAVA.md#saved-creatures) covers nine species, native Blender bones, rigid skinning, held gear and optional idle and walk cycles. Additional species, real equipped stands, arbitrary pack controllers and simulation remain open.

**0.9.2 local candidate.** [USD exchange](HANDOFF/JAVA.md#usd-exchange) covers portable textures, foreground and background, optional animation and MaterialX, Blender reimport and desktop selection replay. The companion shot layer uses one relative payload with content variants. The [skin probe](../benchmarks/check_mob_usd.py) checks pose and equipment trajectories. Per-region streaming, efficient terrain instancers and additional target applications still need work.

**1.0 local baseline.** [Windows reference cuts](HANDOFF/JAVA.md#java-qualification) compare three full export and reopen passes per case and report the remaining Java fidelity gaps. Four closed 26.3 saves also cover the [creature sample](HANDOFF/JAVA.md#saved-creatures). Resource tests used a 26.4 client. A genuine 26.4 save is still required for that qualification.

## Recette 0.7.1

[Résultats et limites](export-071.md).

1. **Mesurer avant de modifier.** Partir de la [recette de reprise](HANDOFF/README.md). Fixer le témoin 512² en vue entière et le témoin 1 024² à 64 secteurs. Relever au moins trois passages par mode avec la même vue. Séparer lecture Rust, construction Blender, sauvegarde, premier dessin et navigation.
2. **Tester les seuils.** Comparer les modèles seuls, les faces répétées et les maillages directs par famille de blocs. Évaluer le coût du nœud de réalisation, les appels de dessin et la mémoire rendue après masquage. Garder la version actuelle tant qu’un gain reproductible à géométrie identique n’est pas établi.
3. **Afficher une estimation honnête.** Présenter les hypothèses, les limites et l’incertitude avant export. Proposer le premier plan quand le coût estimé devient élevé. Ne retirer aucun secteur et ne changer ni hauteur ni qualité sans choix explicite.
4. **Livrer avec la preuve.** Conserver les mesures même en cas d’arrêt. Un changement de réglage par défaut exige des contrôles de surface, de ressources, de mémoire et de fluidité. Publier séparément l’écart à MiEx et le gain par rapport à Animatic Studio 0.7.0.

## Suivi des fonctions Java

La liste a été ouverte en 0.6.8 sur la référence MiEx `631e9fc2fde8c749bf59d4c3495492e62a83ef6c`. Une case ouverte peut contenir un premier sous-ensemble livré. La matrice précise ce qui a été vérifié.

### Un fichier Blender à pleine résolution

- [x] J01. Réduire les démarrages de Blender, les fichiers temporaires et les copies entre secteurs. Vérifier la réouverture sans les fichiers de travail.
- [x] J02. Calculer en Rust les faces visibles aux frontières de chunks et de secteurs. Conserver les coupes, les faces transparentes et les voisins dont la forme reste inconnue.
- [x] J03. Fusionner les faces texturées coplanaires compatibles. Interdire tout étirement, changement de sens UV, perte de teinte, mélange de matériaux ou fusion de surfaces superposées.
- [x] J04. Partager la géométrie des modèles répétés par instances. Respecter les variantes pondérées, l’orientation et la possibilité de manipuler les objets demandés individuellement.
- [x] J05. Borner le pic mémoire et transférer les maillages par lots compacts. Conserver l’origine XYZ, les collections, les images intégrées et les alertes.
- [x] J06. Comparer la grande zone Java de 512 × 512 blocs à MiEx, en hauteur complète. Relever temps, pic mémoire, taille, ouverture, fluidité, géométrie et écarts de rendu.
- [ ] J07. Ajouter progression, annulation sûre, reprise après interruption, estimation du coût et choix du parallélisme en fonction du budget mémoire.

#### État en [0.7.1](export-071.md)

- **J07 et J29.** Le journal gx2 restitue la géométrie Rust des secteurs terminés après validation. La lecture Anvil choisit 1, 2, 4 ou 8 travailleurs selon la RAM Windows et le processeur. Tester la saturation du disque, les mutations de packs et la pression mémoire sur une autre machine. Le temps de relecture de grille et la reconstruction des objets Blender restent à réduire.
- **J35.** Sur 1 536 × 1 024, l’exploration rapprochée atteint 18,51 images/s avec masquage temporaire hors champ, contre 9,07 dans le même cadre entier et 12,11 en panorama. Le regroupement des petits rectangles conserve leurs UV. Le 1 024² atteint 19,26 images/s à 5,44 Gio de pic RAM. Continuer à cibler 21,15 en gardant la réduction de RAM. Profiler les pauses de grand déplacement et la mémoire GPU partagée.
- **J20, J28 et J35.** Partitionnement spatial optionnel inspiré de MiEx, jusqu’à quatre lots par secteur. Les deux cadrages Cycles CPU sur 256² donnent des résultats contrastés. Étendre le test à de grands rendus sans charge concurrente avant de recommander l’option. Rivage adds an optional texture timeline. The default still uses the first frame.
- **J13 et J14.** Lots de régions indépendantes, JSON local et ajout d’une région MiEx à la fois. Fichiers distincts, chevauchements conservés. Une scène unique à régions ordonnées avec exclusions croisées et cellules désactivées reste à faire.
- **J18 et J23.** Les 159 faces de substitution des pots décorés ont disparu sur les six régions. Vérifier visuellement les motifs et le col contre le client. Étendre le décodage ciblé à d’autres entités de blocs. Comparer les filtres de grottes sans les activer dans un banc à qualité constante.

#### État en [0.7.0](export-070.md)

- J05 et J07. Lecture ordonnée sur un à quatre fils, palettes locales, progression par secteur et annulation avant publication. La reprise du flux compact, l’estimation avant lancement et l’adaptation à la RAM disponible restent à faire.
- J35. Les faces répétées complètent les prototypes par bloc. Deux densités et le maillage direct sont sélectionnables. Contrôle de surface sur 512², carte entière exportée sur 1 024². Le coût de l’évaluation Blender reste élevé quand tous les secteurs sont visibles. Les groupes de 8 × 8 secteurs sont activables indépendamment. Il reste à mesurer la mémoire GPU.
- Modèles spéciaux. Pose assise de la statue de golem en cuivre, avec choix de la texture selon l’oxydation. Contrôler le rendu et compléter les autres poses.

#### Portée des cases cochées en 0.6.9

[Mesures et procédures Windows](export-069.md) pour le client 26.3 et le pack d’herbes. J02 couvre les voisins opaques complets et les fluides unitaires du moteur actuel. Les formes partielles, les coupes d’un réseau de cavités et les cas de packs restants relèvent de J17, J22 et J23. J03 et J04 portent sur la conservation des surfaces Animatic Studio et les modèles statiques. La fusion seule et la fusion avec instances sont sélectionnables. J05 borne les données de travail Rust sans garantir un plafond global de mémoire de Blender. J06 mesure la grande sélection et relève les différences de rendu connues. La comparaison visuelle à qualité égale est encore ouverte.

- [ ] J34. Construire une scène de référence commune pour les rendus MiEx et Animatic Studio. Comparer les coupes de secteurs, les surfaces derrière les vitres, les feuillages de packs, l’eau et les modèles complexes, puis les temps en cache froid et chaud, avec un seul banc actif.
- [ ] J35. Tester les instances par famille et densité en fonction du coût mémoire et du temps de dessin, avec la même géométrie finale. Conserver un choix manuel et documenter les écarts par machine.

## Monde, carte et sélection

- [ ] J08. Bibliothèque multi-lanceurs, dossiers supplémentaires, versions Anvil anciennes, conversions d’identifiants et diagnostics des versions de données.
- [ ] J09. Dimensions personnalisées, hauteurs non standard, coordonnées négatives, navigation vers joueurs et points d’intérêt.
- [ ] J10. Carte avec couleurs des vrais modèles, teintes lissées par biome, eau et fond des rivières, ombrage sans coutures, aperçu sous plafond à hauteur choisie.
- [ ] J11. Priorité aux tuiles visibles, interruption des requêtes obsolètes, pause et reprise, invalidation après changement de packs ou de monde.
- [ ] J12. Poignées de sélection au bloc, alignement facultatif aux chunks, origine automatique centrée et altitude du sol.
- [ ] J13. Régions multiples nommées, activation et ordre, exclusions croisées, régions à paramètres distincts, grille des cellules désactivées et premier plan.
- [ ] J14. Préréglages complets, pile de packs par identifiant, lecture des paramètres d’un export et réouverture contrôlée de la sélection.

## Packs, apparence et fidélité

- [ ] J15. Installation et maintenance des ressources client, extraction de mods, tags, filtres et overlays de packs, conflits et invalidation des caches.
- [ ] J16. Modèles Java composites, parents et variantes, rotations UV verrouillées, géométrie OBJ de packs et connexions OptiFine CTM.
- [ ] J17. Liquides à hauteur variable, surfaces inclinées, écoulement, blocs immergés et transitions entre chunks.
- [ ] J18. Coffres doubles, variantes et têtes, lits, panneaux avec texte, bannières composites, pots, cartes, livres, cloches et autres modèles spéciaux pilotés par NBT.
- [ ] J19. Couleurs par sommet et teintes des biomes en 3D, tables de couleurs personnalisées, rayon de mélange, décalages déterministes des plantes.
- [ ] J20. Atlas avec marges, répétitions et exclusions, animation des textures, temps des images, interpolation et déphasage.
- [ ] J21. Matériaux PBR, génération de cartes auxiliaires, alpha, émission, gamut, gamma, transparence, double face et prévention des scintillements.

## Paramètres avancés et export

- [ ] J22. Groupes de blocs configurables par tags, exceptions par matériau, occlusion détaillée des formes partielles, feuilles et verre, traitement explicite des bords.
- [ ] J23. Recherche de grottes paramétrable en rayon, énergie et coûts, remplissage et masquage combinables, continuité entre secteurs.
- [ ] J24. Optimisation des groupes pour le lancer de rayons, seuils premier et arrière-plan, sous-ensembles et regroupement par matériau.
- [ ] J25. LOD explicite, centre et emprises, priorité par bloc, échelle UV et verticale, affichage léger indépendant du rendu final.
- [ ] J26. Éclairage du monde et des blocs, lumière additive, occlusion ambiante, subdivision des angles et UV de coin.
- [ ] J27. Échelle des blocs, conventions d’axe, précision des grands repères, indexation des normales, couleurs et UV, métadonnées et noms.
- [ ] J28. Export USD hiérarchique, références, payloads, variantes et instanciers, MaterialX, paramètres de reprise, validation dans les logiciels cibles.
- [ ] J29. Interface de commande structurée, rapports par phase, inspection bloc/biome/modèle, profils de mémoire et répertoire de travail configurable.

## Entités et animation

- [ ] J30. Entités sauvegardées et filtres de types, cadres, tableaux, porte-armures, displays, objets équipés, composants et NBT.
- [ ] J31. Squelettes, poses, mouvements, génération et simulation déterministes, séparation des listes d’export et de simulation.
- [ ] J32. Animation de blocs, cadence et plage d’images, instanciation déphasée et autorisations de packs.
- [ ] J33. Modificateurs de modèles et de couleurs, expressions, bruit, repères, localisation, glyphes et textures générées.

## Codex, scene memory and Welt

**1.1 development status.** [The installed build and reproduction commands](HANDOFF/1.1-1.3.md#studio-11) cover J36–J39 locally. Two stdio sessions and a native project window can share a draft. The compact immediate-mode UI uses squared controls, blue selection highlights and adjustable side panels. The [Welt bridge](../integrations/welt/README.md) implements the manual J40 route. Keep its external editor trial open until adjoining tiles and seam appearance are compared. No global connector configuration is required for Java exports.

**Workflow.** Open a series project in Animatic Studio, connect Codex over a local Model Context Protocol (MCP) server and ask it to find a filming location. In a later conversation, ask for the next stretch of the same river east of the previous shot. Both the desktop map and Codex should show the previous footprint, candidate extensions, their overlap and estimated cost. Export the chosen area to a new Blender file with the same coordinate system and resources.

### First milestone · scout and export from existing Java worlds

- [x] **J36. Local map access for Codex.** Expose approved worlds, dimensions, coverage, bounded map images and terrain queries through a Rust MCP server over stdio. Start read-only. Use [Tools::world_info](../native/src/backend.rs) and the [selected dimension's region directory](../native/src/studio/jobs.rs) with [Atlas::tile and Atlas::preview](../src/terrain/atlas.rs). The Tools methods map_tile and preview are test-only. Share the [map raster](../native/src/map.rs), coordinate conversions and colour rules with the desktop. Return coordinates and scale with each image. Show proposed selections and, once J37 exists, previous footprints on the map. Treat names, signs and pack text as data. Limit access to registered IDs and configured roots.
- [x] **J37. Persistent filming locations.** Save a versioned local project record shared by the UI and connector. Link series, episode, scene, shot and named location to a stable world ID, source revision, dimension, inclusive X/Z chunk bounds, Y crop, origin, scale, ordered pack IDs, export settings, thumbnail and output revision. Keep a history of successful exports and a separate draft selection. Restore the location in a fresh Codex session without relying on chat memory. Flag changed worlds or packs before reuse. Keep private paths and world data local.
- [x] **J38. Adjacent selections and continuity.** Search by terrain, biome, altitude, water and distance from a saved location. Offer cardinal extensions with an explicit overlap in chunks, or reuse the same area. Rank candidates using map evidence and show missing chunks. Preserve the parent origin and the [Minecraft to Blender transform](../studio/blender_compact.py). Distinguish intentional overlap for camera coverage from geometry to include once in a combined scene. Test negative coordinates, a river crossing a seam and a missing neighbour. Never switch worlds to fill a gap silently.
- [x] **J39. Controlled Blender export.** Share the [region planner](../native/src/studio/regions.rs), [cost estimate](../native/src/estimate.rs) and compact job runner between Rust UI and MCP. Extract the UI-bound operations into a common service. Return a preview and a plan ID tied to the exact world revision, selection, resources and settings. On an export request, revalidate that plan, report progress, support cancellation and safe resume, and return a versioned `.blend` and manifest. Retry the same job without creating a duplicate. Advance the last exported shot only after the file is validated. Reject stale plans, arbitrary commands and writes outside the project output root. Never overwrite an earlier take.

**Acceptance example.** Start with a synthetic shot spanning chunks X −8…−1 and Z 0…7. Restart both clients. An east extension of equal size must select X 0…7, or X −1…6 with one chunk of overlap. Both clients must agree on the source, bounds and footprint. A shared landmark must retain its Blender position. Cancel the second export, verify the first remains the reference, then resume and reopen both files. A different series using the same shot name must have independent history.

### Second milestone · one workspace for terrain creation and export

- [ ] **J40. Optional Welt / WorldPainter integration.** Keep Animatic Studio as the Rust project browser and export UI. Associate a trusted Welt project with a location. Let users open its terrain editor, publish a selected area into a fresh staging directory, inspect it on the Animatic Studio map and export it through J39. Keep the editable `.world`, generated Java snapshot and Blender takes separate. Surface changes as new terrain revisions. Existing saves must remain usable without Welt.

**Feasibility review at [Welt a99140d2](https://github.com/Ruralpainter857/Welt/tree/a99140d2e8fd49fdbcebb7801407c98768e71d88).** Welt retains a [Java 17 Swing editor and optional Rust libraries](https://github.com/Ruralpainter857/Welt/blob/a99140d2e8fd49fdbcebb7801407c98768e71d88/BUILDING.md). Its [command-line export](https://github.com/Ruralpainter857/Welt/blob/a99140d2e8fd49fdbcebb7801407c98768e71d88/WorldPainter/WPCore/src/main/java/org/pepsoft/worldpainter/tools/Export.java#L64-L65) requests the whole world. Use that path only on a small trusted fixture. A selective adapter must pass [WorldExportSettings](https://github.com/Ruralpainter857/Welt/blob/a99140d2e8fd49fdbcebb7801407c98768e71d88/WorldPainter/WPCore/src/main/java/org/pepsoft/worldpainter/exporting/WorldExportSettings.java) with exactly one dimension and an explicit tile set. Keep the adapter separate from the MCP server. Review [Welt licensing](https://github.com/Ruralpainter857/Welt/blob/a99140d2e8fd49fdbcebb7801407c98768e71d88/LICENSE) before reusing or bundling code.

**First integration test.** A [Welt tile](https://github.com/Ruralpainter857/Welt/blob/a99140d2e8fd49fdbcebb7801407c98768e71d88/WorldPainter/WPCore/src/main/java/org/pepsoft/worldpainter/Constants.java#L33) covers 128 × 128 blocks, equal to one aligned 8 × 8 chunk sector. Export two neighbouring tiles straddling zero, including any required generation margin. Wait for successful completion, verify the Java data version and [Anvil layout](../src/world.rs), then crop to the requested bounds. Compare heights, water, biomes, trees and the shared edge with a joint export. Test cancellation, an occupied destination and a missing tile. Never publish an incomplete snapshot. Use these results as the comparison baseline for [integrated Welt editing](SPRINTS/2.0/WELT-IN-CARTE.md).

## Local production studio

**Confirmed long-term experience.** Codex hosts the conversation on one display. The native Rust studio on the other shows the work and lets the director edit it at any time. The director owns the script, staging, framing and storyboard. The local MCP connection is scoped to studio operations. It needs no screen capture, pointer control, keyboard input or desktop automation. Blender and ArtCraft should run behind the studio for routine work, with direct access to the editable source for learning or manual adjustments. The eventual product name, architecture and release schedule remain open. The storyboard design is approved. [Rivage recovery](#start-with-a-reliable-export) remains a regression check. Follow the [current studio order](#current-studio-order).

### Direct a scene on two screens

1. **Scout a place.** Register a closed, pre-generated Java world once. Codex can load that approved source into the active project by ID. Start overhead, then inspect the same area from a distant isometric angle. Preserve the selected footprint and a shared landmark while rotating. Label a surface-only preview and show missing chunks. Inspect actual 3D geometry before trusting occlusion, overhangs or camera clearance.
2. **Prepare the set before dividing the scene into shots.** Mark where the action happens, where actors enter and what must stay visible. Try changing a mountain silhouette or adding trees within a mask. Show the difference in both views. The director can adjust, accept or discard the draft. Keep the original save untouched and retain the accepted set revision across scenes.
3. **Find the cameras on that set.** Place rough cameras and actor markers for the whole scene. Capture framing, aim, projection, field of view or orthographic scale, aspect ratio and world transform. A scouting view can become a shot only when explicitly chosen. Moving around the set leaves saved cameras alone.
4. **Build the storyboard from those cameras.** Use real preview frames as editable cards. Attach action, notes, duration, motion, sound and references. Reorder and play the scene. When a camera changes, refresh the affected card while preserving the director's notes. Estimate the union of shot coverage, movement and lighting margins per set before exporting. Flag uncertain coverage.
5. **Produce and review in the studio.** Prepare the Blender set with its named shot cameras, frame ranges, actors, mobs and animation references. Return previews, renders, audio and cuts to the same scene. Allow the director to open Blender at the current shot, optionally automatically after export. Check for manual edits before the next refresh. Test other export formats independently for camera, rig and material fidelity.

**Proposed interaction.** Share the selected project, scene and revision. Give each viewer a separate inspection camera. “Show me” brings a proposal into the studio. An optional follow mode tracks the agent's viewpoint until the director starts navigating. “Here” refers to the director's current selection or marker, including its revision. An incoming result based on an older selection stays available for comparison and cannot replace a manual change. Distinguish a quick preview from a finished render and show pending work, cancellation and failures in context.

**First interaction test after Rivage.** On an approved save, show a proposed footprint in the open studio from Codex. Manually shift the selection before an older preview finishes. Ask Codex to read the new bounds. The user selection must win, the older result must be labelled, and no desktop input or source writes may occur. Next, reproduce this exchange in isometric view and pin two candidate cameras before trying a full production. This needs neither a terrain editor nor a finished animation engine.

### Studio 1.2 · Plateau

The [native project library, interactive terrain and camera workflow](utilisation.md#project-library-and-3d-stage) now run in the Windows development build. Keep the compact ImGui-style controls across the library, map, stage and camera tools. The desktop uses egui and wgpu. The stage opens the selected Java blocks in 3D, displays a separate movable monitor and stores named, lockable camera revisions. A new Blender copy carries cameras from the scene. See the [local checks](HANDOFF/1.1-1.3.md#studio-12--plateau).

### Studio 1.3 · Storyboard

The Windows development build now shares one 24 fps sequence between **Planche**, **Animatique** and the 3D camera monitor. See the [editing guide](utilisation.md#storyboard-and-animatic) and [verification notes](HANDOFF/1.1-1.3.md#studio-13--storyboard). Shot cameras are revision snapshots. Refresh a shot explicitly after reframing. A cue can follow its shot or stay pinned to an absolute frame. Preview renders can replace camera images while preserving the edit.

### Studio 1.4 · Scene

The [set and actor inspector](utilisation.md#sets-and-actors) adds a scene layer to the same 24 fps edit. The two live views share animated geometry. Each storyboard thumbnail and cut preview samples its own frame. Imported rendered previews continue to take precedence in the player. Directors can key translation, yaw, bone offsets and clips, inspect pivots, attach props, publish a location set revision and load it into another scene.

[Studio 1.4.1 · Atelier](HANDOFF/1.4.md#studio-141--atelier) adds client and pack textures, Java skins, a versioned Blockbench shelf, numeric animation curves, a surface brush and a Blender continuity copy with a hidden candidate. The map and stage share an adjustable bar and palette. Open areas include full block-state geometry in the preview, arbitrary material graphs and controllers, independent output framing, per-control pins, camera and timeline operations over MCP and automatic source relocation.

### Cut and review

The first review package pairs a video EDL with a shot manifest at 24 fps. The [FilmCraft check](../benchmarks/check_review.py) reopens a separate still project, verifies each cut and detects later edits against saved file hashes. Moving media and edit ownership belong to optional track I.

### Visual direction

**Advanced tool windows.** The director also cited KSA's developer windows. The working reference is Kitten Space Agency and the [Dear ImGui and ImPlot bindings in BRUTAL](https://github.com/ahwootech/BRUTAL#readme). Apply this reference to on-demand tools. Try a compact, movable camera inspector with aligned numeric fields, drag adjustment, direct entry and collapsible groups. Keep the shot visible during edits. Hide diagnostic plots until requested. Evaluate the interaction in the existing Rust UI before considering dependencies.

**Director's clarification.** The previous mockups establish the workflow only. Their styling is not approved. Use the [Typewriter documentation](https://docs.typewritermc.com/docs/home) as a reference for hierarchy and the [editor layout](https://docs.typewritermc.com/docs/getting-started/layout) for navigation, selection and contextual editing. Keep the native Rust direction and Cascadia Code. Palette, iconography and spacing remain open.

**Exploration.** In the [second animatic study](architecture/storyboard/Animatique-study.png), a collapsible scene tree and a contextual inspector flank the footage. The default review view shows a shot strip. Selecting a cut should reveal the precise timing controls and optional audio tracks. Avoid repeated framed panels, permanent shortcut legends and decorative status badges. Review the interface with a long sequence and collapsed panels before adopting a style.

### Project home and progressive controls

**Confirmed direction.** Open on a visual project library inspired by the FilmCraft and Photoshop start screens. Recognisable rectangular thumbnails lead straight to each project. Keep the studio quiet and immersive by default. Detailed controls belong behind a contextual “Avancé” disclosure, with room to customise the workspace.

**Proposed home.** Show recent, pinned and all known projects, search, open and create. Read cached thumbnails and lightweight metadata without loading the worlds. “Reprendre” restores the last workspace and selection. On the stage, restore the scene, free viewpoint, monitored camera, playhead and loop, paused. Offer a way to locate missing sources. Keep episodes and shots inside their project.

**Proposed customisation.** Let the director pin individual controls such as camera aperture into the compact inspector. Collapsing advanced settings keeps their values and indicates non-default overrides. Store panel layout and pins as local preferences, separate from project data. Resetting the workspace or sharing a project must leave creative settings intact. Test this by reopening a shot on a second profile with a different layout and checking the same framing and aperture.

### Live stage and camera monitor

**Confirmed rendering target.** The native 3D view serves an animatic. Use the registered Java textures and state-specific geometry. Assess visibility, orientation, occlusion, pivots and contact against the same camera. Label any approximation that can change staging. Prioritise camera framing, actor placement, silhouettes, sight lines, contact and exact cut timing. Blender produces the finished images. Animatic Studio can display those renders alongside the preview. Advanced real-time shading is outside the target.

**Director's preference.** Walk or fly through the set while characters keep performing. Place a camera from the current viewpoint and see the frame immediately. Use a restrained near-black desktop interface with Cascadia Code. Keep conversation in Codex. Local Windows use comes first, with possible distribution to friends.

**Layout proposed for discussion.** Give the free view most of the window. Pin a movable shot monitor to it. Keep the scene tree and selected camera settings together on the right, with a compact timeline below. A focus mode hides tools and tracks while retaining playback and the monitor. Keep selection and playhead indicators legible. The accent colour is open. Test the type at multiple Windows display scales. The two static concept views use an illustrative set and invented actors.

**Proposed controls.** Space plays or pauses both views at the same instant. Loop a range while scouting. C creates a new camera from the free view without altering the cut. Double-click the monitor to inspect the shot full size, then return to the exact scouting position. Tab toggles focus mode. Editing a saved camera and adding a shot to the storyboard are separate actions. Keep a locked shot unchanged during navigation, including when a new candidate arrives via MCP.

**Later feasibility test.** Evaluate one short performance once per scene time and draw it from two viewpoints. Check poses on pause, seek and loop, compare framing with a Blender reference and measure frame times and memory with one and two views. Start from the current native eframe UI. Compare rendering backends before committing to a change. Keep preview quality explicit. Evaluate a portable Windows package separately from project sharing, with MCP off by default and the [Cascadia Code license and copyright](https://github.com/microsoft/cascadia-code/blob/main/LICENSE) included if bundled. These are proposals beyond the read-only scouting test.

### Start with a reliable export

**0.7.2 development · recovery.** The [compact worker](../tests/cli/compact_recovery.rs) handles forced stops and broken pipes. The [native recovery test](../native/src/compact.rs) now checks an in-place pack edit, a missing chunk on a private copy, a shifted origin and disabled fusion. Each produced zero reused sectors. Restoring the original inputs allowed reuse and the reopened scene matched a clean export. The [footer test](../native/src/studio/ui/recovery_test.rs) exercises cancellation with pointer events. Injected storage failures cover the journal marker, mesh payload, footer and [final publication](../studio/tests/test_compact_recovery.py). Director validation, real volume pressure and full-detail navigation remain open. See the [current handoff](HANDOFF/RIVAGE.md#rivage-recovery).

Keep the Java milestones above. Prioritise recovery, selection, fidelity and repeatable costs before widening the product. Demonstrate a closed save → selection → estimate → interrupted export → verified resumed scene on Windows and Blender 5.3.1. Change a pack, origin or source between attempts and reject stale reuse. Compare the reopened result with a clean export, including a shoreline, foliage and a sector seam. Keep the MiEx gaps visible in the [parity matrix](parite-miex.md). Qualify a newer Java save and matching client separately from the 26.3 benchmark.

| Experiment | Why try it | Evidence required |
|---|---|---|
| Predict the next camera positions and prefetch within a byte budget | [Navigation](../studio/blender_navigation.py) currently anticipates rotation and narrows the arc after jumps. A known camera path can prioritise actual upcoming sectors. | Replay the four stops and a continuous travel in both directions. Count missing visible objects during motion, stalls and peak dedicated and shared GPU memory. Preserve visible geometry before speculative work. |
| Choose meshes, bundles or instances by family and sector | [Bundles](../src/blocks/compact/bundles.rs) favour saved points. [Geometry Nodes](../studio/blender_compact.py) still realise visible instances. The panorama exposes this cost even with perfect prediction. | Time evaluation and drawing separately. Vary one family at a time. Check repeated UVs, corner colours, normals, alpha and light on the same cameras. Keep authored visibility and full render detail. |
| Reuse unchanged sectors between adjacent takes | The [recovery journal](../src/blocks/compact/checkpoint.rs) identifies a whole request and grid. A second selection is a different request. | Compare against a clean export. Include all contributing neighbours, palette, resource order, transforms and settings in reuse decisions. Fall back to recomputation for uncertain dependencies. Test a changed tree on the edge. |
| Calibrate the [estimator](../native/src/estimate.rs) with bounded terrain samples | Equal chunk counts can hide very different geometry and material costs. | Show ranges and record prediction errors on unseen coasts, forests and builds. Separate file size, export time, first view, full view and render memory. Warn when the sample is unrepresentative. |

Use the [Rivage protocol and raw data](export-071.md) for paired, alternating runs at 512², 1,024² and 1,536 × 1,024. Record cold and warm runs, failed loads, median FPS, p95 frame time, peak RAM and GPU memory. Compare at equal coverage, camera, appearance and resolution. Report stalls separately. Count an explicit lightweight preview separately from full detail. The two 512² measurements per file are repeats in initial mode.

### One project across tools

Use stable IDs for universe, production, season, episode, scene and shot. A standalone photo or short can start from a location without an episode. Let a scene refer to multiple locations and a location appear in multiple productions. Separate a location's identity from its terrain revision, the state of the set at a story event, and each camera take. A pinned reference, last successful export and draft are distinct. Resolve “last time” against the referenced shot, show its pinned take and flag ambiguity if there is no clear match.

**Proposed ownership.** A shared Rust library handles selection, estimates, project records and jobs outside the UI. Prioritise the open desktop workflow. Scouting with the window closed can follow later. Use a single local writer per project with revision checks for changes, including from the desktop. Keep an agent proposal separate from an unsaved user selection. Reject stale writes after manual edits. Keep the original save read-only. Bind writes to an approved operation and destination. Expose status and cancellation by job ID. Never accept arbitrary shell commands, Python or unrestricted paths over MCP. Keep direct Java export usable without a production project or an AI service.

**Scouting.** Rank potential beaches, mountains, forests and waterways using height, slope, biome, water and distance. Show evidence, resolution and missing data. Trace connected water and confirm at higher detail before describing a river bend. Require structure evidence or a human marker for a village. Save camera direction, horizon and landmarks alongside the footprint. A new search can ask whether a ridge hides an entrance from the selected camera.

### Terrain options recorded for J40

| Option | Useful scope | Main trade-off |
|---|---|---|
| Separate Welt editor, Java snapshots | First test for world creation, sculpting, water, biomes, vegetation and structures | Additional export time and storage. Confirm seam behaviour and the actual Java data version. |
| Native controls with an external Welt worker | Repeat selected operations from the Rust map, sharing masks and previews | Requires a versioned adapter, error handling, cancellation and ownership of undo. |
| Link selected Welt Rust libraries | Evaluate a specific height, brush or raster kernel against a fixture | Packed buffers, Java ordering and GPL obligations. The libraries do not provide the whole editor. |
| Implement selected operations in stable Rust | Non-destructive layers for paths, banks, clearings, protected areas and structure placement | Need deterministic replay, undo, boundaries and before/after inspection. Start with set dressing on a copy. |
| Embed Swing or replace the full editor | Consider only if measured editing friction justifies the scope | Two UI lifecycles or a long reimplementation of tools, themes, import and export. |

At [the reviewed Welt revision](https://github.com/Ruralpainter857/Welt/tree/a99140d2e8fd49fdbcebb7801407c98768e71d88), Java owns editable tiles, layers, undo and world export. The seven Rust packages include generation, render and export kernels plus JNI bindings. The 26.1 platform specifies export data version 4786. Test the actual files with target clients. Only accept trusted editable projects because WorldIO reads serialized Java objects. Treat imports from a save as terrain reconstructions until structures, caves and block entities have been compared. Review [GPLv3](https://choosealicense.com/licenses/gpl-3.0/) before linking or distributing components.

### Storyboard and animatic workspace

**Studio 1.3 development · design references.** [Planche mockup](architecture/storyboard/Storyboard.png) · [Animatique mockup](architecture/storyboard/Animatique.png). Use two views of one sequence inside Storyboard. Switching between “Planche” and “Animatique” keeps the selected shot and playhead. Share shot IDs, camera links, durations and notes. Keep the detailed finishing tools in Montage.

- **Planche.** Reorder thumbnails with a short action line, framing and duration. Select a shot to edit its camera link, staging notes, movement arrows and temporary sound cues. Annotations stay out of playback. Jump to the camera on the stage and refresh the thumbnail without losing notes.
- **Animatique.** Show the current frame above a strip sized by shot duration, with optional voice, effects and ambience tracks. Selecting a cut opens “Raccord” with the outgoing and incoming frames. Loop across the cut and roll it by one or five frames while preserving the pair's total duration. Respect available source handles and keep locked sound cues at their timeline positions.

**Acceptance scenario.** The static bridge mockups show six shots over 18 seconds at 24 fps. Cut from the travelling shot to the foot insert at 00:00:07:00. The outgoing frame is 00:00:06:23. Move the cut one frame earlier with the creak locked. The sound should now follow the cut by one frame, and the remaining sequence should stay in place. These example shots are independent of any production script.

**Implementation sequence and local checks.** The visual and listening trial on the director's workstation remains open.

1. [x] Save and reopen a sequence with stable shot IDs, linked camera revisions, durations in frames, notes and cached stills. Reordering two shots preserves their attachments.
2. [x] Implement Planche and a stage round trip. A camera refresh only changes the selected shot's snapshot and derived preview. Verify the feel of reframing by hand.
3. [x] Play the same sequence in Animatique. Keep the playhead across workspace changes. Support held shots, movement between two compatible camera views and local Blender PNG previews.
4. [x] Implement the two-frame cut inspector, loop, locked audio and review markers. The six-shot Vallée fixture exercises the bridge timing, one-frame roll, undo and reopening. The Windows scratch player uses one voice. Check audible latency separately.
5. [x] Expose project-scoped reads and draft revisions through MCP. This existing endpoint covers the project draft only. Storyboard revisions are checked independently on local save.

### From storyboard to delivery

These are milestone goals. See the [Studio 1.4.1 verification notes](HANDOFF/1.4.md#studio-141--atelier) for the delivered scope. The first short production test can run on an existing save independently of J40.

1. **Storyboard and animatic.** Follow the [scene-first workflow](#direct-a-scene-on-two-screens). Start with a held frame and duration per shot. Add key poses or a motion preview where timing depends on movement. Play the entire cut with temporary audio, including shots still represented by one image. Keep the same shot IDs, notes and timing when refreshing previews or substituting Blender frames. Read an existing studio timeline where compatible. Preview landscape and portrait independently.
2. **Editable set and cast · Studio 1.4.1 development.** Link versioned terrain collections into one working Blender set per location. Keep manual cameras, lighting, actors and props separate. A new export updates a candidate terrain collection only. Reuse Blockbench models, rigs and clips by version. Verify pivots, scale, contact frames and attachments after reopening. [VoxelVision](https://www.voxel-vision.com/) could supply schematic assets from Blender models after compatibility and usage checks.
3. **Optional delivery.** Approve the animatic in Animatic Studio with shot durations, trims, markers and audio cues. Hand off a versioned cut to FilmCraft and keep one active owner of the detailed edit. Detect manual changes before relinking. Keep SoundCraft stems and EffectCraft passes aligned by frame. Use a verified local CLI or MCP per tool. Preserve native projects and external dependencies. Review the full animatic, then each scene with its neighbours.
4. **Outputs.** Produce a film, a separately framed short, a standalone still or a layered PhotoCraft thumbnail. Track the source take, camera, language, image range and mix. Identify affected outputs before regenerating anything. Never publish automatically.

**First end-to-end proposal.** Use two shots on one river bend, one actor and a single contact sound. Play both shots as timed stills, then preview movement around the contact. Compare the last frame before the cut and the first frame after it with Blender. Check framing, occlusion, actor pose and the sound cue against the same frame numbers. Flag missing geometry or unsupported poses before approving the shot. Reopen the project in a fresh conversation, extend the bank east, preview the cut and prepare a still. Move only the portrait camera. The landscape, sound, original terrain and manual edit must survive. Then change the contact timing and identify which audio cues and cuts need review. Measure time to first playable preview and time from feedback to corrected playback alongside Blender FPS.

## Règles de validation

Une case cochée précise le périmètre prouvé. Les limites s’inscrivent à côté du résultat. Pour chaque lot, vérifier une petite scène lisible, une zone à coordonnées négatives, les variantes de packs pertinentes et le chemin réellement disponible dans l’application. Tout mode qui réduit la qualité doit rester explicite et désactivé au départ. Preserve worlds, project files and exports. Keep the three builds described in the current retention policy. Record historical measurements independently.
