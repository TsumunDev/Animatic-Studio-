# Animatic Studio · Sprint guide

**Current local review · [Fichiers](2.0/FILES-WORKSPACE.md#local-verification) · [Projection](2.0/SCREENING-AND-ALTERNATIVES.md#local-verification).** Next · [Continuité](2.0/STORY-CONTINUITY.md). [Rehearsal beta evidence](../HANDOFF/2.0.0-beta.md) · [Development workflow](DEVELOPMENT.md) · [Design cases](BRAINSTORM-2.0.md).

The [complete studio sprint](SPRINT-STUDIO.md) is the single working specification. Read it in full before development. The [roadmap](../feuille-de-route-java.md#current-studio-order) sets priority. The [version records](../HANDOFF/README.md#find-the-right-record) contain observations, test commands and exceptions. Use this index to jump to the owner of a decision.

## Version plan

**Current phase · Beta 2.0.** The table below assigns planned beta versions. The published rehearsal label and package remain the baseline. [Release qualification](2.0/2.0.0.md) begins when the director chooses the release scope.

The shared [studio specification](SPRINT-STUDIO.md#version-delivery) defines the product rules. Read the current [evidence](../HANDOFF/README.md) before allocating work. The 1.8 and 1.9 sheets preserve the earlier scope and outstanding checks. The rehearsal beta is delivered. [Accueil](../HANDOFF/2.1.0-beta.md) and [Atelier](../HANDOFF/2.1.1-beta.md) have local packages. The published Animatique and Fidélité lot includes the new-tab button and the plateau fidelity correction. The current local packages cover Plateau et Blender, Réalisation, Explorateur and Jeu. Revue Codex follows in the roadmap. The current qualification checklist applies across all increments, and each actual package number is confirmed from the installed baseline before building.

| Sprint | Axes | First useful result | Exit test |
|---|---|---|---|
| [1.8.1 · Poursuite](2.0/1.8.1.md) | A · F · D · H | Reopen the archived map and choose whether acting moves with a shot | Recover the same poses, cues and camera samples after undo. |
| [1.8.2 · Confort](2.0/1.8.2.md) | A · D | Resume a world and an entire workspace | Reopen the right world, move a project and recover an off-screen panel. |
| [1.8.3 · Matière](2.0/1.8.3.md) | C | Judge a doorway, waterline and lit interior | Compare Java and stage from the same camera and account for substitutions. |
| [1.8.4 · Interprétation](2.0/1.8.4.md) | E | Direct a performance through a model revision | Replace a sleeve and wrist pivot without dropping a prop or changing an approved take. |
| [1.8.5 · Cinématographie](2.0/1.8.5.md) | D · C · E | Compose a moving two-shot under a bridge | Compare two camera paths and two aspects through an intentional obstruction. |
| [1.9.0 · Découpage](2.0/1.9.0.md) | F | Edit six shots, a line and a contact | Test the 167/168 cut, a delayed reaction and the end of long playback. |
| [1.9.1 · Continuité](2.0/1.9.1.md) | G · C | Revisit a place in two story states | Extend one bank without a seam, moving the origin or altering yesterday’s shot. |
| [1.9.2 · Production](2.0/1.9.2.md) | H | Revise a Blender shot without losing artwork | Keep a light, material and pose, resolve a camera conflict and return the correct frames. |
| [1.9.3 · Orchestration](2.0/1.9.3.md) | B · I | Review alternatives with Codex and ArtCraft | Apply one proposal once, invalidate its peer and reconcile a trimmed return. |
| [1.9.4 · Robustesse](2.0/1.9.4.md) | A–I | Recover safely on a large Windows project | Interrupt work, restore a verified revision and use the previous package. |
| [2.0.0-beta · Répétition générale](2.0/2.0.0-beta.md) | A–I | Direct a complete practice sequence | Run one continuous six-shot production and record director feedback. |

### 2.1 · Daily studio

| Sprint | Axes | Builds on | Demonstrable result |
|---|---|---|---|
| [2.1.0-beta · Accueil](2.0/HOME-AND-STAGE.md) | A · H | 2.0.0-beta | Create and resume a native stage from a new world. |
| [2.1.1-beta · Atelier](2.0/WORKSPACE-AND-RESOURCES.md) | A · D · E · F | 2.1.0 | Add a real actor, find its source and recover a customized workspace. |
| [2.1.2-beta · Fidélité](2.0/JAVA-FIDELITY-AND-COQUELICOT.md) | C · H | 2.1.0 | Match Minecraft Java in the live stage and animatic, then verify the separate Coquelicot finish in Blender. |

### 2.2 · Scene direction

| Sprint | Axes | Builds on | Demonstrable result |
|---|---|---|---|
| [2.2.0-beta · Animatique](2.0/STORYBOARD-AND-ANIMATIC.md) | D · E · F | 2.1.1 and 2.1.2 | Cut across one continuous performance with matching sound, timing and scene state. |
| [2.2.1-beta · Plateau et Blender](2.0/STAGE-AND-BLENDER.md) | D · H | 2.2.0 | Open the correct frame and preserve the original Blender work through a verified camera update. |
| [2.2.2-beta · Réalisation](2.0/DIRECTING-AND-COVERAGE.md) | D · F | 2.2.0 | Build editable camera coverage from written staging instructions. |
| [2.2.2-beta.1 · Explorateur](2.0/PROJECT-EXPLORER.md) | A | 2.1.1 and 2.2.2 | Browse project files in the left panel, keep previews and dedicated file tabs, and polish Home before Jeu. |
| [2.2.3-beta · Jeu](2.0/ACTING-AND-MOTION.md) | D · E · F | 2.2.0 and 2.2.2 | Direct a path, reaction and handoff across cuts with one scene clock. |
| [2.2.4-beta · Revue Codex](2.0/CODEX-REVIEW.md) | B · F | 2.2.0 and 2.2.2 | Receive and review a complete playable single-scene proposal under scoped sharing. |
| [2.2.5-beta · Arrière-plan](2.0/BACKGROUND-WORK.md) | A · B · F · H | 2.2.4 | Prepare a scoped scene draft with the window closed and rediscover the same verified local job after a client restart. |

### 2.3 · Episode geography and boards

| Sprint | Axes | Builds on | Demonstrable result |
|---|---|---|---|
| [2.3.0-beta · Décor](2.0/WORLD-AND-SCENE-COVERAGE.md) | G · H | 2.1.0, 2.1.2 and 2.2.1 | Trace episode routes on the canonical map and restore a scene-sized Blender set. |
| [2.3.1-beta · Planches](2.0/STORYBOARD-BOARDS.md) | F · I | 2.2.0 | Share a clean storyboard image using the board’s selected layout. |

### 2.4 · Tool integration

| Sprint | Axes | Builds on | Demonstrable result |
|---|---|---|---|
| [2.4.0-beta · Passerelles](2.0/TOOL-BRIDGES.md) | E · H · I | 2.2.1 and 2.2.3 | Preserve authored motion through one Blender production rig, return its verified preview and test a selective library update. |
| [2.4.1-beta · Welt](2.0/WELT-IN-CARTE.md) | G · H | 2.3.0 and its two-tile qualification reference | Qualify terrain editing in Carte from a Java world and a WorldPainter project. Track further parity by tool family. |

### 2.5 · Episode drafting and review

| Sprint | Axes | Builds on | Demonstrable result |
|---|---|---|---|
| [2.5.0-beta · Orchestre](2.0/EPISODE-ORCHESTRATION.md) | B · F · H | 2.2.5 and 2.3.0 | Hand off the script once, follow live or background progress and review the complete episode. |
| [2.5.0-beta.1 · Fichiers](2.0/FILES-WORKSPACE.md) | A · B · I | Explorateur and 2.5.0 | Read Markdown and play MP4 in the file workspace, with the folder tree and tabs aligned left. |
| [2.5.1-beta · Projection](2.0/SCREENING-AND-ALTERNATIVES.md) | B · D · F | 2.5.0 | Review a whole episode, compare a variation and keep one decision across a recut. |

### 2.6 · Continuity and production

| Sprint | Axes | Builds on | Demonstrable result |
|---|---|---|---|
| [2.6.0-beta · Continuité](2.0/STORY-CONTINUITY.md) | B · E · G | 2.3.0 and 2.5.1 | Carry accepted state through a flashback and parallel action. |
| [2.6.1-beta · Production](2.0/PRODUCTION-AND-PORTABILITY.md) | A · E · G · H | 2.1.1, 2.4.0 and 2.5.1 | Relink a library once and reopen a portable episode against the same approved edit. |

### 3.0 · Series

| Sprint | Axes | Builds on | Demonstrable result |
|---|---|---|---|
| [3.0.0-beta · Série](2.0/SERIES-AND-ARCS.md) | A · B · F · G · H | 2.5.1, 2.6.0 and 2.6.1 | Review connected seasons on the same map and retain the standalone workflow. |

**How to read a sheet.** The first demonstrable action comes before advanced controls. Open boxes are work or qualification to reconcile with the version record. Existing behavior needs a regression check when affected, not a second implementation. Use the same handoff for results and open director checks. No checklist is a release announcement.

**Dependencies.** Test the Blender copy and offline workflow from the first changed shot. Shape and surface queries feed both acting and camera warnings. Keep action ownership explicit before offering grouped edits. A revised location and a reviewed camera are the inputs to Production. Rehearse recovery throughout. A missing optional application defers that recipient’s proof only.

**Completing a sprint.** The individual sheet owns scope, the normal user route and its failure cases. The agent proves the result on the installed build or clearly records a pending check in the version handoff. A connector route is qualified after the intended client can discover and execute it in the stated mode on a representative project, including recovery where relevant. Use the [integration matrix](2.0/TOOL-BRIDGES.md#integration-audit) to track the file and tool paths independently.

**Qualifying the sequence.** The [cumulative rehearsal plan](../feuille-de-route-java.md#cumulative-rehearsal-plan) says what each group of sprints hands to the next. Keep an earlier passing artifact and rerun the pathways affected by new behaviour. This carries the same project from opening a world through a verified delivery and gives each beta an observable result.

## Product areas

| Order | Where to work | Next observable result |
|---|---|---|
| A | [Project library](SPRINT-STUDIO.md#a-project-library-and-daily-interaction) | Move a project and reopen a new map on two physical displays. Find export and conflicts, then account for off-crop actors without moving them automatically. |
| B | [Shared state](SPRINT-STUDIO.md#b-shared-context-and-mcp) | A new chat identifies the correct rig, compares two proposals and loses access on withdrawal. Try the new reviewed shot edit, then introduce a competing saved camera. |
| C | [Minecraft fidelity](SPRINT-STUDIO.md#c-minecraft-fidelity-from-the-same-scene-data) | Match a Java reference view through a doorway, then a fence and waterline. Identify the source of each visible fallback. |
| D | [Gizmos and cameras](SPRINT-STUDIO.md#d-direct-manipulation-and-cameras) | Move on a selected level, follow a performer and reopen two independently composed frames. |
| E | [Blockbench and acting](SPRINT-STUDIO.md#e-blockbench-actors-and-motion) | Rename one bone and replace a clip without losing the approved performance or attachment. |
| F | [Timing and sound](SPRINT-STUDIO.md#f-animatic-timing-and-sound) | Move a cut around a fixed line, hear overlapping reference audio and restore the original contact after undo. |
| G | [Terrain and Welt](SPRINT-STUDIO.md#g-terrain-continuity-and-welt) | Extend a bank with the same origin. Compare two set versions and test an actual adjoining tile outside production. |
| H | [Blender](SPRINT-STUDIO.md#h-production-handoff-and-return) | Return a preview after a camera revision while retaining a Blender light the artist changed. |
| I | [Other tools](SPRINT-STUDIO.md#i-other-tools-and-outputs) | Reopen a review in the chosen tool with correct media, timebase and frame identity. Verify each optional connector before advertising it. |

Keep one writer for each changed file. Share stable project, shot, actor, camera and revision identifiers across UI, transfer and connector work. Review the [engineering map](SPRINT-STUDIO.md#engineering-map) before extending an existing owner.

## From discussion to delivery

1. **Discuss.** Use one example on the [decision sheet](BRAINSTORM-2.0.md). A proposed answer stays open until the director chooses it.
2. **Record.** If documentation is requested, update the existing [decision table](SPRINT-STUDIO.md#decisions-for-a-real-design-session) and relevant axis. Include date, scope, consequence for older projects and a counterexample. Change the roadmap only when the priority or acceptance criteria change.
3. **Implement only when asked.** Use the [development prompt](DEVELOPMENT.md), [engineering map](SPRINT-STUDIO.md#engineering-map) and [completion rules](SPRINT-STUDIO.md#completion-and-handoff). A version number is a label, not a release commitment.
4. **Prove.** Record the installed entry, fixture, exact command, changed behavior, refusal and undo path, reopening result, rollback and remaining human checks in the version handoff. Keep the exercise on copies. No production data in Git.

The proposed release test is [one uninterrupted six-shot exercise](SPRINT-STUDIO.md#end-to-end-exercise). Keep the [Java engineering backlog](SPRINT-STUDIO.md#remaining-java-work-and-qualification) available for defects discovered during that run.
