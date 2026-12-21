# 2.2.2-beta.1 · Explorateur — Project files and workspace UI

**Status · Local Windows candidate.** [Verification](#local-verification) · [Sprint index](../README.md) · [Atelier resource browser](WORKSPACE-AND-RESOURCES.md#folder-tree-and-libraries) · [Accueil](HOME-AND-STAGE.md)

**Demonstrable result.** Browse a nested project folder in the left panel, preview two files in one reusable tab, keep one file open in a dedicated tab, then return to the same shot and frame.

## Design direction

Keep the dark studio style, the blue selection accent, the existing controls and the compact toolbar. Improve alignment, hierarchy and discoverability within the Rust and egui workspace. Use the same dimensions, labels and interaction states wherever a control performs the same action. Review the complete path from Home to Carte to the stage at normal, narrow and high-DPI sizes.

## Tabs

- Give each tab one continuous surface. Align the name, close button and neighbouring **+** on the same row and use consistent tab heights, icon target sizes and padding. Use blue for the whole active tab and a quieter neutral surface for inactive tabs. Keep the **×** inside the tab with its own hit target. Its neutral glyph turns red on hover or focus, with readable contrast against the tab.
- Keep the **+** visible at the end of the bar when the list scrolls. Leave it on the common baseline and keep its existing Home action. Reserve the close-button space in idle and hover states, truncate long labels before the button, and show the full name on hover. Keep the existing distinction between an open project, a reusable resource preview and a dedicated file tab.
- A click on a title activates the tab. A click on its **×** only requests closure of that tab through the existing session rules. Preserve navigation history and identify the focused tab when switching by keyboard. Check an active map, an inactive project with a long title and a file preview in the same bar.

## Carte side panels

- Give **Lieux et prises** and **Réglages d’export** the same header structure and an explicit **×** with the label **Replier le volet**. Keep the corresponding toolbar buttons discoverable with clear open or closed states and their existing F6 and F7 shortcuts. When collapsed, leave a narrow labelled rail at the corresponding edge of Carte. A click or keyboard activation on the rail restores and pins the panel.
- Try a peek from the collapsed rail after a brief dwell. Keep the preview open while the pointer is over the rail or panel. Let the director pin it with one click and dismiss the preview with Escape. Reveal it over Carte without moving or resizing the map, then close it when the pointer leaves both regions. Skip automatic peek while dragging the map, selecting blocks or working in another modal. Use click to reopen as the baseline if peek interferes with map controls. Reduced motion keeps the same actions without an animated transition.
- Keep collapse and reopen free of project writes and preserve the panel's width, scroll position and current controls. On narrow windows, open one panel at a time and keep both rails reachable. Group the file explorer and the scouting tools as two views on the same left edge of Carte so they share the available width.
- Use a labelled rail as the primary reopen affordance. Keep the **+** reserved for opening another tab. The words **Lieux** and **Réglages** on the edges identify exactly which content will reopen.

## Project explorer

- Add a real left-side file panel in open projects. It can be shown, collapsed or resized. The project is the initial root. A director can explicitly open another local folder. Show its root name, ordinary folders, nested folders and files. Load a directory when expanded. Reuse the Atelier resource readers and keep the existing quick filters available.
- A single click previews a supported file in a reusable tab. **Ouvrir dans un onglet** and double-click keep a dedicated tab. Promote the preview when it already shows that file and focus the existing tab when the file is already open. Use the existing close and focus conventions. Keep project identity, camera, selected actor and playhead when returning to the workspace.
- Start with supported images, audio and Blockbench assets. Reuse their existing previews and import actions. Show file details and **Afficher dans l’Explorateur** when an internal preview is unavailable. Browsing and previewing leave the source and project data intact. Keep reads within the explicitly opened roots and perform scanning and decoding away from the render loop. Show clear loading, empty, missing and unsupported states.
- Keep the panel width and visibility as user preferences. Restore the selected folder and dedicated tabs for the same project when their resources still exist. The reusable preview is transient by default. Keep long directories scrollable and load large lists progressively so selection stays stable.

## Home polish

- Use the red destructive-action hover and focus state for **Retirer de la liste**, with legible text and the existing confirmation. Keep pinning and ordinary navigation neutral. Use the same rule for project and world actions that remove a library entry. The existing tab close hover is the visual reference.
- Keep **Paramètres** in its current place. Group library actions together. Place **Premiers pas** at the right of the top row on wide windows and keep it reachable on narrow windows through wrapping.
- Show the actual running version at the bottom right, in small, legible muted grey. Keep it visible without covering library rows or reserving a tall footer.
- During the same pass, inspect keyboard focus, row hover, long labels and empty states. Give truncated paths a full-path tooltip. When browsing and filtering, show the selected file and retain scroll position. Keep the existing pin action and the existing **+** route to Home.

## Existing owners

The [session bar](../../../native/src/studio/session.rs) owns project tab activation, closure and session history. Reuse its lifecycle for navigation and add dedicated file tabs without duplicating project tabs. The existing Atelier resource browser owns typed previews and imports. The [Carte toolbar](../../../native/src/studio/ui/map_tools.rs) and [Carte workspace](../../../native/src/studio/ui.rs) use the scouting and export states on the same desk. The [scouting panel](../../../native/src/studio/director.rs) renders the left controls. Keep the pinned open state shared across header, rail, toolbar and shortcut. Keep hover preview transient. The Home toolbar and library menus own action placement and labels. The shared UI theme owns hover, focus and destructive feedback. Use the running application's version constant for the footer. Store navigation and layout preferences separately from project data.

## Acceptance on a disposable project

1. Open a project containing two levels of folders, a Blockbench model, a WAV and a PNG. Expand and collapse folders. Preview two files successively, keep one in a dedicated tab, then preview another file. Verify the pinned file remains open. Open it again and verify the existing tab is selected.
2. Return to the stage and verify the camera, selected actor and playhead. Reopen the session and check the folder, dedicated tabs and stage. Remove a referenced file from a disposable fixture and verify a clear missing state and working navigation.
3. Use a large folder and a narrow window. Check responsive scrolling, visible keyboard focus, full-name tooltips and access to **Premiers pas**. Compare French and English labels.
4. On Home, hover and focus **Retirer de la liste**. Confirm the red state, cancel once and then remove a test entry. Verify the underlying folder remains readable. Check that pinning, project reopening and the small version label still work in the installed Windows build.
5. In Carte, inspect a short active tab, a long inactive tab and the **+** at standard and high DPI. Move the pointer between title and close button. Confirm the blue surface, aligned icon centres, red close state and stable geometry. Close an inactive tab and check the active map stays selected. Narrow the window and confirm the **+** remains reachable as the tabs scroll.
6. With a selection drawn on Carte, collapse each panel from its header and reopen it by rail, toolbar and shortcut. Verify the selection, zoom, widths and settings. If using peek, cross an edge while dragging a selection, hover the rail with no button held, move inside the preview and leave it, then repeat and pin it. Verify the map stays fixed throughout the temporary preview. Repeat by keyboard and on a narrow window.


## Local verification

The Windows package is `releases/2.2.2-beta.1-explorateur`.
The root launcher SHA-256 is `FEF0B56B684491A64D379645E691F84CFC934CB1F31F74DDC9E2A8FF1169F7C1`.
The native binary SHA-256 is `0902869E1C7611860754C04F1F85EBE96FCB46E318592F520070D909899F6881`.
The [Réalisation package](../../HANDOFF/2.2.2-beta.md) remains available.

- The packaged launcher opened Home with the version in the footer and **Premiers pas**
  aligned right. It opened the stage of a disposable project with the two folder
  levels and an independent file tab restored from its copied profile.
- The opt-in desktop interaction rehearsal
  `project_explorer_returns_to_the_same_stage` opened a PNG, promoted it to a
  dedicated tab, switched the reusable tab to a WAV and a Blockbench turntable,
  and returned to the stage at the same shot and frame. On restart the dedicated
  tab was present. A removed PNG raised the missing-file state and the stage
  remained accessible.
- The map rails use explicit click or keyboard reopening. Pointer-dwell peek is
  deferred. File tabs support PNG, short PCM WAV and supported Blockbench models.
  Other files show details and the reveal action. The explorer uses the existing
  Stage import path and keeps the Atelier clip library. Physical mixed-DPI review
  and listening on the director's audio device remain open.
