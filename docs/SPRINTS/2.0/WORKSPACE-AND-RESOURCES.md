# 2.1.1-beta · Atelier — Workspace and resources

**Builds on** 2.1.0. **Demonstrable result** Add a real actor, find its source and recover a customized workspace.

**Status · Local candidate under verification.** [Observed results and remaining checks](../../HANDOFF/2.1.1-beta.md) · [Sprint index](../README.md) · [Roadmap](../../feuille-de-route-java.md#before-stable-20) · [Creative handoff](../../HANDOFF/VISION-STUDIO.md#after-the-rehearsal-beta)

Open a newly created stage and see where to add the cast, where to inspect it, and where its performance goes in time. Keep that layout useful after the first shot grows into a scene.

The first witness is a Blockbench character on the Baie test crop. Extend the existing stage inspector and layout, Blockbench folder and catalog, placement and timeline. Keep validated asset bytes and clips in the existing scene representation. Board edits own placement and undo. The profile owns browser and display preferences. The source index and placement preview remain disposable. Keep direct import and revision comparison available.

## Director decisions

| Area | Expected result |
|---|---|
| Empty stage | The working layout is visible immediately. Empty panels are quiet and show actions relevant to their state. The empty cast explicitly offers **Ajouter un personnage**. Actor controls appear when there is an actor to operate on. |
| Project explorer | Provide the full tree of a user-opened folder, inspired by Zed, alongside direct libraries for animations, sound and other project resources. Keep one identifiable file behind either view. |
| Drag and drop | A clear preview precedes the drop. Release applies a compatible placement immediately by default. Allow cancellation before release and undo afterward. Keep the gesture customizable. |
| Preferences | Make colours, element size, track heights, guides, navigation, preview controls and shortcut bindings easy to find and extensively adjustable. Expose optional technical actor details during work. |
| Interaction feedback | Give buttons and selectable controls a short hover, focus and press response. Show the eligible target during a drag and acknowledge the committed result on release. Keep a reduced-motion preference with the same visible states. |

## First scene walkthrough

1. Open a stage from the map's current area. Show the real terrain in the central viewport, the left project and cast area, and a compact timeline at the bottom. Keep the monitor and properties reachable. Until there is a cut or actor, the relevant controls can stay collapsed or absent.
2. Select **Ajouter un personnage** in the empty cast area to open compatible characters in the library. Allow a direct drop from that library or the folder tree. Leave the user's viewport, selection and timeline position intact when browsing or cancelling. On a stage with no compatible asset, expose the source or import action and an explicit missing-resource state.
3. Position the actor over the floor and drop it. Select the new instance, reveal its transform handles and offer an action appropriate to the new state, such as selecting a clip or capturing a camera. The director approved showing one compact, named timeline row as soon as the actor is placed, even when it contains no animation. Reveal its detailed tracks on demand. Do not create sample animation or a camera cut. Preserve optional commands in search or their contextual menu so keyboard users can discover them.
4. Add a camera or a clip. Keep explicit boundaries between actors, their animation tracks, saved cameras and film cuts. A camera created during exploration does not create a cut by itself. A clip dropped on an actor or a compatible track previews the specific target and start time.
5. Return to the map and reopen that stage. Restore the chosen workspace layout, scene identity and selection. Check that empty-state guidance is gone when the corresponding content exists and returns appropriately if the last item is removed.

## Folder tree and libraries

Introduce the smallest shared version contract here, before live review and background tasks consume the cast. Place an instance from an identifiable resource and preserve the exact model and clip versions chosen for that instance. A moved source can be relinked without changing the model or the pose. A changed source produces a distinct candidate. Archive collection and multi-project root relocation are qualified later in [Production](PRODUCTION-AND-PORTABILITY.md#working-project-and-shared-library).

Use the existing contextual libraries as the entry point for production imports. The proposed asset inspector shows the exact Blockbench source and version, available clips, companion textures, referenced objects and import status. Let the director audition a clip before placing it, reuse a compatible asset across shots, and jump to a missing texture or unsupported motion feature. Expose candidate versions in the same library view as the currently pinned version. Keep authored clips, guide or recorded voices, reference images and returned previews distinguishable by their use and provenance.

- The tree follows folders explicitly opened by the user. It shows real files with contextual actions such as **Ouvrir**, **Afficher dans l’Explorateur**, **Prévisualiser** or **Révéler la source** where supported. The library indexes resources in registered folders, with categories, filtering, previews, compatibility and source lookup. One asset can appear in both places without duplicating it.
- Include at least animation clips, characters, props, audio and image references as distinct candidate targets. The first implementation should demonstrate a real Blockbench actor, a compatible clip, a sound and an image reference. Expose existing actions where supported and identify files that need an external editor.
- Resolve moved or unavailable sources explicitly. A saved use stays pinned to its chosen source version, including work in progress. When Blockbench or another editor publishes a change, show that a newer revision is available and identify affected actors, clips, contacts, shots and saved outputs where those links exist. Compare the candidate in one chosen scene with the existing version, then adopt it explicitly there or across a reviewed selection. Agents can prepare the comparison within their authorized scope. Do not silently replace an existing performance because its source path stayed the same. Keep the prior revision available where possible, and report when it is missing rather than treating a newer file as equivalent.
- Keep thumbnails local, bounded and asynchronous. Opening a registered folder need not block the first usable stage view. Preserve access to ordinary file selection alongside the browser.

## Drop gestures

| Source and target | Before release | On release |
|---|---|---|
| Actor or prop onto terrain | Show the real model at the correct scale, with a contact point and the resulting orientation. Highlight an unavailable or unsupported surface. | Add one instance at the shown transform and select it. Offer one-step undo. |
| Animation onto actor or track | Highlight the actor and show intended start time and compatibility. | Apply one linked placement or cue at the shown target. A failed match reports the missing capability or rig difference. |
| Sound onto timeline | Preview its start position and intended lane. | Create the intended cue with explicit sequence or shot timing based on the receiving track. |
| Reference onto storyboard | Highlight the panel or insertion slot. | Attach the reference to the selected destination. A drop into an existing plan does not create a cut unless the target explicitly creates one. |

Use the same visible states for controls in Home, Carte, the stage, the timeline and review. Prefer brief transitions that keep the target and layout steady. Pointer feedback starts immediately and the action remains available while its transition plays. Keep the action, selection and success or failure legible with motion turned down or off. Only show success once the action has succeeded.

Preserve an optional precision mode for positioning after the pointer is released. Expose snap, default orientation and preview appearance in preferences. On Escape, invalid drop, changed target, missing file or incompatible revision, preserve the project and explain the issue locally. The same operation through keyboard, menu or drag must have the same editing and undo semantics.

## Customization and inspection

- Keep appearance, contrast, accent, interface scale, element size, track height, sidebar density, layouts, navigation and workspace shortcuts in searchable preferences. Show current values, changes from defaults and reset actions at a useful level. Preview resize or appearance changes without hiding the reset path.
- Offer a visible **Français / English** interface selector within settings and default to French on a fresh profile. Persist the choice as a personal preference. Changing the menus must preserve the project text, active dialogue version, time and edits. The edit and review views identify their film language separately.
- Support shortcut lookup by action, with the current binding shown at the action when useful. Test conflicts between global commands and a focused text field or timeline. Preserve current shortcuts on existing profiles unless the user changes them. Test French keyboards and alternative bindings that need no keypad.
- Provide quick visibility controls while working, with a **Détails techniques** option for selected actors. Candidate overlays include speed, facing, direction of travel, path and supports. Make orientation and actual movement visually distinct. A stationary actor keeps its facing but has no movement vector. Mark visibility guides separately from editorial annotations.
- Keep editing aids and preview quality in the profile. A look adjustment that changes the reviewed or delivered image belongs to the project and reports which previews need a fresh check. Technical guides, drop feedback and selection states stay out of clean view and export.
- Keep the contextual clipboard discoverable. Show what kind of content is available and the intended paste target. Candidate first cases are copying a shot reference and pasting compatible keys. Preserve normal text editing, reject an incompatible destination clearly and test undo for a completed paste.

## UI implementation evidence

The Windows package uses [eframe 0.38.1 with Wgpu](../../../native/Cargo.toml) and the resolved egui 0.38.1. The [map input](../../../native/src/map/selection.rs), [timeline](../../../native/src/stage/story/timeline.rs) and [thumbnail cards](../../../native/src/studio/home/cards.rs) are the implementation entry points to extend. Dear ImGui's [docking](https://github.com/ocornut/imgui/wiki/Docking) and [multi-viewports](https://github.com/ocornut/imgui/wiki/Multi-Viewports) are useful references for panel behavior. Keep the existing Rust UI stack unless a concrete production task shows a limitation worth a migration.

- Use the existing pointer handling for exact timeline and map coordinates. Use [egui drag payloads and drop targets](https://docs.rs/egui/latest/egui/struct.Ui.html#method.dnd_drag_source) where item transfers fit their model, and small [per-widget transitions](https://docs.rs/egui/latest/egui/struct.Context.html#method.animate_bool_with_time) for visual feedback. Keep hover animation and drag preview local to the interface. A commit goes through the same project action as keyboard or agent input.
- Keep layout profiles and panel sizes under Studio ownership. Test a detachable clean monitor through [native egui viewports](https://docs.rs/egui/latest/egui/viewport/index.html) with the actual Windows backend, including focus, two DPI scales and display removal. Detaching a monitor and full dockable layout are separate capabilities. Keep a working single-window layout and an easy reset path.
- Draw the visible track range and list rows, with [row virtualization](https://docs.rs/egui/latest/src/egui/containers/scroll_area.rs.html) where heights permit. Cache timeline thumbnails and waveforms by source revision and zoom where useful. Keep media decoding, thumbnail generation and map work away from pointer handling. Compare input-to-preview latency and UI frame times on a cold library, a long timeline and a busy map with feedback on and off.
- Adapt Zed's distinction between [quick preview and a persistent tab](https://zed.dev/docs/project-panel) for browsing references. Keep intentionally opened scenes and the project resume state predictable. Preserve direct filters in the source panel and use command search to surface less common actions and their bindings. Verify focus, keyboard and reduced-motion behavior in the shipped build.

## Acceptance and evidence

1. Open a new stage on a real scene crop and frame the empty layout. Locate **Ajouter un personnage** without searching menus. Add the first actor, then add a clip and a camera. Record the change in visible controls at each point.
2. Register a project source folder with an animation and an audio reference. Find the same file through the tree and library. Reveal its location. Try an unavailable folder, a moved file and an incompatible rig. The rest of the scene remains usable.
3. Test a valid drop, Escape during preview, drop on an invalid target, and one-step undo after success. Compare the preview transform or time position with the saved result after reopening.
4. Change an interface colour, the track height, snap behavior, interface motion and a binding. Resolve a conflict and reset one preference. Reopen on one and two displays, including a narrow window. Check that focus, target and committed result are clear with motion disabled. Record time to first useful stage, drag responsiveness and thumbnail loading on a stated fixture.
5. Check selected actor details with facing different from travel, then at rest. Toggle individual aids, reopen the project and inspect a clean image or export for absent overlays.
6. Copy a supported item to a compatible view, then try it in an incompatible one and in a focused text field. Verify the destination, refusal and undo path.

## Proposed detail for this beta

Propose linking assets already in a trusted project or shared folder by default. Offer copy explicitly for an external file when the user wants ownership inside the project. Indicate the source and pinned version from both the library and file tree. Keep clipboard previews and browsing state separate from undoable document edits.

**Witness case.** Rename or move an asset and deny a drop after its candidate changed. Reassociate the reference, insert a clip with keyboard controls and verify that the same timeline position and undo result are obtained as with drag and drop.
