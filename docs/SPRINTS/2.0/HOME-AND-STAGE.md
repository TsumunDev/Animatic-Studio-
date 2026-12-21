# 2.1.0-beta · Accueil — Home and stage entry

**Builds on** 2.0.0-beta. **Demonstrable result** Create and resume a native stage from a new world.

**Status · Local candidate under verification.** [Observed results and remaining checks](../../HANDOFF/2.1.0-beta.md) · [Sprint index](../README.md) · [Roadmap](../../feuille-de-route-java.md#before-stable-20) · [Existing library and interaction contract](../SPRINT-STUDIO.md#a-project-library-and-daily-interaction)

Open an unfamiliar Java world, choose a location and start directing in the native 3D stage. On the next visit, the home screen makes it clear how to resume the project or explore its source world. This sheet is the written record of the current brainstorm.

## Implementation on 21 December 2026

The map toolbar and director use the same normalized frame as the project draft and native stage. Project registration claims a new child directory exclusively. Existing project creation still accepts an explicitly selected empty directory. The welcome page reads the existing catalogs and scout views. Profile-only workspace records hold open tabs and navigation history. The board and camera registry continue to own edits and playback state. Map previews use the available raster or terrain tile and fall back to the world icon. The location dock validates an explicit take with the existing source and file checks before opening Blender.

Keep the existing sector preset. On the tested crop 8 × 8 exported faster in a single run, while 2 × 2 reached its first measured draw sooner and had steadier navigation. See the [paired observations](../../HANDOFF/2.1.0-beta.md#blender-comparison).

## Director decisions

| Decision | Expected behavior |
|---|---|
| Keep both sections on the home screen | **Projets** and **Mondes** remain visible as distinct sections with small previews. A project resumes its creative workspace. A world reopens its map directly. |
| Show a visual start page | Use a full start page with visual project and world sections and a discreet **Premiers pas** link. |
| Create the project from **Plateau 3D** | From a new world, clicking the stage command starts project creation with the world name suggested and editable. Use the current dimension and selection. Once the project is created, open the native stage directly. |
| Make the studio clear on the first visit | Expose the main action at the place it is needed. Use consistent labels for worlds, projects, locations, takes and Blender operations. Keep appearance and layout customizable. |
| Keep both resume shortcuts | The primary **Reprendre mon plan** action opens the last working shot. **Dernière carte** is a separate, immediately accessible shortcut. When there is no resumable project, offer the last map as the primary action if one exists. |
| Restore the right tabs | Reopening a project restores its saved tabs and their working context. **Reprendre la session** restores the whole studio workspace, including other open projects and maps. A **Retour** action follows the visited views within a tab independently of edit undo. |

## First minute in the studio

**Proposed layout.** Show **Ouvrir un projet…** and **Ouvrir un monde…** immediately. Keep both libraries within reach at narrow widths. A project card uses a project cover or last useful shot and shows where **Reprendre** will go. A world card uses the last available map preview or the save icon. If neither source is available, show the title and dimension on a neutral card. On an unavailable drive, keep a cached image and show **Relier…**. Opening home uses the available cache without waiting for world indexing. Keep previews derived and disposable, outside source saves.

**Customization candidates.** Independent **Rechercher un projet** and **Rechercher un monde** fields, adjustable thumbnail size and a compact list view. Keep the two sections easy to reach at default scale. Persist density, view and ordering as personal preferences. Prefer the existing layout and preference mechanisms. Decide the exact default placement and visible controls on the screen prototype. A local **Premiers pas** link can open the existing guide at the three useful routes. Give each route one action and one outcome. Avoid a mandatory welcome sequence or a separate documentation tree.

| First screen state | What should be obvious | Recovery or alternate action |
|---|---|---|
| Fresh profile | Where to open a project, open a Java world or consult **Premiers pas**. The project and world sections retain their identity even when empty. | A cancelled folder chooser returns to the same welcome screen. |
| Existing scene and newer standalone map | **Reprendre mon plan** identifies the scene and shot. **Dernière carte** identifies the most recent map and opens it directly. | Show both even when their names are similar. Hidden or missing thumbnail data does not disable a valid action. |
| Search, small display or unavailable source | Each section is recognizable and its results belong to the correct library. Preview, last known label and unavailable state can coexist. | Clear a filter locally. Relink only the selected source. Keep a working world or project reachable even if the other library is offline. |
| Restorable workspace | The home screen distinguishes reopening a project from restoring the workspace. | A missing tab does not block the rest of the session. A tab can be retained for later relinking or deliberately closed. |

## Tabs and session recovery

Keep editable project data, browsing state and creative version recovery independent. A saved tab remembers its project or map and enough context to resume, such as the active workspace, shot and playhead, or map dimension, centre, zoom and selection. Offer **Retrouver ces onglets à la réouverture** when closing a project, with an option to remember the preference. Closing the studio can save the whole workspace separately. Restoring one project brings back its own tabs. Restoring the session also brings back the other projects and maps. Keeping or clearing the browsing session preserves the normal save behavior for project edits.

**Acceptance.** Open a project at a shot, inspect a map and open a second project. Use **Retour** inside one tab and verify that the shot, playhead and saved edits are still recoverable. Close the first project and choose to retain its tabs. Reopen it and verify that only its own context returns. Restart and use **Reprendre la session** to restore the full workspace. If a world is unavailable, retain its tab as an actionable placeholder and restore the other tabs.

## From a new world to a stage

The map toolbar accepts a standalone world or an existing project. The native stage loads selected terrain directly from the Java source.

1. Open a Java world with the map's current navigation and selection behavior. If no area is selected, **Plateau 3D** gives a direct selection instruction.
2. With a selection in a standalone world, **Plateau 3D** opens a single creation step. Prefill the editable project name from the world name. Show the selected area and dimension, and choose a destination outside the save. Reuse the current client and pack bindings when valid. Bring a missing requirement into this step only if it blocks creation or the stage.
3. Confirm once, create the project and open the stage with the same area, dimension and established origin. Report progress and actionable failure at the point of use. Preserve the map state on cancellation or failure. A repeated click or retry must not create another project over a partial or existing destination. Use the existing project creation, draft and stage paths and explicitly distinguish a successful creation followed by a failed stage load.
4. With a compatible project already open, **Plateau 3D** continues to open its stage directly. After creating from a world, the project and the map keep separate entries and keep working after restart.
5. Use the existing stage layout as the initial destination. The [Atelier increment](WORKSPACE-AND-RESOURCES.md#first-scene-walkthrough) then adds the full empty-stage treatment and asset shelf. Verify the terrain and cast actions are reachable even if Blender is not installed. An export or Blender command can diagnose its own requirements separately.

## Places, takes and Blender

Explain the objects through visible actions and keep the labels short. This vocabulary and the exact menu placement are proposals to review.

| Object or action | Meaning visible in the interface |
|---|---|
| **Lieu** · **Enregistrer le lieu** | Save a map area and its framing as a reusable location in the project. |
| **Prise** · **Exporter une prise Blender…** | Generate an identified terrain delivery for a project. Show the location, crop, status and destination. Use the current verified-take contract. |
| **Ouvrir la prise dans Blender** | Open an existing verified file. Surface its identity and freshness and provide a clear prepare action when the required file is absent. |
| **Copie Blender** / **Ouvrir au plan** | Deliver the stage cameras and acting to a working copy or open the previously verified shot at its matching frame. Preserve the existing requirements for each action. |
| **Importer un aperçu Blender…** | Attach an identified still or sequence to the project for review. Keep it visibly distinct from opening or importing a production scene. Reuse the current return path. |

Keep the current entry points reachable. The director prefers the simplest first design: a location expands in the **Lieux et prises** dock to reveal its takes beneath it. Expanding or selecting a row stays within the studio. Give each verified take an explicit **Ouvrir dans Blender** action. A location can exist before any take is exported. Validate the expandable list on a narrow window before exploring separate tabs. The sprint clarifies discovery and terminology before adding new interchange behavior.

## Default for Blender navigation

**Director preference to qualify.** Use **Navigation 8 × 8** by default for new projects' compatible compact textured Blender exports, with **Édition 2 × 2** available for finer work. Preserve saved choices and existing project presets. Keep map selection precise and separate from the export partition. Explain the terrain shown at opening and expose progressive loading where supported.

The [current guide](../../utilisation.md#export-071) describes **Navigation 8 × 8** as sectors of up to 128 × 128 blocks and a workflow for foreground, progressive opening and navigation. It does not establish a general export-speed improvement. Compare the same representative crop on the same machine using both presets. Record export duration, time to the first useful Blender view, peak memory and visible navigation effects. Recheck covered bounds and the ability to reach the whole scene. Present the measured result before turning the preference into a shipping default.

## Exit scenarios

### First delivery increments

1. Reuse the current world picker, native map selection, project creation and live stage entry. First demonstrate the complete world → selected crop → native stage → restart route. Persist the original project and map identities independently.
2. Add the visual home, its two resume actions and project/session restoration on the same records. Exercise cancellation, unavailable sources and a stage-load failure after successful creation. When recovery is needed, resume the one created project on the same crop instead of recreating it.
3. Keep locations and existing Blender takes discoverable from the current library. Run the separate preset measurement on the normal exporter with matching terrain and quality. A preferred Navigation 8 × 8 default requires measurements that justify its use. Existing projects keep their preset.

### Rehearsal cases

1. Open an unfamiliar world, select a region, click **Plateau 3D**, accept or edit the suggested name and frame the first shot. Confirm that no Blender take or terrain export was needed and that the Java save is unchanged.
2. Cancel once and retry. Try a blocked project destination or a failed stage load on a disposable case. Recover the selection and get one usable project. Restart and reopen both its stage and its independently remembered map.
3. Find a project and a world with the same name. Tell their actions apart from the first screen. Check a save without an icon, a cached preview and a disconnected source. Adjust available layout or preview preferences and reopen the studio. Check keyboard navigation and a narrow display with scaling.
4. Save a location and verify that no Blender delivery request starts. Create a take, find its result and open the right file. Open at the intended shot where applicable. Identify the existing Blender preview-return action in context.
5. Compare the 8 × 8 and 2 × 2 presets on the same crop. Switch back to 2 × 2 explicitly and verify that opening an existing project preserves its previous export setup.

## Later work

Broader map redesign, the offline visual storyboard entry, the resource shelf and new Blender merge or synchronization behavior stay with their respective milestones. Collect related observations here only when they affect this sprint's entry or terminology.

The director supplied a Zed screenshot as a reference for an optional project sidebar inside an open workspace. The [creative handoff](../../HANDOFF/VISION-STUDIO.md#after-the-rehearsal-beta) keeps that idea with the resource browser. The sidebar complements the start page and tab workflow.

## Proposed detail for this beta

Open the home page using cached previews and the last usable actions. Resolve project and world identities before scheduling thumbnail work so a delayed result cannot appear on the wrong card after relinking. Keep the saved camera and map position when a preview is regenerated.

**Witness case.** Use two projects that share one world, with one offline drive and one valid cached image. Open a stage using the connected world, then relink only the offline record. Confirm the new project and the original project do not take over one another’s recent shot.
