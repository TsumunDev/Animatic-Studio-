# Geonexis · Sprint guide

**Active work · 2.0.0-beta Répétition générale.** [Audit and acceptance](../HANDOFF/2.0.0-beta.md) · [Development workflow](DEVELOPMENT.md) · [Design cases](BRAINSTORM-2.0.md). The director approved the direction. Each milestone still requires evidence and human review.

The [complete studio sprint](SPRINT-STUDIO.md) is the single working specification. Read it in full before development. The [roadmap](../feuille-de-route-java.md#current-studio-order) sets priority. The [version records](../HANDOFF/README.md#find-the-right-record) contain observations, test commands and exceptions. Use this index to jump to the owner of a decision.

## Version plan

**21 December 2026.** The shared [studio specification](SPRINT-STUDIO.md#version-delivery) defines the product rules. These sheets divide the same work by version and replace the old tentative numbering. Read the current [evidence](../HANDOFF/README.md) before allocating work. 1.8.1 belongs to Poursuite. The four local candidates have separate test records. Physical and visual acceptance remains open. The next planned product increment is Découpage. A later patch may change the package number without changing the director’s outcome.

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
| [2.0.0 · Geonexis Studio](2.0/2.0.0.md) | A–I | Qualify the release candidate and stable package | Reopen the same approved work on the installed build and prove rollback. |

**How to read a sheet.** The first demonstrable action comes before advanced controls. Open boxes are work or qualification to reconcile with the version record. Existing behavior needs a regression check when affected, not a second implementation. Use the same handoff for results and open director checks. No checklist is a release announcement.

**Dependencies.** Test the Blender copy and offline workflow from the first changed shot. Shape and surface queries feed both acting and camera warnings. Keep action ownership explicit before offering grouped edits. A revised location and a reviewed camera are the inputs to Production. Rehearse recovery throughout. A missing optional application defers that recipient’s proof only.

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
