# Geonexis · Creative direction and next brainstorm

**Director decision · 21 December 2026 · New World.** Tsumun approved the proposed product direction before and after 2.0. In particular, an episode can start as a complete visual storyboard before choosing a map or authoring a single model. Direct entry into the 3D stage stays equally accessible. Do not reopen that decision. Explore how the two workflows meet.

[Roadmap through stable](../feuille-de-route-java.md#before-stable-20) · [2.1 to 3.0](../feuille-de-route-java.md#after-20) · [Current engineering evidence](README.md) · [Rehearsal](../SPRINTS/2.0/2.0.0-beta.md) · [Restart prompt](../RESTART-STUDIO.md)

## How to resume

Speak French. Start with the director’s latest idea. Otherwise start with the question below. Discuss one important choice at a time. Show a concrete scene, explain the trade-off, recommend a default and let Tsumun challenge it. Preserve confirmed decisions separately from proposals. No sprint, publication or change to a working project follows from this handoff alone.

**First question for Tsumun**

> Quand tu pars d’une page de scénario, tu préfères poser librement les grands moments de la scène et décider des coupes ensuite, ou commencer tout de suite avec une carte par plan et une durée provisoire ?

Try both with the same three beats. Tsumun hears something, turns and discovers Lye. Could be one continuous move with three panels or three shots. My suggested default is a loose strip of beats with optional timing. Let the director group them into shots, split them again and preserve notes and drawings. A quick cinematic can bypass the strip. This exercise introduces no series canon.

**Evidence boundary.** At the start of this discussion, [1.9.4](1.9.4.md) was the last packaged baseline observed. The parent development thread was preparing the six-shot beta. Recheck the latest report, source, executable, actual tools and fixtures before making claims. Do not infer completion from this document or overwrite the active rehearsal. A previous six-shot sheet, the two-shot camera test and the new continuous beta are different evidence.

| Baseline to verify again | Remaining distinction |
|---|---|
| [Découpage](1.9.0.md) has shot cards, drawings, guide tracks and contact sheets | Check whether a full board can start without Java resources. Prove several panels per shot, controlled timing, sound drift and linked edits separately |
| [Continuité](1.9.1.md) has named states and layers | Test shape picking, extension seams, prop conflicts and shots using different floors |
| [Production](1.9.2.md) exercised a selective camera update in a Blender copy | A preserved light in one delivery does not prove general asset merging |
| [Orchestration](1.9.3.md) exercised grouped camera treatments | Recheck the connected client. Separate camera, pose, sound and set capabilities |
| [Robustesse](1.9.4.md) exercised recovery and interrupted exports | A rolling recovery ring cannot replace a protected creative milestone or restore external artwork |

For each topic classify **observed working**, **partial**, **planned**, **rethink**, **director choice** or **later**. Attach a real example and a failure case. The names, shortcuts, schema and timings below are design candidates. The [roadmap](../feuille-de-route-java.md) owns sequencing. Version reports own proof.

## Two doors into one project

**Commencer un storyboard.** Write or paste a scene excerpt, add text beats, dialogue, a sketch, an image reference or a held picture. Give cards provisional durations, reorder, play, annotate and share a sheet offline. No world, client JAR, model, Blender, MCP, series folder or complete screenplay required. Permit a blank first card. Absence of a source remains explicit. Never create an imaginary Minecraft actor to fill a gap.

**Ouvrir le plateau 3D.** Open a world or remembered place, frame it, drag an actor, place a camera and keep the first useful picture. Create the first card from that view. No narrative setup wizard. Keep direct access for map scouting, a free cinematic, a character or lighting test, a Short or thumbnail. Optional templates also cover an episode sequence, a storyboard, an animatic and a decor comparison.

**The join.** Give beats, shots, panels, actors and source revisions stable identities independent of names, order and paths. A panel illustrates an instant inside a shot. Adding a panel never implies a cut. Progress from text to sketch, reference, Minecraft capture, stage view, Blender preview and final image while retaining earlier sources. Bind a real actor to a narrative role later. Keep the approved picture, timing, dialogue, notes, aspect and intended action when changing source. Expose unresolved links, permit relinking and preview affected shots before applying. A missing model must not prevent reading the board. A stage-only edit can become a storyboard without starting a second project.

**Test the join both ways.** Close a three-beat board without assets, reopen it offline, attach a real world and a revised rig, then disconnect the rig. The cards still tell the story. From direct staging, create a card, draw on it and return to the exact camera. Try a deliberate split and merge, then undo. Decide how annotations follow a split before automating it.

## Before stable, in order of importance

1. **Production continuity.** Preserve hand edits and known-good files when updating an identified shot. Verify camera, frame, origin and linked terrain on return.
2. **Usability.** A first-time director should find the next useful action without studying the internals. Keep advanced tools within reach.
3. **Scene hierarchy.** Find, group, isolate and frame the right actor or prop even with fifteen actors and twelve cameras.
4. **Visual library.** Search, preview and place a real asset by dragging it into the stage. Explain an incompatible rig.
5. **Independent acting and coverage.** Compare two edits without reauthoring the performance. Keep ordinary keys on scene time unless explicitly linked.
6. **Situations.** Save and revisit opening, intermediate and final states without accidentally resetting later work.
7. **Creative history.** Protect a named approval and recover an earlier cut on a separate copy. Preserve the previous reader and files.
8. **Variants.** Preview alternatives at the same instant, show dependencies and apply a compatible selection once.
9. **Decision memory from day one.** Preserve the approved direction, intentional exceptions, rejected alternatives and unresolved work across sessions.

Keep the running beta exercise intact. Use its failures to prioritize Beta 2, Beta 3 and the candidate rehearsals in the [roadmap](../feuille-de-route-java.md#before-stable-20). A missing hero prop, broken transfer, lost work, camera drift, missing frames, altered locked line or inaccessible main control warrants immediate attention. Comprehensive rare content and advanced automation can follow.

## Workspace and direct manipulation

Keep the compact dark ImGui-style visual language, Cascadia typography, adjustable scale, density, colours and shortcuts. Give the viewport the largest area. Put global commands at the top, scene tree on the left, context properties on the right, resizable timeline below and a collapsible asset shelf. Keep the monitor independent. Wrap or overflow narrow toolbars predictably. Avoid duplicate branding, permanent technical hints and idle export estimates. Show progress after requesting work, and explain recovery where the failure occurs.

- Save layouts for scouting, staging, camera direction, storyboard, animatic, comparison, review and custom work. Dock, resize, hide, detach and reset panels. Keep personal preferences separate from the project. Recover panels after unplugging a monitor. Test both display scales. On two displays put the free stage and timeline on one, clean camera, portrait, references or synchronized comparison on the other. Allow swapping.
- Search commands with a proposed Ctrl+K or F3 palette. Include disabled actions with reasons and reveal the relevant control. Useful searches include **Cadrer les acteurs**, **Revenir à la situation initiale** and **Ouvrir dans Blender**.
- Organize actors, extras, fauna, set dressing, cameras, marks and children under folders. Provide search, multiple selection, isolate, lock, visibility, group transforms, duplication, batch rename, explicit parenting, dependencies, shot membership and double-click framing. Distinguish organizational folders from transform parents. Preserve world position when changing parent.
- Explore G/R/S and constrained axes, F selection, Home overview, 0 camera, Ctrl+0 assign, keypad 1/3/7, Shift+D duplicate, H/Alt+H hide/show, slash isolate, I key, M marker, Tab mode and F11 presentation. Preserve existing mappings, configurable camera slots and cycling. Handle AZERTY, no keypad, typing, Escape and collisions before changing defaults.
- Right-click a target to look at it, face it, walk to it, stand beside or opposite it, follow it, hand it an object or frame both actors. Produce editable keys with an impact preview. Keep manual overrides.

**Resource shelf.** Separate version-specific vanilla blocks/items/entities, approved New World files and pinned project revisions. Index multiple chosen folders in the background. Include thumbnails, turntable, clips, tolerant search, categories, favourites, recents, drag-and-drop, change detection, compatibility and usage by scene. A real fox should bind to the approved fox asset. Missing assets are reported. Never fabricate blocks, block-built animals or display-entity stand-ins.

## Acting, cameras and time

**Situations.** Store place, time of day, cast, transforms, posture, emotion, possessions, mutable decor and camera. Try a river opening, meeting, hesitant handoff and departure. Navigate situations independently of camera order. Let the director ask for staging first and coverage second. A restored opening should offer a comparison with current tracks and attachments.

**Time.** Distinguish story chronology, episode timecode, absolute scene frames, shot-local frames and clip phase. Keep locked dialogue on scene time. When shortening, list affected keys, audio, source trims, contacts, props and dependants. Offer keep outside, explicitly retime selected links or cancel. Preserve clip phase and resolve collisions before applying. Preview the difference between rolling the 167/168 cut, moving a shot alone and moving linked acting. Check overlapping river and step sounds, sustained playback beyond 120 seconds and the true end. Keep final mixing external.

**2.1 · Réalisation.** Offer editable fixed, pan, push, pull, lateral travel, orbit, crane, shoulder, subjective, high/low angle, dolly zoom, rear follow and two-subject presets. Control distance, height, side, amplitude, ease, speed, endpoints, subjects and framing strength. Record mouse, keyboard or gamepad operation. Keep the raw take, simplify and smooth selected spans, then edit speed and points.

- Cover three people at a table with a master, singles, reverses, over-shoulders, insert, reaction and exit. Check that each proposed camera fits real geometry.
- Show a synchronized four-feed monitor. Cut live using configurable 1–4 keys. Lower secondary preview quality explicitly, preserve source frames and make every cut editable. Compare an alternate cut using the same continuous performance.
- Overlay camera cones, obstacles, sight lines, stage marks, actors, paths, screen directions and conversation axes on the overhead map at the chosen frame.
- Flag possible 180-degree crossings, mismatched looks, reversed motion, action offsets, similar consecutive framing, limited look room, obstructions, subject size and repetitive rhythm. Offer inspect, fix, dismiss and intentional choice. Retain the reason so a deliberate pass behind a post is respected. Separate measured events from taste.

**2.2 · Jeu.** Map available real clips to wait, walk, run, stop, turn, look, greet, point, take, give, sit, react and exit. If a clip is missing, offer manual posing or Blockbench authoring. Draw a ground path with speed, duration, pauses, orientation and gaze. Check support, allow deliberate exceptions. Control head and body independently with follow strength, latency and transition. Try noise at 48, head turn at 54, gaze at 65 and body at 84.

- Track possession through hand, contact, other hand and table. Preserve world transforms through the change, warn about approximate contact and inspect wrist alignment at frame 240. Avoid duplicates. Save pose thumbnails with compatible rig revision, affected bones, expression and variants.
- Show translucent previous and future poses, paths and contacts for actors and cameras. Offer silhouette, depth, luminance, actor colour, collision, footing, visibility and missing-resource overlays. Never mutate assets for diagnostics.

## Places, boards and review

**2.3 · Décor.** Find candidate locations after writing. Search selected map regions by water, elevation, canopy, sight distance, relief, structures, depth, camera clearance, sun direction and usable footprint. Rank a few candidates with captures, then discuss visual intent in Codex. Compare a bank, narrow passage and forest. Preserve manual scouting and avoid fixing the story to archived geography.

- Use clearly labelled scouting, staging, Minecraft fidelity and reference modes. Keep absolute coordinates and cameras unchanged. A cheaper preview cannot silently replace an approved reference.
- Inspect exact block ID, position, state, variant, model, textures, winning pack, collision and known differences. Compare matched Java and studio shots, starting with controlled files, same camera conventions, dimensions, FOV and pack order. Highlight missing or approximate visible blocks per camera and distinguish hero foreground from background. Prioritize a visible door, glass, waterline, lamp, connected shapes, foliage and biome colour over unseen rare content.
- Revisit morning, preparations, incident and next day. Preserve scene-private changes and pinned states, compare source revisions, choose per conflicting cell or prop, pick under a bridge, inspect out-of-crop actors, extend east with a shared strip and check water and foliage across the seam. Verify the same origin in Blender. Qualify Welt on actual tiles separately.

**2.4 · Planches.** Expand the early board into one, three or all key panels per shot, plus annotated-only views. Show start, reaction and end at 0, 36 and 95 of one 96-frame shot. Offer optional action, intention, information revealed, attention target, emotion, continuity, gaze, direction and sound fields. Example: the object matters, but the focus is Lye’s hesitation before giving it away. Let Codex suggest notes from a selected excerpt. The screenplay remains authoritative.

Export clean and annotated A4 landscape/portrait PDFs, large presentation grids, per-scene and per-shot sheets, technical breakdowns, camera lists, cast calls, missing assets and Blender preparation sheets. Offer reusable New World styling. Preserve aspect, selected frame, duration, numbering and revision. Review private text and images before sharing.

**2.7 · Projection.** A full-screen screening room should play, step, switch formats and compare same-time takes. Mark a timecoded note with shot ID, local and scene frame, domain, revision, drawing and status. Try “P02 too fast”, “keep this look at 168”, “hand intersects item at 240” and “anticipate the fox”. Ask Codex to prepare changes from unresolved notes. Show moved or stale notes after recutting.

- Compare a camera, movement, pose, action, shot, group, full scene or cut. Branch from protected choices, share immutable assets, compare side by side, wipe, flip, overlay or play in sync. Offer landscape/portrait, Minecraft/stage and stage/Blender comparisons. Mix B’s camera, A’s performance and C’s timing only after reviewing conflicts.
- Track approval separately for intention, framing, duration, performance, props, set, Blender transfer and render. Invalidate affected approvals with reasons. A camera change can stale a preview while preserving the approved narrative. Capture human artistic approval independently of engineering checks.

## Production ownership

| Owner | Authority and transfer boundary |
|---|---|
| Codex | French conversation, screenplay discussion, planning, analysis, orchestration and reversible suggestions |
| Geonexis | Visual project, scouting, situations, placement, framing, cut, guide sound, references, review and decisions |
| Minecraft and Welt | Java terrain, construction, world data and references. Protect the original save |
| Blockbench | Authored models, textures, skeletons and original animation clips |
| Blender | Production scene, advanced animation, materials, lights, constraints, simulations and final rendering |
| FilmCraft, SoundCraft, EffectCraft, PhotoCraft | Editing, sound, effects and stills or promotional images respectively. Keep explicit file delivery when a connector is absent |

**2.5 · Passerelles.** Compare last accepted delivery, current project and freshly inspected Blender copy. Use stable IDs and property ownership. Track camera hand edits even if the camera originated in Geonexis. Show changed, missing, duplicate, unchanged and conflicting objects. Offer refresh, keep Blender, inspect, ignore this take or add to a new copy. Keep the approved original. Verify the copy in a separate process before promotion.

Build outward from shot cameras to object transforms, animations, attachments, terrain sectors, rig revisions and advanced conflicts. Preserve collections and artist-owned work. Check origin, crop, pack order, timebase, aspect, first/contact/last samples, trims, sequence completeness, colour and alpha. Deliberately replace a middle frame on a copy. Mark the return stale while keeping the accepted reference. Explain bake limits and offer safe ranges with original offsets when possible.

Optional Blender companion: show project, episode, scene, shot and revision. Inspect changes, open next shot, send preview, flag modified camera and reveal in Geonexis. Explore a Blockbench companion for asset revisions, clip selection and rig remapping. Neither companion is required to open a project. Require proof of a recurring need before live synchronization. Distinguish a generated handoff from successful work in an external editor.

## Codex and decision memory

**2.6 · Orchestre.** Keep conversation in Codex and comparisons in Geonexis. With explicit sharing, resolve the project, episode, location version, scene, selected shot and actor, playback frame, rig, camera, initial situation, dependencies, intentions, references, locked elements, exceptions, approved choices and known gaps. Allow only the minimum context needed. A fresh chat rechecks its actual host and sharing state.

- Explore capabilities for project history, scouting, compatible resource search, situations, coordinated acting, props, camera coverage, storyboard proposals, continuity, variants, approval status, Blender preparation and review. Prefer coherent structured operations over a separate tool per button.
- A proposal explains its artistic intent and lists individual camera, gaze, path and duration changes, affected dependencies, conflicts and protected lines. Let the director inspect, edit, accept a compatible subset or reject. Recompute the impact after deselection. Recheck IDs, ownership, revision, locks and share at apply. One undo restores the accepted batch. Retries must not duplicate actions. Revocation invalidates stale requests. Reviewing a proposal grants no export or publication authority.
- Possible creative roles include coordination, screenplay, storyboard, photography, acting, continuity, Minecraft fidelity, animatic editing, sound, Blender supervision and QA. Use only expertise that changes the result. Keep software engineering roles separate. A single camera change should stay lightweight.
- Begin with a project-local record of intent, continuity, decisions, references, boards, animatics and production links. Derive readable notes from authoritative records. Preserve rejected angles and why, locked silence, deliberate obstructions and next unresolved work. Do not copy the lore bible, private paths or credentials into shared reports. On “reprends la rivière”, recover the last accepted version and exact frame, then explain what changed. Offline access remains useful.

## Series and technical foundations

**2.8 · Continuité.** Keep a visual bible with models, outfits, props, textures, clips, poses, expressions, heights, references, appearances and transformations. Link to authoritative writing. Share place states and character revisions across scenes. Offer the previous ending as the next opening. Flag missing props, outfit changes, restored doors, destroyed objects, wounds, altered sides and intentional exceptions. Keep story time independent from episode and scene clocks for flashbacks, ellipses and parallel action.

**2.9 · Production.** Explore a recognizable Windows project entry such as `.geonexis` or `.gxproj` over a structured folder. Preserve compatibility with existing projects. Organize scenes, places, actors, cameras, boards, sound, references, variants, exports, recovery and disposable caches. Keep original creations, referenced assets and regenerable data distinct. Gather permitted resources for a move with size and rights checks. Support relinking, backups, missing sources and rollback. Never silently migrate a production.

- Named creative versions need thumbnails, date, comments, changes, comparison, protection and restore-as-copy. Try first cut, revised encounter, Lye camera, approved Blender delivery and returned preview. Share immutable data where safe. Keep emergency recovery separate.
- Reuse one reversible edit path for buttons, gestures, keys and MCP. Validate references, compute consequences, preview when useful, apply under the owner’s revision check and record undo plus persistence. Migrate incrementally. Retain Rust and the existing Python bridge. Rattle remains an independent experiment until measured benefits and compatibility justify revisiting it.
- Measure immediate selection feedback, stable camera drags, key edits (explore under 100 ms on a stated common scene), cached thumbnails, neighbouring shot prefetch, first usable map, responsive export and bounded cancellation. No fixed 30 fps. Record quality, working set, VRAM, frame percentiles and queue depth. Stream terrain, prioritize visible areas, bound RAM/GPU caches, rebuild dirty neighbours, release replaced resources, cancel obsolete previews and index thumbnails off the UI thread.
- Maintain reference scenes for river continuity, bridge picking, village density, forest transparency, narrow interiors, dialogue, running, handoff, crowd, long travel, night readability and legacy recovery. Run relevant formatting, strict Clippy, unit and integration checks, UI exercises, corrupted input, numerical limits, real models, Java versions, visual regression, camera comparison, memory, dependency and packaging checks. Verify Blender and Python versions and installed payloads. Keep private datasets out of Git.

**3.0 · Série.** Connect a production bible, shared library, characters, places and props to season → episode → sequence → scene → shot → panel. Follow one decision across episodes and identify affected deliveries. Standalone projects stay first-class. Revisit multi-user editing only after local ownership and conflicts are reliable.

**Longer-term research.** Full-body IK, automatic lip sync, procedural gait, physics, direct live synchronization, advanced real-time rendering and exhaustive rare block coverage remain conditional. Geonexis does not need its own full modeller, texture editor, rig authoring suite, world editor, screenplay editor, conversation client, grading suite, compositor, audio workstation or final renderer. Ask whether a feature directly helps prepare, understand, try, validate or transfer a directing decision.

## After the rehearsal beta

The director completed the beta review and endorsed the proposed direction for the daily workspace. The next product work starts with the home screen and an ordinary project. The [beta report](2.0.0-beta.md) remains the evidence for the river exercise. The [roadmap](../feuille-de-route-java.md#before-stable-20) gives the proposed sprint order and exit scenarios.

- **Product identity.** The director chose **Animatic Studio** as the public name. The studio is independent of CocoWorld and New World. The source rebrand is the first proposed sprint, with a dedicated commit and an explicit push after local checks and director testing. The director may rename the GitHub repository separately. Decide the scope of binary and internal identifiers in the sprint, with an opening test for existing projects and a recovery path for launchers, profiles and connectors.
- **Daily controls.** Keep Rust, the compact dark workspace, Cascadia and extensive customization. Make recent projects and Java worlds recognizable by their images and actions. Reuse the map's working controls. Make creating a stage from a new world discoverable at the selected area. Keep layouts, shortcuts, view controls and UI feedback adjustable. Use short button feedback to make accepted actions, progress and completion recognizable.
- **Resources and editing.** Offer a dockable view of trusted project folders. Preview and drag real models, clips, items and references onto a fitting target. Use one contextual clipboard across the studio. Keep the storyboard workflow the director liked. A plan's context menu should lead quickly to its script excerpt, action, camera, duration, sound, notes and source. Add an inspectable actor-eye view alongside the free view and shot camera.
- **Trust in the picture.** Faithful Minecraft blocks, items and actors are a release requirement for the supported production scenes. Use actual assets, declared client and pack order. Expose a missing or approximate visible resource at the affected shot, and let the director inspect the source or compare the same view in Java. Keep Minecraft resource fidelity separate from the creative look. Use Coquelicot V11 as the lighting reference, with a matching pose and camera in portrait and landscape. Finish with stable playback, seek, loop, reopening and export so routine directing does not require checking every frame manually. Retain inspection for a deliberate comparison.
- **Working transfers.** Make export prominent and show the target, progress and result. Offer **Ouvrir au plan dans Blender** for the identified scene, camera and frame. Show clearly when the transfer needs preparation or a separate candidate copy. Keep the corresponding file route available. Extend Codex toward reviewed editing tasks with progress, affected shots and proposals visible inside the studio. Show agent activity when the connected session provides it.
- **Documentation.** Keep the user guide, current development handoff and product roadmap as the distinct starting points. Maintain the sprint and proof in their existing homes. Preserve historical reports and give each new sprint one observable result, explicit dependencies and a runnable acceptance scenario.

## Discussion queue

Use one question per exchange. Follow Tsumun’s example if it changes the order.

2. What should the director see in the first minute on each route? Sketch both screens and a two-monitor arrangement. Then compare free narrative beats with timed shot cards in the same project.
3. Which properties belong to a situation, to continuous acting and to a shot override? Test the locked line, handoff and two alternative cuts.
4. Which decisions should survive every variant, and what should trigger renewed approval? Compare a deliberate obstruction with an accidental one.
5. Where does authority transfer to Blender? Walk through a hand-edited lens, a changed rig and an extended bank.
6. What should a new Codex conversation recover automatically after explicit sharing? Which notes stay private?
7. Which recurrent task costs the most time in the first real episode? Use it to reorder later work.

Study relevant methods when useful: Blender’s Outliner, shortcuts and camera workflow, VS Code command discovery, DaVinci Resolve layouts and multicam, Storyboard Pro and Storyboarder panels, traditional shot lists and 3D previsualization. Verify current behavior before relying on it. Adapt the interaction to Tsumun’s workflow.

**North-star rehearsal.** Ask for a contemplative meeting that changes rhythm when a fox appears. Compare locations and real assets, stage four situations, audition three cuts, combine the preferred opening and ending, delay Lye’s reaction and keep the fox visible for two seconds. Adjust a camera manually, preserve an earlier version, send an approved landscape and a portrait alternative to Blender, return a preview and resume tomorrow from the same decision. This is a technical example, never a screenplay change.
