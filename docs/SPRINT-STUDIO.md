# Geonexis studio sprint • Direct a Minecraft animatic across tools

**Director decision • 20 December 2026.** Codex carries the conversation. Geonexis is the director's continuous, visual workspace and the project record connecting the creative tools. Blockbench owns model authoring. Blender owns the production scene and final render. An animatic can be approved in Geonexis before anyone opens a finishing application.

[Roadmap and priority](feuille-de-route-java.md#current-studio-order) · [Current evidence](HANDOFF.md#studio-151--plateau) · [Resume prompt](RESTART-STUDIO.md) · [Controls](utilisation.md#project-library-and-3d-stage)

## Outcome and boundaries

A director should be able to say “Go back to the river, show me the reverse angle, have the fox cross behind the post, keep the line at seven seconds, and open the matching shot in Blender.” Codex identifies the project and revision. Geonexis shows the proposed action on the actual terrain. The director can change it with the mouse, accept, undo, or compare versions. A new conversation recovers that state from the project. The render operator gets the same positions, framing, performances and frame numbers.

The milestone is an **editable, playable, visually trustworthy animatic**. The test is whether the director can decide if a shot works. Faithful Java silhouettes, occlusion, lens and gesture timing come before advanced lighting. A wrong stair, mirrored sleeve or misplaced hand changes a decision. A missing cinematic reflection can wait. A fast labelled simplification may help scouting. It must never silently become the approved reference.

### Ownership

| Authoritative workspace | Owns | Geonexis keeps |
|---|---|---|
| Director and Codex | Intent, proposals, decisions and interpretation of “here” | Explicit references to the accepted scene, selected object and revision, with reviewable proposals |
| Geonexis | Library, map, set overrides, blocking, cameras, pose timing, storyboard, animatic, review and transfer status | Editable native records and immutable accepted versions |
| Minecraft Java and selected packs | Closed source terrain, block states, resources and saved entities | Registered source IDs and fingerprints. Treat original worlds as read-only |
| Blockbench | Editable model, UV layout, textures, groups, pivots, rig and authored clips | Source reference, imported versions, supported subset and per-instance overrides |
| Blender | Production collections, detailed animation, lights, materials, simulation, rendering and manual edits | Shot correspondence, verified take, candidate, render previews and comparison notes |
| Welt / WorldPainter, if adopted | Large-scale authored terrain and generation layers | Trusted local association, published Java snapshots and exact crop |
| SoundCraft and EffectCraft, when available | Edited sound, stems and effects | Timed references and temporary review media |
| FilmCraft and PhotoCraft, when requested | Final edit, delivery, grading, mix or thumbnail composition | Optional handoff, receipts, output dependencies and preview links |

Keep the direct Java exporter usable independently. Preserve the existing review export. Do not spend the next milestone on a multitrack NLE, grade, effects suite, render farm, general mesh editor or built-in chat. No account, external service, or MCP connection should be required to inspect a local scene.

## What is actually in place

This is a baseline for planning. Recheck the [handoff](HANDOFF.md) and live call sites before changing any claim.

| Area | Present evidence | Gap that changes the next decision |
|---|---|---|
| Project home | Stable IDs, explicit legacy opt-in, copy detection, archive, diagnostics and native duplicates | Check offline and moved cards in two interactive windows, including mixed DPI |
| Scouting | Surface map, isometric preview, saved locations, adjacent proposals, aligned origins, revision checks and bounded export | Surface interpretation can hide caves. No general test that every shot stays inside a useful set |
| Native stage | Free view, movable monitor, camera snapshots, guides, perspective and orthographic framing | The material classifier still has six broad shapes. A texture name alone cannot encode a rotated stair or connected fence |
| Performance | Three built-in actor choices, six built-in clips, nine Java skin options, articulated bones, attachments, imported numeric curves | The Blender exporter covers more creature cases than the native cast. There is no general contact or collision solver |
| Board and player | Six-shot 432-frame Vallée fixture at 24 fps. Reorder, trim, loop, compare a cut, PNG preview and cue locks | Actor keys are absolute. Reordering cards can change the action visible in the shot. One scratch player cannot establish an overlapping mix |
| Sets | Spatial XZ preview with changed cells and props, stale checks and undo. Temporary actor and take bounds | No shared revision history or vertical collision solver. Old scenes keep their own copies |
| Blender | Checked takes, fresh baked copies, hidden terrain candidate, continuity copy and PNG return | A continuity copy preserves the chosen cast and edit. It does not merge later performance changes. A terrain edit currently exports a separate full preview mesh |
| Connectors | Project-scoped Geonexis stdio server. Blender and FilmCraft connectors were listed in the review environment | A listed tool is not a connected application. A Blockbench MCP and other creative MCPs were not exposed in that inventory. Rediscover on each host |
| Review | Versioned EDL and JSON, six independently copied stills in an offline FilmCraft test | No animated media conform, native FilmCraft round trip or final mix is proven. These are optional delivery work |

### Constraints to preserve until measured

The current library holds up to 96 entries. The selection preview is bounded to 20 × 20 chunks, 12,288 sections and 900,000 quads. The cut is bounded to 160 shots and ten minutes at 24 fps. The scene supports 96 items including 24 actors, 256 keys per item, 2,048 across the scene, 4,096 edited voxels and a 4 MiB cut document. A baked working copy currently allows 4,096 frames and 170,000 sampled joints. Show the difference between playable and transferable ranges before a long scene fails. Check these values against the active reader before changing a limit.

An imported model is presently bounded to 8 MiB, eight embedded PNGs, 2 MiB decoded, 24 bones, 140 elements, 840 faces, 16 animations and 512 keys. The local shelf supports 128 snapshots. Inspect duplicate textures and repeated model data before increasing the caps. Use bounded decoding and do not silently drop unsupported parts.

## Execution rules

Work through the following sections in order. Each section ends in a visible result and a repeatable scenario. Deliver small changes through the existing desktop entry, then expose the same operation through a scoped API when justified. A section can contain multiple sessions. Record checks in the current handoff. A local pass leaves the relevant human trial open. If a third-party application is missing, qualify the native side on a fixture and identify exactly which external step is still open.

Use the existing project formats where possible. New records need a version, bounded inputs, an owner, an older-fixture test, failure handling and a rollback path before any migration. Keep user preferences separate from creative settings. Preserve older projects by testing migrations on copies. No silent upgrades of the only working copy.

## A. Project library and daily interaction

**First increment • 1.4.2.** The thumbnail, text, controls and large resume card share right-click actions. The small card also has a visible **…** entry. Open or locate, pin or unpin, copy path, rename the display label, and remove from the library with confirmation. A label change must not rename a project directory. A removal must never delete files. A hidden built-in demo can be restored. An unrelated refresh cannot resurrect a removed project merely because it was active.

**1.4.6 map polish.** Each pack uses a separate name line and explicit reorder and removal buttons. The overlap report names the winning source. Retain the physical display check.

**1.4.5 map correction.** Raw worlds now expose both docks, F6/F7, a direct export action with a reason when disabled, priority checks and visible accent controls. The direct export stack can return to project bindings in one click. The accent menu stays available while adjusting RGB. Retest the original map on the director’s displays.

**1.4.4 desktop candidate.** Added keyboard card focus, search, F2, F4, reduced-height layout and periodic idle catalogue refresh. Tested the display title, pin and identity through a real directory move, a wrong same-world choice and archive recovery. Simulated 100–200% scale in both palettes. The remaining director check is physical mixed-display operation and taste in layout.

**1.4.3 coverage.** Items 1–5 have desktop paths and targeted checks. The copy operation is restricted to native staging. The installed Terrain run showed 46 changes, applied the replacement and restored the deck and prop textures with Ctrl+Z. Items 6–7 have context menus and explicit layout saving. Exercise the full acceptance scenario below with real keyboard focus, a second display, long labels and scaling. The warning checks visible actor trajectories on XZ. The take comparison rebuilds current terrain inside checked bounds.

**Acceptance scope in order**

1. Finish the shared-set comparison. The first warning shows counts and rechecks the source. Preview what would change and offer cancel, apply and undo. Preserve actors and attached props. Check that the selected set revision still exists.
2. Alert when a new map draft misses all staged actors. Offer “Frame actors”, “Compare verified take” and a reversible return to the last useful bounds. Do not silently restore a different draft. The 1.4.1 Vallée reproduction had a one-chunk draft [155, −57, 155, −57] while the verified take covered [175, −64, 187, −54]. Check a deliberate off-stage entrance to avoid false alarms.
3. Introduce a stable project identity distinct from world, display label and folder. Detect a moved folder, a copied project and two valid projects sharing a world. Ask the user to select when ambiguous. Preserve pin, label, active scene and references on relocation.
4. Add a project details view with missing sources, pack order, last verified take, current scene, dependency health and disk usage. Offer “show in folder”, choose a cover and copy a diagnostic summary without private paths. Make unavailable projects manageable.
5. Define duplicate and archive semantics. A duplicate gets a fresh project identity. List resources that stay linked, references that need rebasing and assets to copy. Preview size. Never duplicate a Java world implicitly. A real disk deletion is a separate product decision and must never be coupled to removing a card.
6. Apply the same interaction model to places, cameras, actors, model versions and shots. Selection precedes a destructive action. Display the target and affected dependants. Preserve keyboard focus while entering text, Escape cancels, undo stays local to the workspace.
7. Refine the ImGui workspace. Keep common controls visible, advanced groups closed, modified values indicated, tooltips short and keyboard equivalents discoverable. Persist panel sizes, custom accent, monitor and optional pinned fields by profile. Test low height, 100/125/150/200% Windows scaling, long labels, light and dark palettes, keyboard-only navigation and a second monitor.

**Pass** • Open two projects on the same world. Rename one, filter by the new name, move its folder, decline a wrong relink, restore the right one and re-open after restart. A second window cannot replace a newer label or remove the wrong card. Confirm a removal, verify the project and world still exist, restore a demo and open a hidden project explicitly.

## B. Shared context and MCP

**1.5.0 actor proposals.** List actors, sample key spans and inspect attachments on a shared stage. Compare proposed root position and yaw on hover before desktop approval. Recheck the selection, playhead, share generation, cut and saved revision. Undo through the cut history. Test an intervening manual edit and a new lease. Shot changes and set changes remain open.

**1.5.1 joint review.** Read the selected skeleton, compare authored local corrections, propose a gesture alone or with a root move and check the monitor. Require the current rig identifier and keep approval on the desktop. Check one undo, withdrawal, duplicate IDs, competing offers and reopen. Repeat on an imported actor with an attached prop.

**1.4.6 frame and cut.** The shared host has six tools. `list_shots` reports ordered frame intervals, source camera IDs, start revisions and cue counts. `preview_frame` returns the last manual stage render, checked against a live share. Test withdrawal separately from stopping the stream. Pending camera comparisons can be captured without changing the saved camera. Pose, shot and set proposals remain open.

**1.4.5 shared reports.** Studio mode adds list_cameras and scene_dependencies to the existing pair. The desktop publishes typed reports only when shared. The resource report includes the clicked cell and inspector label in Inspecter mode. The trusted project modes keep their own permissions. On the final package the app-server observed a manual 55° to 90° lens change by rig revision. Both earlier suggestions became comparison-only. Blender reopened both pack orders with the correct embedded PNG. Continue with a bounded frame preview, compatibility checks and revision-bound pose proposals.

**1.4.4 host connection.** The director explicitly requested the Codex connection. A fresh Windows app-server listed only scene_context and propose_camera in studio mode. It observed frame 184, camera 9 and a playback loop. On the final build two suggested angles reached desktop review. Applying +27 degrees disabled the older −32-degree suggestion. Undo restored 0, reject cleared the second and stop returned not_shared. Keep automatic registration out of the installer. Next exercise the two-proposal scenario in a fresh conversation and extend dependency health with version checks and bounded previews.

**Vertical slice first.** Ask Codex which camera is active, propose a reverse angle, move it manually before the proposal is accepted and verify the older proposal stays available for comparison. No external editor is needed for this slice.

### Current server and proposed operations

The [stdio contract](utilisation.md#local-connector) starts with one trusted project. Its seven default tools are `project_state`, `map`, `location`, `search`, `adjacent`, `plan` and `scene_context`. The `--edit` flag adds `propose`, `draft`, `save_location` and `propose_camera`. The separate `--allow-export` flag adds `export`, `progress` and `cancel`. Two local clients exercised the saved/live distinction, stale requests and deduplication. The desktop owns comparison, acceptance, rejection and undo. At frame 26 the second client observed the desktop preview, accept and undo for camera 9 with the playhead unchanged. Run the full host exercise below. Extended dependency checks and reviewed pose proposals are next. The table describes target capabilities, not additional registered tools.

| Proposed operation | Required result | Write rule |
|---|---|---|
| Read stage context | Project, scene, location, world revision, set revision, cut revision, selected item, head, range, active shot and cameras | Read-only. Clearly distinguish saved state, unsaved live state and unavailable live state |
| List dependencies | Asset versions, packs, missing files, compatible tools, pending results | Registered IDs only. No raw executable names or private paths from project content |
| Preview frame | Low-resolution frame, camera revision, dimensions, frame, provenance, simplifications and warnings | Bounded output. Do not move the director's camera |
| Propose camera, pose, shot or set edit | Proposal ID, before/after, affected items, source revisions, optional preview | Store a pending suggestion separately from accepted state |
| Compare, accept or reject | Explicit delta, current revision, conflict explanation and updated selection | Same owner and validation as UI. Acceptance requires authority over the target |
| Prepare transfer, run and observe | Exact recipe, recipient, local outputs, cost estimate, progress and cancellation | Distinct export permission, current inputs and one job ID per request |
| Register returned asset or preview | Source identity, timing, digest, version, comparison and affected shots | Candidate first. Manual changes survive a refresh |

### Interaction and safety

- Treat “here” as a specific selection and revision. Expose both the director's free view and monitored camera. Keep the agent's inspection camera independent. **Show me** presents a proposal. Optional follow stops at the first user navigation.
- A minimal first implementation should publish a bounded read-only context from the open studio with a session ID and freshness indicator. In a closed studio the server reads the last saved record explicitly. Do not infer unsaved state from a stale file. Decide how to mediate multiple open windows before allowing writes.
- Compare project identity, scope, expected revision and affected object IDs at application time. A stale write returns a conflict with enough information to refresh. Never retry a mutation blind. Undo one accepted proposal as a single operation. Preserve director edits on disconnect.
- Provide a small connection drawer with local session name, project, granted operations, last activity, job and disconnect status. The green dot reports an initialized connection. The declared client name is not proof of identity.
- Use Codex as the first cross-tool orchestrator. Let Geonexis expose registered records and narrow jobs. Call each application's own verified MCP or CLI through the host. A native multi-server client inside Geonexis is an open architecture question. Avoid a general command relay, unrestricted file reads, script execution from models, automatic network listeners or desktop input.
- Tool discovery distinguishes absent, installed, reachable, compatible and verified on this project. Record the observed executable or protocol version, local scope, last successful check and fallback route. A missing connector must not prevent ordinary file exchange.
- For every operation test malformed payloads, stale revisions, cross-project IDs, removal while pending, duplicate requests, path traversal, links outside the project, interrupted writes, bounded queue growth and recovery. No provider credentials or private paths in exported reports.

**Pass** • Two local sessions, one desktop, a manual move, an outdated reply, a retry, an explicit accept, undo and a fresh conversation. The accepted camera and playhead must agree across the desktop and connector. The previous working take remains intact.

## C. Minecraft fidelity from the same scene data

**Goal** • A camera placed in a doorway sees the same opening, actor and background in Geonexis and Blender. Test a real client view on a copy or use director-provided references. A successful export alone cannot establish visual fidelity.

**1.5.1 moving shadows.** Compare New World and Aube with the cast slider at zero and at full strength. Check PNG cutouts, movement, removal, stale capture lighting and unchanged Jour, Nuit and Silhouettes. Compare small and widely separated casts before adjusting the 1024² map.

**1.5.0 openings and lighting.** The stage resolves compatible dry doors and trapdoors with Java UVs, face picking and fractional support. Check the signed seam with the local client and a pack. New World and Dawn sample static terrain shadows. Compare against paired Minecraft views in ordinary daylight. Foliage, skylight and water still need separate validation.

**1.4.6 dry stairs and preview light.** Deterministic vanilla stairs are split into visible half-block cells with the original UVs. Both the pointer and the contact surface resolve individual treads. Compare the dry variants across a signed chunk boundary under the client and a pack. Day, night and silhouette are local preview modes. Local light sources, paired game references, transparency, cache refresh on pack edits and waterlogging remain open.

**1.4.5 face inspection.** Rays traverse the current patch and dry slab bounds in both projections. Painting and feet retain their own surface rules. Next compare against the client, cover transparent cutouts and resolve stairs.

**1.4.4 slab family.** The native stage shares the Java model resolver with the Blender pipeline. First target is dry deterministic bottom, top and double slabs. The signed two-chunk fixture compares a fixed view with client textures and a priority overlay. The 1.4.5 ray handles slab gaps. Weighted variants, fluid overlays, hot reload and a paired game screenshot remain open.

**1.4.3 partial result.** The top-surface inspector reports the represented state, biome when present, simplified shape, base colour and loaded PNG origin. The stage now honours the same pack precedence as takes. Axial logs use their actual end faces. The state table keeps distinct properties while equivalent shapes share geometry. Camera coverage, exact ray hits, variant resolution, hot invalidation and visual parity remain open.

1. **Instrument the current preview.** Pick a block and inspect its resource ID, state, actual texture source, pack priority, model, applied variant, biome tint and fallback reason. Summarize affected visible faces per camera. Mark missing resources and unknown geometry. Clear caches when a pack changes in place.
2. **Preserve block states.** Trace the Anvil reader to the native stage palette. Preserve facing, half, shape, waterlogged, age, connections and deterministic position-dependent choices. Evaluate reuse of the existing Java model resolver before designing a new one. Produce bounded, versioned geometry descriptors once per distinct variant. Never invoke a worker per block.
3. **Implement one complete test family first.** A stair or slab rotated across a chunk boundary, with correct top, bottom, side UVs, exposed partial faces and a visible opening. Compare the same corner under the client alone and a higher-priority pack. Use the same shaped surfaces for drawing, pointer hits and foot contact.
4. **Expand by staging impact.** Doors, trapdoors, fences, gates, walls, panes, rails, beds and chests. Then signs and text, banners, heads, pots, item frames, paintings and displays. Preserve multipart geometry, rotated axes, UV orientation and connected faces. Keep the unsupported list explicit.
5. **Vegetation and liquids.** Check crossed plants, crop stage, two-block plants, transparent foliage, water heights, flow, adjacent levels and submerged partial blocks. Treat glass, cutouts, translucency and sorting separately. Compare grass, foliage and water tint across biome and chunk edges. Animate texture strips from the same scene clock, including pause and reverse seeks.
6. **Lighting for decisions.** Offer consistent daylight, night, simple block illumination and a readable silhouette mode. Show time-of-day as a scene reference. Add occlusion or shadows when they clarify staging. Leave material finishing and physical lighting in Blender.
7. **Budget and navigation.** Cache by resource revision, block state and neighbourhood. Rebuild dirty sections and required borders. Prioritize visible areas, cancel obsolete requests and show missing coverage. Measure cold start, first useful frame, seek response, stalls, one versus two views, RAM and GPU memory. The director withdrew the fixed 30 fps target. Never hide a quality loss to report a speed gain.

**Reference pack** • A room looking through a half-open door, a stair beside water, a bridge across negative X, a forest canopy, a redstone lamp, a glass window, a banner and a close-up of an equipped actor. Record client version, pack order, coordinates, eye, yaw, pitch, vertical FOV, aspect and frame. Save camera-matched references locally. Log geometry, UV, tint, transparency and occlusion discrepancies separately. Compare the native view and reopened Blender file against the same reference. A disagreement affecting an entrance, held object, gaze or silhouette blocks visual sign-off.

## D. Direct manipulation and cameras

**1.5.0 translation.** In the free view drag an axis on an unlocked actor or independent prop. Shift snaps in world space. Check that the monitor follows a linked prop and that a cancelled drag changes no key. Editable paths remain open.

**1.5.1 transform handles.** Turn with the gold ring, resize the whole instance with the central square, switch world and local axes, use Shift for 15° or a block, and hold Ctrl to follow the top surface during horizontal moves. Check input after resizing, cancellation over the monitor, an unsupported column and a linked prop. A single undo must restore the actor, attachment and shadow without orbiting. Check with a physical mouse and mixed display scaling.

**1.4.6 free view.** G or a middle click on supported terrain sets the orbit centre to a face patch. Middle drag still pans. The monitor offers optional 90% action and 80% title guides, current 24 fps timecode and vertical FOV or orthographic height. Test a foreground tread with the monitor following the cut. Independent camera variants, transform handles, path editing and actor tracking remain open.

- Make the stage feel like a small familiar 3D workspace. Select from mesh or tree, highlight the object and reveal its owner. Add move, rotate and scale handles, axis locks, world/local space, snap to surface, grid and angle, numeric entry, duplicate, group, isolate, lock and hide. Keep editor visibility distinct from shot visibility. One gesture produces one undo entry. Provide an explicit pose mode for bones.
- Keep the shot monitor in view while flying through the set. Persist placement safely across monitor changes. Add safe framing guides, shot name, lens and current time. Offer clean viewing, a camera list, camera bookmarks, a lock and independent landscape and portrait variations per shot.
- Keep a snapshot when adding a shot. An edited camera marks dependent cards as outdated. Compare old/new and refresh selected cards only. Preserve notes, drawings, timings, cast and linked sound. Moving the free view cannot alter a locked shot.
- Start motion with key poses, easing, an editable path and a look target. Evaluate a dolly, orbit, pan, actor follow and manual focus reference. Show the start and end pose, horizon and any collision or unrendered terrain. Defer a general curve editor until the basic paths are proven.
- Estimate visible coverage over the whole move, including a safety margin for set dressing. Mark uncertain occlusion and missing chunks. Offer a proposed extension with an unchanged location origin. Never silently enlarge a verified take.

**Pass** • Place a camera under a bridge, drag a prop in the free view while the monitor plays, lock the shot and test an incoming proposal. Switch to portrait and move only that camera. Reopen on another display profile. Validate foreground occlusion and both camera transforms in Blender.

## E. Blockbench, actors and motion

### Model lifecycle

1. Keep the current embedded PNG workflow. Add a preflight listing exact supported, degraded and refused elements. Show a turntable, bone tree, clip duration, material list, scale, unit conversion, handedness, pivot and feet before placement. Treat input paths, expressions and scripts as untrusted.
2. Register a trusted local Blockbench source separately from the normalized snapshot. Use a configured executable or verified Blockbench connector to open the source if available. A call to an unverified MCP must remain disabled. Preserve a manual save/import path for every model.
3. Reimport as a candidate. Show the changed textures, dimensions, bone names, parent relationships, attachments and clip ranges. Preserve stable model IDs and source digests. If a hand disappears or a clip is shortened, explain the affected keys and require remapping or keep the old version. Apply per instance or selected scenes with undo.
4. Build a reusable model and motion browser with thumbnails, tags, favorites, search, preview, versions and “used by”. Keep a project-local version pin. Decide separately whether sharing across projects warrants a global read-only shelf. Never silently rewrite a prior episode.
5. Compare a Java player, the textured owl and a model supplied by the director with rotated cubes, meshes, transparency, nested groups and non-linear interpolation. Test named clips, loop boundaries, negative cases and a missing source after archiving. Add external PNG support only through explicitly registered assets with size and path checks.

### Cast and acting

- Bring the useful saved-entity, item, armor, frame and mob support into the stage in measured families. First test one humanoid, one quadruped and one equipped mob. Preserve the difference between a saved world entity and a deliberately staged copy. Avoid producing two overlapping characters.
- Compare wide and slim arm geometry, skin layers, face orientation, helmet fit, leggings, boots, dyes, trims, two hands and held item orientation at close range. Test a shield, a tool, a transparent item and a rotated frame. Verify both rigid and articulated silhouettes. Earlier armor feedback remains a regression case.
- Add a pose library, copy/paste, mirror, reset, undo, pose hold and visibility ranges. Start with head direction, pelvis, feet and one hand target. Test planted feet on steps, hand contact with a parcel and a prop changing owners at one exact frame. Preserve the contact point when changing parents.
- Separate a looping gait from travel. Offer an editable path, face direction, speed and start frame. Show sliding, penetrations and unsupported surfaces. Decide how much foot adjustment is automatic. Full physical simulation is unnecessary for the first acting pass.
- A director should be able to block a scene with rough shapes, replace an actor with a detailed model, and keep the performance when the rig is compatible. Show which edits cannot transfer. No invisible fallback to a different character.

**Pass** • Change the owl's wing texture and one pivot in Blockbench. Compare versions in context. Keep an earlier shot pinned, update the selected one, verify the folded pose and wing tips at phase boundaries, then reopen the Blender transfer. Repeat with a held prop and a removed bone. Preserve the previous working scene on refusal.

## F. Animatic timing and sound

This timeline answers “What happens at this frame?” It needs enough editing to direct a performance. Final assembly remains with the finishing applications.

1. **Timing ownership.** Show whether a key belongs to scene time, a shot or an actor clip. Keep absolute time as the compatibility default. When a card moves or changes length, preview keys and cues that will fall outside their shot. Offer a deliberate move with action only when the affected range is clear. Resolve overlaps and attachments before applying.
2. **Editing.** Add range selection, copy/paste, drag keys, snap to frame, markers and contacts, zoom around the playhead, previous/next key, lock and solo, loop, easing and a readable summary of hidden tracks. Make insertion and deletion reversible in one operation. Verify a short cut never silently discards later actor keys.
3. **Cards.** Add drawings, arrows, gaze and screen direction, references, shot intent, dialogue, continuity notes, approval status and “needs refresh”. Keep overlays out of clean playback. Replace one thumbnail or an entire preview sequence without changing the shot identity. Support before/after and neighbouring frames.
4. **Sound.** Replace the single scratch voice when overlapping dialogue, ambience and a contact cue are needed. Start with local WAV, level, mute, simple waveform, offset, explicit locks and low-latency pause/seek. Compare a recorded clap to the same contact after ten loops. Report actual drift and latency. Final sound design and mix belong in the audio tool.
5. **Playback.** Separate live stage, held storyboard frame and Blender preview with clear provenance. Indicate stale, missing and buffering frames. Preserve camera playback if a PNG sequence disappears. Add a lightweight animatic review movie with timecode and optional notes only after frame-correct playback is proven.

**Pass** • The six-shot Vallée sequence spans frames 0 through 431. At the 167/168 cut, keep the cue at frame 168 and roll the cut one frame earlier. The cue must now follow the cut by one frame. Undo, reorder two cards, inspect affected action, save, reopen and compare the monitor, player, board and transfer. Include a moving shot, a deliberately held shot and a portrait alternative.

## G. Terrain, continuity and Welt

**Native first** • Separate original terrain, location version, story-event version and shot-only overrides. Keep edits in named reversible layers with visibility and locks. A shared location must be reusable across scenes without changing yesterday's approved shot.

- Begin with the existing eight materials. Add eyedropper, replace by family, protected areas, rectangle, line, path, clearing, terrace and masks. Preview the exact affected cells, cost and conflicts. Keep a proposed change separate from an accepted change.
- Add shaped brush placement, underground workplanes and vertical slices only after coordinate picking accounts for shaped blocks. Preserve entrances, water and vegetation. Track the edited sections and neighbouring blocks when reloading or crossing a seam.
- Retain earlier accepted revisions. Show what changed after a pack, world or adjacent crop changes. Rebase disjoint cells, show conflicting cells and permit a manual choice. Keep location identity stable across moved projects. Do not equate “last exported” with “approved”.
- Replace the whole-preview Blender override with changed sections or a specific patch once the surface comparison proves equivalent geometry. Hide only superseded originals in a new copy. Keep unrelated production work visible.

**J40 • Welt / WorldPainter** • The original spoken name “Wild” is interpreted as Welt because that is the existing terrain bridge. Confirm terminology before committing to a second product. Use the [manual route](../integrations/welt/README.md) first. On trusted fixtures export two adjacent 128 × 128 block tiles across zero separately and together. Compare shared heights, water, trees, biome and Java data version. Check generation margin, a sub-tile crop, cancellation, an occupied destination and a missing tile.

Choose after the trial. Keep the external editor for broad world creation if the handoff is adequate. Evaluate a versioned external worker for repetitive masked operations only if the editor exposes the necessary controls. Keep scene dressing in Rust. Reusing external code or embedding an editor needs a separate compatibility, distribution and maintenance decision. Existing worlds must remain fully usable without Welt.

**Pass** • Revisit the same river after restarting. Extend east with an explicit one-chunk overlap. A tree at the seam appears once in the combined set. Its coordinates agree in both cameras and the next Blender transfer. A new bank version can coexist with the earlier approved one.

## H. Production handoff and return

**Required path** • A director opens a shot in Blender with the same lens, aspect, crop, origin, performance and time. A later Blender adjustment remains available. A new playblast can be reviewed in the original Geonexis card without destroying its editable state.

1. Prepare one transfer manifest per location revision with shot IDs, camera snapshots, source and destination ranges, cast instances, model revisions, parents, packs and world fingerprints. Specify axes, unit scale, handedness, vertical FOV, aperture reference, pixel aspect, FPS and native frame zero to Blender frame one. Validate first and last frame, projected landmarks and near clipping.
2. Keep the existing fresh bake and continuity copy as separate labelled actions. Add **Ouvrir au plan** with the scene and frame visible before launch. Prefer deterministic background preparation through the installed bridge. A verified Blender MCP can inspect the chosen working copy or arrange a requested adjustment. Check the target file and dirty state first. Never issue a save against an unrelated interactive scene.
3. Define generated, production-owned and linked candidate collections. Record stable IDs independent of Blender display names. If a lamp, action, actor, rig or camera changed by hand, show the conflict and offer to keep, compare or create a sibling version. Start with a new copy. Delay in-place merge until ownership and recovery are proven.
4. Render or import a low-resolution preview range in Blender. Validate dimensions, frame count, source interval, missing frames, camera identity and resource revisions. Show **Preview returned**, **Outdated** or **Partial**. Keep the editable stage alongside returned frames. Avoid replacing a newer manual shot with an old render job.
5. Export only affected dependencies after a change. Moving a portrait camera invalidates its preview and related outputs. A pack change may affect many shots. A renamed label alone must not trigger terrain export. Offer one-click navigation to the reason and the previous candidate.
6. Reopen the result in a new process. Verify linked libraries resolve after a project move, relevant materials are packed or reported, no missing dependencies are hidden, and the original source digest remains unchanged. Confirm cancellation, recovery after interruption and insufficient storage on disposable targets.

**Pass** • Run the same take first untouched and then with a manual light, adjusted pose and camera in Blender. Submit a terrain change and an unrelated native camera edit. Reopen both versions. Confirm every protected edit, compare returned images against held frames and verify that stale results need a decision.

## I. Other tools and outputs

Implement only after the stage, animatic and Blender loop works. Each route must remain optional.

| Recipient | Smallest useful exchange | Check before claiming support |
|---|---|---|
| SoundCraft | Scene cues, frame-to-sample map, scratch mix and returned WAV stems | A contact cue at a cut stays synchronized after a move, trim, loop and restart |
| EffectCraft | Shot, camera, plate, frame range, handles and returned preview | First and last frame, alpha, colour treatment, missing frames and revised camera |
| FilmCraft | Versioned animatic decisions and explicitly chosen moving proxies | Reopen with matching cuts, test a real non-zero trim, missing media and manual edit. A still review does not qualify this path |
| PhotoCraft | Chosen frame, optional masks and source camera reference | Changing a thumbnail crop leaves the film camera alone |
| Alternate output | Portrait shot variants, stills, language and mix references | Show affected output list before refresh. Do not publish automatically |

Keep a ledger of who owns the detailed edit. The current review pair uses JSON and video EDL. Timing is integer frames, starting at zero, with exclusive ends. Media remain separate. The [existing check](../benchmarks/check_review.py) copies explicitly chosen stills, reopens a separate project and checks hashes. Never derive frame identity from storyboard cache filenames. Two distinct shots already occupied the same rotating slot in Vallée. Add a dedicated export from the actual shot ID, frame and source revision.

### End-to-end exercise

Use the [proposed 2.0 acceptance criteria](feuille-de-route-java.md#proposed-20-acceptance-for-new-world) for the first full run. At each step record the project revision, shot ID, frame and expected change, then verify the saved result after reopening. Keep the source save, model and production scene read-only throughout the test.

| Step | Director action | Evidence |
|---|---|---|
| 1 | Open a closed save, find a river and mark an entrance | Stable project, dimension, terrain crop and named location |
| 2 | Change a bank, place a tree and accept the set | Original save unchanged, before/after and retrievable set version |
| 3 | Ask Codex for two camera proposals, then manually move one | The stale proposal cannot displace the director's choice |
| 4 | Import a Blockbench actor, make the fox cross and place a hand contact | Versions, feet, silhouette, gaze, attachment and timing visible |
| 5 | Play six shots, shift a cut, return to its original frame | Frame-accurate previews, locked cue, marker and undo |
| 6 | Change a texture and rename a bone externally | Version comparison, unresolved attachment and preserved previous clip |
| 7 | Open the shot in Blender, adjust one light and request a neighbouring extension | Matching camera, separate new candidate and manual light retained |
| 8 | Return a Blender preview, close everything, resume with a new Codex conversation | Same selected shot, actor, version and timing. Returned preview labelled |
| 9 | Duplicate a portrait camera and prepare an optional external review | Landscape camera, original terrain, first transfer and external edit unchanged |

## Engineering map

Use the current owner. The suggested size is a planning aid for new code only. Separate modules when a responsibility grows.

| Work | Existing entry and state | Proposed addition and boundary |
|---|---|---|
| A | [Landing](../native/src/studio/landing.rs), [home](../native/src/studio/home.rs), [catalogue](../native/src/studio/home/catalog.rs), [set owner](../native/src/stage/performance/sets.rs) | Profile actions live in [actions](../native/src/studio/home/actions.rs). Plan an identity migration in the [project owner](../native/src/project/mod.rs), roughly 150–250 lines plus fixtures. No project tree deletion |
| B | [Connector](../native/src/connector/mod.rs), [schema](../native/src/connector/schema.rs), [project jobs](../native/src/project/jobs.rs), [stage](../native/src/stage/mod.rs) | Small read-only context producer, DTO and consumer, roughly 100–200 lines each. Add proposal persistence separately. Avoid direct GUI mutation from transport handlers |
| C | [Native terrain](../native/src/stage/terrain.rs), [materials](../native/src/stage/terrain/material.rs), [textures](../native/src/stage/textures.rs), [Java assets](../studio/assets.py) | State descriptor cache, compact shape geometry and tests, roughly 150–300 lines each. Reuse pack precedence and bounded decoding |
| D | [Camera controls](../native/src/stage/controls.rs), [motion](../native/src/stage/motion.rs), [inspector](../native/src/stage/performance/inspector.rs) | Picking and space conversion separate from gesture transactions, roughly 150–250 lines each. No updates to locked snapshots |
| E | [Importer](../native/src/stage/performance/blockbench.rs), [library](../native/src/stage/performance/library.rs), [pose](../native/src/stage/performance/pose.rs) | Compatibility report and remap plan, roughly 150–250 lines each. Never execute embedded model code |
| F | [Board](../native/src/stage/story/mod.rs), [model](../native/src/stage/story/model.rs), [transport](../native/src/stage/story/transport.rs), [audio](../native/src/stage/story/audio.rs) | One timing operation with preview, apply and undo. A separate bounded local sound adapter. No timeline duplication |
| G | [Brush](../native/src/stage/brush.rs), [Welt](../native/src/welt.rs), [project revisions](../native/src/project/revision.rs) | Snapshot index and voxel diff, roughly 150–300 lines each. Keep Java output and editable terrain distinct |
| H | [Transfer](../native/src/stage/transfer.rs), [continuity](../native/src/stage/cameras/continuity.rs), [returned frames](../native/src/stage/story/renders.rs) | Manifest validation and dependency diff before a new writer. Separate launch, readback and UI |
| I | [Review](../native/src/stage/story/review.rs) and [check](../benchmarks/check_review.py) | Add only verified local interchange routes. Keep media access bounded and review reversible |

**Implementation discipline** • Rust stable and existing lockfiles. The native application owns domain state, the Python bridge resolves assets and prepares Blender. No new database or hosted backend is needed. A new dependency requires a specific missing capability, license, version, compatibility and distribution check. Keep Windows paths with spaces, accents and negative coordinates in fixtures. Use a disposable profile for UI tests. Measure read time, work queue depth and peak memory where large assets are involved.

## Decisions for a real design session

The defaults below permit work to proceed on reversible prototypes. They are proposals until explicitly accepted.

| Question | Recommended first choice | Evidence that could change it |
|---|---|---|
| How does Codex reach tools? | Host orchestrates scoped MCPs, Geonexis records proposals and results | A repeated operation cannot recover after reconnect or needs unattended local supervision |
| What identifies a production? | Stable project ID, scene ID and location reuse, explicit duplicate versus relocate | A multi-project series needs a shared location registry |
| What does moving a card move? | Keep scene keys fixed by default, show a preview and offer bound action | Directors consistently expect dialogue and gestures to move as one unit |
| What is the correct appearance? | Java client plus selected pack order, judged from the shot camera | An intentional art-direction override needs its own named reference |
| How are models shared? | Versioned local shelf with per-instance pins, trusted source link | Repeated imports across episodes warrant a separately managed master shelf |
| What can be automated in acting? | Manual poses, targets and contact hints before automatic solving | Contact errors remain frequent on actual production walks |
| What does “Wild” refer to? | Treat it provisionally as Welt, complete the manual tile test | The director identifies a different tool or wants original terrain authoring inside Geonexis |
| Who owns a manually edited Blender set? | Blender owns creative edits, updates arrive as candidate copies | Stable object IDs and conflict tests prove safe selective replacement |
| What does “delete” mean? | Remove from personal library. Keep files intact | A separate managed archive or OS recycle action has explicit scope, preview and restore |
| How do we distribute it? | Local Windows builds with user-provided resources | A friend needs a portable install with asset setup, fonts, licenses and first-run checks |

## Remaining Java work and qualification

Preserve the historical [Java checklist](feuille-de-route-java.md#suivi-des-fonctions-java) and [MiEx comparison](parite-miex.md). Some unchecked umbrella rows already have partial implementations. Recheck the relevant reader before promising a feature or rebuilding it.

- J01–J07 and J34–J35. Recovery, actual storage pressure, large-scene RAM and GPU cost, full-resolution visibility, calibrated estimates, reproducible packaging and human validation. Historical benchmark binaries may need rebuilding.
- J08–J14. Legacy Anvil and custom dimensions, height cutaway, points of interest, cache invalidation, multi-region exclusions, origins, bounds and preset replay.
- J15–J21. Pack overlays, model variants, fluids, special entities, biome blending, animated textures and material fidelity. Prioritize camera-visible silhouettes and correct UVs. Advanced material rendering stays a Blender concern.
- J22–J29. Partial occlusion, cave continuity, LOD, lighting, coordinate precision, additional USD readers and profiling. Test seams and true costs independently of the preview.
- J30–J33. Real equipped stands, item displays, additional species, deterministic rig and block animation, unsupported controllers and modifier cases. Check an actual newer save separately from its client JAR.
- J36–J39. Retain the successful map, project, adjacent and export checks. Verify the actual host, manual adoption, connection loss, cancellation and clean resume with the new context.
- J40. Keep the external editor test open until adjoining tiles and a genuine Java snapshot are compared.

## Completion and handoff

For each increment record the dataset, build, active entry, expected result, observed result, exclusions, costs and next unresolved failure in [HANDOFF](HANDOFF.md). Run formatting, checks, strict Clippy, tests and a release build for both manifests after code changes. Run relevant opt-in fixtures, Python and Blender checks where the bridge changes. Open the installed package without source overrides. Verify shortcuts, documentation links and diff integrity. Keep the current Windows studio, previous working studio and Java baseline. Never put private worlds, client assets, generated demos or build products into Git.

The first human acceptance run should cover the home actions, correct recovery of a previously edited scene, two camera proposals, a changed Blockbench model, one brush action, the cut at seven seconds, a protected manual Blender light and the returned preview. A desktop build passing automated tests is a candidate for this run. Record failures with project, revision, frame, selected item, expected and actual image, and a sanitized local diagnostic. No automatic push, publication or global MCP registration.
