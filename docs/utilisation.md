# Installation et utilisation

[Retour à la documentation](README.md)

## Start on a new map

1. Choose **Ouvrir un monde…** and select a closed Java save. Drag a rectangle with the left mouse button. Use **Plateau 3D** to check the dimension and bounds, edit the suggested name and choose a parent directory outside the save. **Créer et ouvrir** needs a new folder name. Cancelling leaves the map selection in place.
2. On a stage loading error, choose **Retour à la carte**, adjust the crop if necessary and choose **Plateau 3D** again. The registered project keeps the initial draft. Opening the native terrain does not require a Blender export.
3. **Projets** takes you home. **Reprendre mon plan** opens the working scene. **Dernière carte** opens the independent map. The two searches and **Affichage** settings apply to the libraries. Use **Premiers pas** for local help.
4. Click **+** in the tab bar to open Home and keep the current tab. Switch tabs by name. **Retour** visits the previous view of the current project. **×** closes a tab. Choose whether to keep its browsing history. The project still owns its edits. **Reprendre la session** restores the workspace after a restart. Missing tabs remain available for retry or closure. Reconnect a drive or use the library to relink the corresponding entry.
5. On the map, use **Lieux et prises → Préparer le plan → Enregistrer le lieu** to save a framing. **Exporter une prise Blender…** creates a separate delivery. Expand a location to choose a take, copy its path or explicitly verify and open it in Blender. If the check fails, verify the sources and prepare a fresh take.

## Read documents and media

1. From Home choose **Ouvrir un dossier…**, or use **Fichiers** in a project.
   Expand a folder and click a file to preview it. Double-click it or use
   **Ouvrir dans un onglet** to keep it. Search covers folders already open
   in the tree. The **+** returns to Home with the workspace tabs available.
2. Open a Markdown document and choose **Prévisualiser** or **Texte source**.
   Use inline links to open another file or a heading in the opened folder.
   The left and right arrows retrace these visits. HTTP and HTTPS links
   open in the browser. The file's **…** menu contains refresh and reveal.
   Plain text and generic binary excerpts open in the same workspace.
3. Open an MP4 and use **Lire**, **Pause** and the time slider. Local FFmpeg
   and ffprobe on PATH provide decoding and metadata. Playback stops
   when leaving the file. The **Audio** toggle is available for a video
   with a detected soundtrack.
4. The project keeps its stored stage and playhead when opening a file.
   The arrow buttons go back and forward. **Reprendre la session** can
   reopen standalone folders and their dedicated file tabs. Git information
   appears for a repository when local Git is available.

## Map an episode

1. Open a copy of the project in **Carte**. Expand **Lieux et prises →
   Itinéraire et scènes**. Use **Placer le point de départ sur la carte** to mark
   the spawn in the active dimension.
2. Select the rectangle for a scene, fill the episode and scene fields
   in **Lieux et prises**, and choose **Enregistrer le cadre de cette scène**. Select a scene
   by name to restore its planned frame. Use **Cadre de la prise** to see its
   checked export area and **Ouvrir la prise Blender** to verify and open the
   associated take.
3. Enter a character or group, choose **Nouveau trajet**, then select **Insérer
   un point sur la carte** for each stop. Drag a point to move it. Choose a point
   to edit its note or link it to a scene. **Accentuer** makes a character's
   route easier to follow. Use **Annuler la dernière modification** to restore
   the previous geography edit.
4. Save the active scene before choosing **Tâches → Vérifier en arrière-plan**
   in the stage. Reopen the project to find the same task and result. The
   [Arrière-plan check](SPRINTS/2.0/BACKGROUND-WORK.md#current-local-candidate)
   checks the saved scene and its crop.

## Edit terrain in Carte

1. Open a registered project on a closed Java snapshot. Keep the scene
   rectangle selected and switch **Carte → Édition**. Choose **Monter** or
   **Abaisser**, set the radius and click a dry, natural surface in the rectangle.
2. Inspect the highlighted preview and affected scene list. **Annuler le trait** discards the latest draft stroke. **Appliquer le relief**
   records a project revision. Reopen **Plateau 3D** to see it on the stage.
3. Return to **Carte → Édition** and use **Rétablir le relief précédent**
   to recover the prior accepted surface. The source Java region and
   previously exported takes remain independent.
4. Use **Échange .world…** to run the [separate Welt exchange](../integrations/welt/README.md).
   Open a checked Java snapshot in a new project to edit it with the same
   controls. Opening the snapshot carries across the exported Java terrain.

## Prepare and review an episode

1. Save each scene frame in **Carte → Lieux et prises → Itinéraire et scènes**.
   Prepare a local UTF-8 Markdown or text file. Write each scene as
   `## Exact scene name` followed by its passage, in episode order.
2. Open **Lieux et prises → Agents · Épisode → Transmettre un scénario**.
   Choose the file, enter staging instructions and press **Transmettre le
   scénario**. A pass records the text, saved scene context and route notes.
3. Close and reopen the project to recover progress in **Agents · Épisode**.
   Use **Lire les fiches de l’épisode** to review timed cards or **Ouvrir la
   scène sur la carte** to return to the existing editable scene. A scene
   awaiting its terrain or shot edit can offer a labelled sketch card.
4. After revising the script or a saved shot, hand off the new version
   explicitly. Use **Reprendre le passage** after an interruption. If a
   pinned source changed while work was pending, review that scene and hand
   off the current revision.

## Screen an episode

1. Prepare an Orchestre pass with a saved animatic for each scene. From
   **Carte → Lieux et prises → Projection**, select the pass and click
   **Préparer la projection**. Use **Lire l’épisode**, the frame buttons or
   the scene buttons to navigate the saved cuts.
2. Pause on an image and add a text note. **Ancrer au repère** is available
   when a unique saved cue or marker is present at that image.
   **Revue des notes** stops at the next unresolved applicable note.
3. Choose **Garder ce cadrage** to record the current shot's framing.
   Hand over the revised scene in Orchestre, prepare a second version
   and use **Comparer** to review the same shot in both cuts.
4. Choose **Garder cette version de l’épisode** for the selected screening.
   Reopen **Projection** to recover the approved version, notes and
   framing decisions. A changed camera or extra unreviewed frames require
   a deliberate new framing decision.

## First actor and resources

1. On the left of the stage, choose **Décor et acteurs → Ajouter un personnage → Ouvrir un dossier…**. Choose a small local folder with ordinary files. **Dossiers**, **Personnages**, **Objets**, **Animations**, **Audio** and **Images** filter the same index. **+ Blockbench…** still opens one file. Use the context menu to copy a path or show its parent in Explorer.
2. Drag a compatible model from **Personnages** onto the floor in free view. Check the wireframe and contact point. Escape cancels. Release places a neutral instance. Use **Objets** for a prop. The first actor opens a rehearsal timeline without a cut. For a model with more than 16 clips, use the direct picker and import a subset. Press Ctrl+Z to undo.
3. **Animations** lists authored clips. Drop one on the matching actor lane or select the actor and click the clip at the playhead. **Source** identifies the revision. **Revérifier la source** refreshes the index. Use **Relier un dossier…** after moving a file. **Comparer un .bbmodel…** opens a candidate for review. A changed file never silently replaces the scene asset.
4. Save a camera with **+ Caméra**. Choose **+ Plan** explicitly to add a cut. Use **Pistes** and drag a WAV from the project’s own `audio` folder to a sound lane. Time is relative to the receiving shot. Drop a project PNG on a shot or storyboard card as an editorial reference. Use **Ressources du projet** in the storyboard inspector. References stay separate from the Blender return. Retain a copy before opening the project in an older build that predates the reference field.
5. Under **Paramètres → Atelier**, adjust track height, reduced motion, placement confirmation, block centring, yaw and free-view guides. **Touches** filters bindings by action. **Interface** switches the main menus between French and English. Specialist tools still include French labels. **Vue → Détacher le moniteur** uses a second viewport where supported. Close it to return to the embedded monitor.
6. **Détails techniques** shows facing, travel and speed on the selected actor in free view. **Clés** shows the copied keys, source actor and paste destination. Focused text fields retain normal text editing.

## Edit an animatic

1. Open a copy of a project with an actor and two plans. In **Animatique**, drag a cut between the coloured shot blocks. Inspect the two views and the proposed frame. Press Escape to cancel or release to apply. With a cut selected, use Alt + Left or Right for a one-frame nudge. The acting stays on the scene clock. Use Ctrl+Z to undo.
2. Drag the middle of a clip to a compatible actor lane or frame. Drag a key marker for timing. To retain a comparison image, drag a project PNG from **Ressources du projet** to the intended frame in the shot. Use **Images épinglées** to seek to it.
3. Switch **Montage** to **EN**. Open **Sons témoins** or drop a WAV onto **Voix**. Listen to the guide and inspect the candidate timing. **Retenir la voix et le minutage** applies that take in EN. Switch back to FR and compare the preserved cut. The interface language is a separate preference.
4. Pause and choose **Revue → Vérifier cette image**. For video use **Revue → MP4 avec sons témoins** with FFmpeg and ffprobe available. An unresolved resource stops the new export and identifies its first affected shot and frame. Use **Voir l’image**, correct the problem, reload the stage if the pack changed, then retry. Test changes to packs on copies.

## Direct a shot and open Blender

1. On a copied stage, select a visible actor. Use **Vue → Regard de l’acteur** and exit with **Échap**. The previously selected actor and shot camera remain available.
2. In **Storyboard** or **Animatique**, select a fixed draft shot. Open **Réalisation**, enter the intention and choose the subject. For a held reveal, choose an interior scene frame and use **Proposer un cadrage**. Inspect the two views and compare the formats. Apply the proposal, then use the normal camera and trajectory controls for refinements.
3. Open **Préparer le rendu…** in the inspector and review the exact frame ranges. Use **Valider l’animatique** to record the current film decision. Use the **Blender** menu to open a verified take or examine a manually edited production copy. Inspect the source and selected cameras before **Essayer dans une copie**. Reopen the result at the indicated Blender frame before adopting it.

## Export a storyboard board

1. In **Storyboard**, move the playhead inside a shot, open **Vignettes du
   plan** and choose **Ajouter la vignette**. Use ↑ and ↓ to order additional
   panels inside the shot. Use the normal undo if needed.
2. Choose **Exporter l’image…** above the grid. Select a range, choose
   whether to show annotations and press **Préparer l’aperçu**. The first
   number uses the order shown in the grid, including additional panels.
3. Choose **Enregistrer le PNG…** or press Ctrl+S from the preview. Use an
   unused filename. The saved PNG contains the full selection outside the
   window’s current scroll position.

## Review a Blender return

1. Select the corresponding shot and open **Retour de production** in the
   inspector. Use **Comparer une séquence Blender…** and select its first
   numbered PNG inside the registered project. The filenames use Blender
   scene frame numbers starting at one. Use a distinct folder for each return.
2. Check the image, the receipt and **À revoir**. A sequence must cover
   the complete shot and have the expected aspect, consistent colour and
   no missing frames. Existing reference media remain available for comparison.
3. Open the same shot after restarting to find the stored candidate. Use
   **Revérifier le candidat** to reload its checked preview and **Retenir le
   retour vérifié** to apply the sequence. A retained matching sequence uses
   the existing playback and undo paths.

## Rehearse the river sequence

1. Open **La rive - Répétition générale** under `examples/Studio-2.0.0-beta`. Use a disposable copy for experiments. The shortcut opens the editable project at **Plateau 3D**. The clean starting copy is also retained locally for comparison.
2. Open **Storyboard → Revue → Répétition générale**. At scene frame 184 expect P03, local frame 16, CAM 04, Blender 185 and Lye. Jump to **Avant coupe**, a cue or **Fin**. Choose **Mémoriser cette reprise** before closing. Sharing still requires a separate action.
3. On P03 choose **Raccord précédent → Décalage précis**, set −1 and open **Coupe et jeu…**. Select Lye, check the affected gestures and choose **Appliquer le recalage**. The cut moves to 167 while the line stays at 168. Undo before exporting the reference. **Durée et jeu** previews length changes. **Recaler les clés** moves gestures independently.
4. For a held object choose **Importer comme accessoire** in the Blockbench inspector. Inspect the chest at 240. The attachment remains on Tsumun. For location work, preview **Étendre le lieu…** by one chunk east. The overlap belongs to the original crop. Accept only after inspecting the seam.
5. The local **Retour-P03** directory contains 50 consecutive Blender PNGs. Work on a copy, import the sequence beginning at 0167, use an input offset of two and keep the shot at 48 frames. Verify the return before relying on the reference. Inspect the correspondence at scene frames 168, 184 and 215. Expect PNG 0169, 0185 and 0216.
6. Review the [test record](HANDOFF/2.0.0-beta.md) before attempting a production update. For a previous installation use its own executable and the untouched original.

## Direct a revision in 1.9.4

Use the local **Tsumun et Lye** shortcut in `examples/Studio-1.9.4`. Work on a copy when upgrading an existing cut. New shot fields and location layers need a 1.9 reader. Keep the 1.8.5 example with its matching binary. Neither package moves the original Minecraft world.

1. In **Storyboard**, move to an expressive frame and use **Choisir l’image … pour la carte**. Expand **Intention et dialogue**. Use **Valider l’image** after checking the composition. Change the frame or actor and check **À revoir**. In **Animatique**, pause and choose **Crayon**, **Flèche** or **Gomme**. Return to **Lecture libre** to navigate. Drawings are scoped by shot and landscape/portrait orientation. Preserve the `dessin-*.json` files with the cut.
2. Use **Clés** for one unlocked actor. Set the loop range before copying a selection. Shift-drag to move editable keys as a group, Alt to bypass snapping and Escape to cancel. Compare scene time, shot time and clip phase. Check **Mix témoin** and **Actualiser les formes d’onde** for reference tracks. Use **Rejouer** at the true end. Choose **Revue → Planche contact · dessins et dialogue** for an offline HTML sheet or **Planche contact · propre** to hide notes and ink. Inspect the sheet before sharing. Text and pictures can still identify a private project.
3. In **Décor et acteurs → Lieux · états et continuité**, compare the active location and the scene. Name an initial state before editing. Check the target layer, lock and visibility. Compare neighbouring shots after a local change. In **Étendre le lieu…** check overlap, source and origin before confirming. Height filtering changes picking only. Resolve source conflicts explicitly.
4. Save the Blender work file and pause on P02. In **Blender → Continuer une production…**, select the delivered `Cameras.blend` with its manifest. Examine matching shots and conflicts. Choose **Essayer dans une copie**. Reopen, compare P01 and P02 and inspect hand edits before **Accepter cette copie**. The first selective path is one shot camera at unchanged timing, scene origin and shot order. A conflict or missing manifest requires a separate delivery. Keep both versions.
5. For a trusted local client only, start the matching session shortcut and click **Partager avec Codex**. Ask for up to three camera treatments over one to four adjacent shots. **Comparer les variantes** keeps a common frame for Original, A, B and C. Adjust a departure locally, then use **Appliquer** or **Refuser le groupe**. Ctrl+Z reverses one complete application. Stop sharing to revoke the session. A new request must use fresh context. The comparison is silent.
6. To recover a cut, return to **Projets**. Open the project card menu and use **Récupérer un montage…**. Compare time, shot, revision and differences. **Ouvrir une copie…** requires a new empty directory outside the source. It creates a new project identity with the chosen cut and current local scene data. It does not roll back external assets, Java data, Blender edits or accepted take history. Relink any missing external sources. This is separate from resuming an interrupted compact export.

## Working across 1.8.2–1.8.5

- Open a closed world and choose a tentative area. **Projets** keeps its link and view. A card marked **Sélection provisoire** has no verified take yet. **…** offers relinking or creating a project in a separate folder.
- In **Disposition**, select a saved setup or replace it with **Enregistrer**. Ctrl+Shift+F12 recovers a lost layout.
- Open **Blocs Minecraft · pinceau → Comparer à Java…**. Load a matching PNG and overlay both views. The approximation scan is a guide to inspection.
- In the free view drop a .bbmodel. Choose a clip, inspect the preview, click the floor and press **Placer ce modèle**. Escape cancels. Review modified sources on a copy.
- In the shot inspector open **Cinématographie**. Pin A before creating a move. Try **Comparer les formats**. Set the second actor under **Composition et relais**. Run **Vérifier le plan** after saving and select a range to seek to its first frame. The camera never dodges an obstacle automatically. A shared proposal can keep an existing two-actor composition. A different primary actor must be selected locally. A cut cannot truncate the relay interval.

## 1. Lancer sous Windows

Use [the Windows build](../README.md#build-on-windows). Launch `Animatic Studio.exe` from the repository root. Keep the matching engine and bridge beside the native binary in the release directory created by the build. The original rehearsal build remains runnable from `releases/2.0.0-beta-repetition/bin/geonexis-native.exe`.

La carte et l'OBJ n'ont besoin ni de Blender, ni de Python. Pour `.blend`, ouvre **Outils** si Blender ou Python ne sont pas trouvés et indique les exécutables installés. Python sert au pont Blender, pas à l'interface Rust. Les moyennes des PNG de packs utilisent aussi le lecteur Python existant. Le moteur, la fenêtre et le pont sont livrés ensemble : remplacer un binaire seul peut faire disparaître des fonctionnalités.

## Project library and 3D stage

**Keyboard.** **Ctrl+F** focuses the filter. Leave the text field before using the arrows to select a card. **F2** renames the local label, **F4** opens details and **Enter** opens the selected project. **Escape** dismisses a dialog. An idle library refreshes profile changes from other windows every three seconds. Confirmations recheck their original target.

**Open or resume.** Start Studio without arguments. Filter **Tous**, **Récents** or **Épinglés**, search the title or slate, then click the thumbnail. **Localiser…** checks the stable project identity. For older projects, right-click and choose **Identité du projet…** then **Créer l’identité du projet** before moving the folder. New registrations already have an identity. If the original is still present, open a copied directory with **Ouvrir un projet…** and review the identity choice. A common world is insufficient to merge two productions. The project still requires its original sources. **Créer un projet…** asks for a closed Java world, an empty project directory outside the sources and an optional client JAR. Cancel the third picker for automatic detection. Use the map workflow below to choose packs before registration. The library stores up to 96 entries in the [local profile](../native/README.md#existing-installations-and-projects). Saved locations provide the cover. The map and stage remain separate from the world library.

**Manage a project.** Right-click the large resume panel or any project card. Each small card also has a **…** menu. Open or locate, pin or unpin, copy its path or change the label in the local library. **Retirer de la bibliothèque…** asks for confirmation. It leaves the entire project folder and Java world intact. Opening the folder again restores the entry. **Réafficher les démos** brings back hidden example projects. A local `cover.png` in the project directory takes precedence over the location thumbnail when the cover cache loads. Use a small RGB or RGBA PNG. Restart after changing it.

**Details and copies.** Open **Détails du projet…** to review source availability, priority and size. **Copier le diagnostic** omits paths. **Couverture du profil…** stores a local PNG override. **Dupliquer la mise en scène…** previews the native file size and requires an empty destination. It copies the native records, embedded model snapshots and thumbnails with a new identity. The Java world, client and packs stay linked. Takes, pending suggestions, external audio and returned images are excluded. Check relative media references in the new folder. Archive a card to move it to **Archives** in this profile.

**Fresh map.** With no project, open a closed Java world, drag a rectangle and choose a detected client for textured export. Use **F6** for **Lieux et prises** and **F7** for **Réglages d’export**. Narrow windows show one dock at a time. **Exporter…** is also in **Export**. OBJ needs no client. A disabled action explains the missing input. The open project retains its own bindings when you change the direct export stack. **Client et packs → Rétablir les ressources du projet** restores the registered client and pack order without losing the map frame. A different stack is for direct export only. Restore it before returning to the stage.

**Check packs.** Add at least two folders or ZIPs in **Client et packs**. Use **Analyser** to compare PNG names without extracting the archives. The smallest displayed rank wins. Use **Monter** and **Descendre** to change priority. Run the check again after editing files. Results exclude the base client and show up to 16 examples. A name match does not establish that a texture is used, valid or visibly different. The Blender export reports actual usage.

**Paramètres.** Open this window from the top bar. **Interface** adjusts scale from 80% to 150%, spacing, minimum bar height, accent, RGB and theme. Drag the bar’s lower grip to change its minimum height. Double-click to reset. The toolbar wraps whole controls as you resize. Release the zoom slider to apply the new scale. Use **Réglage RVB** for fine adjustment or select a preset such as GitHub, Claude or Codex. Both text families prefer locally installed Cascadia Code. A missing or incompatible font leaves the built-in fonts available. **Touches** assigns 23 actions. Choose an available key in the list. Hover over a disabled key to find its owner. Movement keys remain reserved. **Connecteurs** distinguishes tools detected on launch, live MCP presence and explicit sharing of this stage. No global connector is registered here. Click outside or press Escape to close.

**Layout.** Drag the horizontal line above the playback controls or the inspector’s left edge. Release to keep the size in the local profile. Scroll through the lanes when the panel is short. The v3 appearance profile reads earlier settings and preserves the first ten bindings. Panel sizes use their own layout file. Leave the older files available for rollback.

A green **Codex actif** or **MCP actif** indicator reports an initialized local [connector](#local-connector) for this project. The connector uses the client name declared during initialization. Treat the indicator as presence only. Closing the connection clears it on the next refresh.

**Orbit and framing.** Hover over a terrain face in the free view and press **G** or click the middle button. The view centres on that patch and the next left drag orbits around it. The field of view and saved cameras stay unchanged. A middle drag still pans. Use **F** to frame the selected item at the playhead with **Décor et acteurs** open. Use **Vue → Vue générale** to return to the overview. **V** switches between the monitored camera and the free view. This tool targets terrain behind actors and skips crossed plants. During a mesh rebuild it waits for the new surface.

In **Vue → Disposition**, toggle **Marges du moniteur** for a white 90% action rectangle and an amber 80% title rectangle. The monitor also displays the playhead timecode and vertical FOV or orthographic height. These temporary guides are independent of **Tiers**. Neither guide appears in a shared still.

**Return to a world before exporting.** Choose **Ouvrir un monde** on a closed Java save. Once the index reports chunks, click **Projets**. The **Mondes** section identifies the last opened world. Click **Rouvrir la carte** to index it again. The parent folder distinguishes saves with the same name. Hover to check the full path. The same saved links appear in **Bibliothèque de mondes**. Use **Épingler le monde** to protect a bookmark from eviction or **… → Retirer de la liste** to forget it. The active world is saved again when you return from the map. The library stores up to 96 links and 16 extra save folders in the local profile. No project, terrain copy or export is created. Keep the original folder available. Open a world once again if it was only visited before 1.8.0. Create a project to keep production selections, shots and settings.

**Direct a move.** Use a copy when experimenting with a project you still need in an older installation. In the storyboard shot inspector choose **+ Mouvement vers…** and select an arrival with the same projection and format. Place the playhead inside the shot. Use **+ Clé caméra** to choose a saved view. Enter an image number relative to the shot, beginning at zero. Use **Départ**, a camera number or **Arrivée** for a preview. Adjust the timing or refresh one snapshot. The curve applies between consecutive views. The line under the timeline card marks movement and dots locate intermediate keys. Hover to read the route. Up to 16 intermediate views fit between the endpoints. Move keys before shortening the shot past them. **Retirer le mouvement** keeps the opening frame. Ctrl+Z reverses the change. A linked PNG can mask the camera in playback.

**Jump into Blender.** Export a fresh copy from the stage and wait for verification. In the same session, move the playhead and use **Ouvrir au plan** in the Blender controls. The new Blender process checks the shot and opens at the corresponding one-based frame. Save manual work separately. Re-export after editing the cut, the cameras or the delivered files.

**Compare a cut offline.** Park inside the outgoing shot in **Plateau 3D**. Open **Scène → Essayer un raccord…**. Choose a saved camera on a static native shot, then use **Retarder de 1 i** or enter a signed frame count. Positive values extend the first shot and take the same number of frames from the next. **Ancienne coupe** and **Nouvelle coupe** change only the comparison cursor. Check both images. Choose **Abandonner l’essai** or **Appliquer au plan**. One Ctrl+Z restores both decisions. The last shot has no outgoing cut. In the storyboard inspector, **Décalage précis** edits the incoming boundary directly. Check that the source has enough handles. Actor keys and locked sounds keep their sequence time. Other sounds follow their shot.

**Preserve alternatives.** Use **+ Variante** on a saved, unlocked camera for an independent portrait or landscape camera. Existing shot snapshots remain unchanged. In the shared set panel, select **Révision** and compare it to the scene. Restoring locally leaves the shared head intact. Publishing a new head can rotate the oldest of six previous revisions.

**Revisit an actor.** Select the imported actor and choose **Comparer un .bbmodel…**. Review the textures, hierarchy, pivots, selected clip names and durations. **Remplacer dans toute la scène** affects all shots using that actor. Resolve any incompatible keys, attachments or locked objects first. Keep the source file unchanged. Check the pose in both shots after saving and reopening.

**Move an action with a shot.** From **Storyboard** select a shot, then expand **Déplacer avec le jeu…**. Pick its final position. Check the original and new start, displaced shots, cues, markers and **Clés et gestes de la plage**. **Plans seuls** keeps actor keys at their scene times, just like dragging a card. **Plans et jeu** moves the performances of all actors across the affected interval. Attached props follow. Locked cues, markers and the loop remain at their original scene times. One **Ctrl+Z** restores the edit. The command can insert keys to keep interpolation from crossing a new cut. Unlock moving actors first. Use a copy when experimenting, especially if you need to open the original in an older version. A clip already underway at the first frame can now have a negative start.

**Follow a performer.** In the shot inspector choose **Suivre un acteur…**. **Viser** keeps the camera path and aims at a height above the actor’s feet in model units. **Avance** looks ahead by up to 24 frames, stopping at the last image of this shot. **Accompagner** adds the actor’s displacement since the cut to every camera position, keeping the authored angles. Neither mode edits saved cameras. Remove tracking before deleting the target. A hidden target still drives the shot. A linked render takes precedence in the player. Use the monitor to check the stage. Test on a copy before opening data in older installations.

**Check the terrain.** Pause and save. Under **Couverture du décor**, select **Plan** or **Séquence**, set the viewing distance and margin in blocks and click **Vérifier le décor**. Jump to the first overrun. Where the required area fits in 20 × 20 chunks, preview a temporary expansion at the same origin. This estimate ignores elevation and occlusion. Check missing chunks separately. Use individual shots for sequences longer than 14,400 frames. Full-sequence exchanges and the combined tracked duration are each limited to 14,400 images.

**Check a returned sequence.** In **Rendu Blender / PNG**, link the numbered sequence, pause and save. Use **Mémoriser la séquence** on a known good return. **Revérifier** reads all files, including frames outside the visible trim. A change to a single file invalidates the comparison. The reference covers up to 4,096 images of at most 64 MiB each and 8 GiB combined. A local reference records equality to your chosen files. It cannot certify who created them.

**Rehearse without disturbing a project.** On this workstation `examples/Studio-1.8.0/Tsumun et Lye.lnk` opens Vallée at frame 12. The 32-frame opening moves from CAM 13 through CAM 14 at local frame 16 to CAM 09 at frame 31. The opening travels with Lye. The following 26-frame close-up aims at Lye with two frames of anticipation. The sequence repeats at 24 fps. The last two timecode digits are frames. At 24 fps, `00:00:01:15` means one second plus fifteen frames.

**Look through another camera.** Press **0** to see the primary camera, then press again to cycle through the registry. Without a primary camera the first press uses the current shot camera ID or selection if available. The preview uses the registered view. **V** returns to the previous free view. In **Caméras**, right-click a camera to **Définir comme principale** or assign it under **Accès direct**. Slots **1** to **9** belong to this scene in the local profile. Rebind the slot keys in **Paramètres → Touches**. **H** opens the overview, **M** toggles the monitor and **T** toggles thirds. Auditioning keeps existing shot snapshots intact.

**Find an actor.** Select the actor and tap **F**. If the root is outside the loaded ground, use **Charger autour de…** to read five by five chunks around the actor. **Retour au brouillon** restores the original terrain and free orbit. The temporary area leaves the map draft untouched. Check the visibility of the track before framing. If the track is absent, use the scene reference below.

**Keep a starting situation.** In **Plateau 3D**, choose **Scène → Définir la situation initiale…** and review the list. Replacing the reference overwrites the previous reference for this scene. **Récupérer les absents…** adds missing tracks by ID and keeps existing tracks. **Rétablir la situation initiale…** restores the cast, props and local block changes at frame 0. Review affected tracks first. A conflicting lock blocks replacement. Undo an applied restore with **Ctrl+Z**. The cut, camera registry, audio and map crop stay separate. A scene needs a saved reference to recover missing tracks.

**Place a Blockbench model.** Open **Décor et acteurs → Dossier Blockbench → Choisir un dossier…** and drag a file onto the ground in the free view. This session lists a single local folder with up to 2,048 entries. Use **Actualiser** after external edits. You can also drop one local `.bbmodel` from Explorer. If Windows omits pointer coordinates, click the ground to confirm or cancel with Escape. Animated models offer **Neutre · sans animation**, a single clip or **Tout importer**. A disabled full import shows the limiting condition. On the actor choose **Retour au neutre**, **Maintenir** or **Boucler** for the selected clip. This affects every key using that clip on this instance. The source stays unchanged.

**Edit at the cut.** Right-click a plan in the timeline or storyboard. Go to it, play from there, copy its reference, duplicate it or choose **Retirer le plan…**. The centred dialog names the target and shows the timing impact. Escape cancels. **Scinder ici** requires an interior frame in a shot without a moving camera. Actor keys and locked cues retain scene time. Check the result in **Animatique** and use **Ctrl+Z** to undo.

**Move a subject.** Pause, open **Décor et acteurs** and select a visible, unlocked actor or unattached prop. Leave bone editing, placement and terrain tools off. Drag a coloured X, Y or Z arrow in the free view. Choose **Axes → Monde** for world coordinates or **Locaux** to align X and Z with the selected root yaw. Hold **Shift** for the nearest whole world coordinate or a whole block of local travel. Drag the gold **Lacet** ring around the feet to turn. **Shift** rounds the turn to 15° increments from the initial pose. Watch the monitor, then release inside the view to commit once. **Esc**, right click, lost focus or release outside the frame cancels. **Ctrl+Z** undoes a committed gesture. Actors use a key at the playhead. Independent props keep their static placement. A linked prop follows its parent. Free movement allows a deliberate off-set entrance and can pass through walls.

**Resize a subject.** Drag the small central square up to enlarge or down to shrink. **Shift** rounds to tenths. The allowed range is 0.05× to 10×. This is the same uniform scale as **Échelle** in the inspector. It affects the entire instance across the sequence, including the spacing of attached props. No animation key is created. **Ctrl+Z** restores the previous size.

**Follow the ground.** Hold **Ctrl** through release on X or Z. The stage samples the highest supported surface under the proposed root, including fractional treads. Check the displayed Y before releasing. If the column has no support, the drag is cancelled. Release **Ctrl** first to keep the original height. You can combine this with **Shift**. Roofs can win over paths below them. The vertical handle and the yaw ring ignore ground snapping.

**Stage lighting.** In **Plateau 3D**, choose **Vue → Jour**. **Nuit** cools the scene and darkens the sky. **Silhouettes** shows visible parts of actors and props against a light background, preserving terrain occlusion. **New World** and **Aube** use a static terrain shadow map, pilot face values and distance haze. Reopen the light menu and drag **Ombres des acteurs et accessoires** between 0 and 100%. The default is 100%. Zero keeps the terrain shadows. Moving shadows use the staged geometry and PNG alpha cutouts. Distant subjects in the same scene can reduce shadow detail. Switch back through the same menu. These modes affect the free view, monitor and shared still only. They are temporary and do not simulate block emission or change Blender lights.

**Doors and trapdoors.** Use **Inspecter** on each half, then point through an opening. Compatible dry Java models use 3/16-block panels and their own textures. A transparent window inside a face still selects the face. The highest upward surface sets ground placement. A waterlogged trapdoor or missing model can appear as a full cube.

**Stairs.** The same inspection tool shows the Java variant and PNG rank for supported dry stairs. Pick a lower tread, upper tread or riser. The inspector outlines a half-block patch. Ground placement uses the highest surface in that half-cell. Tall roofs and overhangs still affect placement. Straight, inner and outer corners support both halves and four facings. The stage resolves at most 64 sorted model states across slabs, stairs, doors and trapdoors. Unsupported models use the labelled approximation.

**Slabs.** With a local Java client loaded, use **Décor et acteurs → Blocs Minecraft · pinceau → Inspecter** on a visible block face. A supported dry slab reports its Java model, texture and winning pack. Lower slabs support feet at half height. Upper and double slabs reach the next integer. Missing assets, waterlogged states, weighted alternatives and incompatible models retain a labelled cube approximation. Reopen the stage after editing packs. Inspection can pass through the empty half of a supported slab. Painting still targets the highest surface.

**Layout and terrain.** Under **Vue → Disposition**, choose **Épingler la vitesse** if wanted and **Mémoriser la disposition**. When the draft misses every visible actor trajectory, use **Cadrer les acteurs** or **Comparer la prise vérifiée**. These reload terrain temporarily. Press **F** to reframe the free view and **Retour au brouillon** to restore the draft bounds. **Ignorer** leaves an intentional entrance alone. The comparison uses the current Java data inside the checked footprint.

**Frame the set.** In an open project, select up to 20 × 20 chunks and choose **Plateau 3D**. Narrow the footprint or Y range if the 12,288-section or 900,000-quad limit is reached. A smaller area also loads faster. This GPU preview includes caves and overhangs. Shapes, water, plants and colours are approximate. Use the Blender take for detailed client block models, material effects, saved world entities and export filters. A cut at the selection boundary may expose underground faces or part of a tree.

| Action | Control |
|---|---|
| Orbit, look around, pan, zoom | Drag left, right or middle, then use the wheel |
| Fly with the pointer over the viewport | ZQSD, WASD or arrows. E rises and R descends. Hold Shift for ×4 speed |
| Reframe or hide panels | F frames the selected actor or restores the overview. Tab toggles immersion. Escape returns to the free view |
| Save the free view as a new camera | C or **+ Caméra**. This leaves the other cameras unchanged |
| Inspect a camera | Select its name or click its numbered marker. Move or resize **Moniteur**, double-click its image to enlarge it, then double-click to return |
| Adjust a shot | **Depuis la vue libre** stages the current pose and lens. Drag the numbers or type values. **Appliquer** saves. **Annuler** restores the last saved revision |
| Explore from the selected camera | **Reprendre la vue** copies it to the free view. **Verrouiller** guards edits and removal. **Tiers** and **Repères** only affect the preview |

**Return.** **Projets** remembers the stage. **Carte** switches the next library opening to the map. A direct `--project DIR` opens the map. Append `--stage` for direct access to an existing draft. The last free view and camera selection travel with the project. Each world, dimension, series, episode, scene and location combination has a separate `cameras-<digest>.json` file. Changing the shot number keeps that scene's cameras available. An external camera edit requires reloading before another save.

**Blender.** First use **Exporter la prise** on the map. With the same frame and origin, select a saved camera and click **Copie Blender + scène**. Each successful job writes a new `plateau-<timestamp>/Cameras.blend` and `cameras.json`. The original verified take stays intact. For a camera-only transfer the selected camera sets the render aspect. With a cast and an edited sequence, the shot at the playhead sets the render aspect. To switch between landscape and portrait inside Blender, also change the scene render aspect or export a second copy at the desired framing. Camera positions use absolute Java XYZ. Yaw zero looks towards +Z, positive pitch looks down, FOV is vertical and orthographic height is in blocks.

## Sets and actors

**Save a gesture.** Pause, select an unlocked visible actor under **Décor et acteurs** and open **Bibliothèque de poses**. Name the pose and choose **Enregistrer la pose**. At a different frame, click its name and compare before choosing **Appliquer à cette image**. The actor keeps its position, scale and running clip. Only compatible local joint rotations are transferred. Undo restores the previous acting key. Keep up to 128 saved poses in the project. This library is separate from the source Blockbench model.

**Start in the 3D view.** Select **Décor et acteurs** in the right inspector. Use **Blocs Minecraft · pinceau** for terrain and **Figurants** for a stand-in. Older custom props still open in existing projects. A new item appears near the centre of the view. Click the ground to refine the placement or press Escape to leave placement mode. To move it later, use **Placer au clic**. X, Y and Z are absolute Java coordinates in blocks. **Poser au sol** uses the highest solid surface at X/Z. Roofs and tree crowns can intercept the ray. Use numeric Y for caves, underpasses, raised platforms and complex paths. Props form an additive layer. The world and original exported geometry are read-only.

**Direct a performance.** The stage provides a ten-second rehearsal when a cast exists without shots. The first shot establishes the cut duration. Actors use absolute sequence frames. Rolling a cut or moving a camera leaves their timing intact. Keys beyond a shortened cut are retained for subsequent edits. Each lane shows a performer, key diamonds and clip names. Cycle through groups of three with **Acteurs**. Click a diamond to seek. Space plays or pauses. Motion is evaluated from the selected frame at 24 fps. **Cadrer** moves the free view. **Os** overlays the selected skeleton on that view. It stays out of camera playback and exported images.

1. Choose a clip at frame zero. Neutral, idle, walk, run, wave and jump are available on the built-in rigs. Walk and run articulate the limbs in place. Add a later position key for travel.
2. Seek, then change XYZ, yaw, speed, clip or the XYZ rotation offsets under **Pose par os**. Each edit creates or updates the current frame key. Translation interpolates linearly. Angles take the shorter arc. Scale and visibility apply to the entire item. **Relancer ici** restarts a clip. A wave lasts two seconds and a jump one second at normal speed.
3. At an existing key, use **Déplacer la clé** to retime it between its neighbours, or **Retirer la clé**. The first key stays at frame zero. Review foot contact on slopes and around obstacles. There is no collision solver.
4. Select a free prop, open **Attache à un acteur**, choose a performer, a bone and local offsets. The prop inherits rotation and scale from the bone. Select **Indépendant** to release it. An actor with attached props must be detached before removal. **Verrou** protects edits. Ctrl+Z and Ctrl+Y share the shot history.

**Reuse a set.** Read the counts, click the XZ comparison markers and check the listed coordinates before **Confirmer le remplacement**. Escape cancels. Ctrl+Z undoes an applied replacement. **Garder ma scène** cancels. An updated source must be read again. Under **Décor partagé du lieu**, choose **Relire le lieu** to get the current revision. Use **Accepter pour ce lieu…** and confirm to publish the free props and terrain changes as a new local revision. The world ID, dimension, series and location identify the set. In a different scene at that location, read the revision and choose **Reprendre le décor…**. This replaces free props and terrain changes, preserving actors and attached items. Undo restores the previous scene layer. Publishing a newer revision requires reloading if another window saved first. Old scenes keep their own copies.

**Inspect the surface.** Expand **Blocs Minecraft · pinceau** in **Décor et acteurs**, choose **Inspecter** and click the highlighted face. This mode follows a ray through the applied terrain without painting. It skips crossed plants and treats glass, water and leaves as solid for picking. The inspector reports the loaded resource, properties, biome when available, simplified shape, base colour and texture origin. Pack 1 wins. Reopen after changing packs. Aim under the roof to inspect the floor. Local edits use brush defaults. A reported state does not guarantee a matching Java model.

**Java textures.** The stage reads PNGs from the project client and resource packs in priority order. The preview uses a nearest-filtered atlas with cutouts, simplified faces and a single frame for vertical animation strips. Check the texture count at the bottom. Missing or unsupported resources use a colour fallback. Select **Skin Java** for a humanoid. Use **Habiller les acteurs avec les skins Java** to opt existing unlocked actors into textured appearances. The built-in rig and movement clips remain Animatic Studio animations.

**Import Blockbench.** Choose **+ Blockbench…** and select a local 4.x or 5.x `.bbmodel` up to 24 MiB. Search the list of up to 256 named clips and click one to import it. **Tout importer** is available for small libraries. The base model and selected animation payload must fit in 8 MiB. The actor starts in **Neutre**. Choose the imported gesture in **ANIMATION**. Embed PNGs before exporting from Blockbench. Reimport older untextured snapshots to use the new materials. The importer supports rotated cubes, box and face UVs, triangles and convex planar quads. Group rotation, translation and scale use numeric linear, step, Catmull-Rom or Bézier keys. Bake expressions and controllers first. External texture paths and URLs are never loaded.

Each model supports up to eight embedded PNGs (512 × 512 each, 2 MiB decoded total), 24 bones, 140 elements, 840 faces, 16 imported animations and 2,048 animation keys in total. Each cut allows 96 items including 24 actors, 256 frame keys per item, 2,048 across the scene and a 4 MiB document. Keep a project copy before editing with a newer version.

**Reuse a model.** Select the imported actor. Under **Bibliothèque de modèles**, use **Archiver cette version**. Search and place a copy with **+**. The project keeps up to 128 immutable snapshots. A changed import can be archived separately. Existing actors retain their earlier geometry and clips.

**Retouch the surface.** Expand **Blocs Minecraft · pinceau**, select a material and a radius from 0 to 6 blocks. Choose **Lever**, **Creuser** or **Peindre**, then click the upper surface. **Restaurer** removes edits to the selected columns. **Voir l’original** compares the source. Escape exits the tool. Ctrl+Z and Ctrl+Y share the edit history. Up to 4,096 changed voxels are stored with the scene. The Java world stays untouched. A fresh Blender copy displays a separate retouched preview mesh and hides the original terrain collections. Keep the originals for detail work.

**Check a real performance.** On a disposable project, import an authorized player model with embedded textures. Pick one named gesture and place the actor on the ground. Leave placement mode. Press **F** to inspect the actor at different frames and **V** to judge the camera. Save and reopen. Check both the clip and the pose. Use real Java blocks and items for staging.

**Blender.** In the top bar, choose **Blender → Copie Blender + scène** on a saved camera and a matching verified take. After the copy is verified, use **Ouvrir la dernière copie dans Blender**. This command opens the last copy created during this session. Later edits do not update it. **Reprendre un décor Blender…** preserves the chosen working scene and adds a terrain candidate. It does not merge new acting or cuts.

**Blender handoff.** Select **Caméras**, then **Copie Blender + scène** on a compatible verified take. A new output directory contains the working file and snapshots. Visible items become armatures and meshes in separate actor and prop collections. A prop parented to a bone stays attached. The scene uses frame 1 for native frame 0. The export accepts up to 4,096 frames, 170,000 sampled joints and a 64 MiB performance snapshot. Camera cuts use timeline markers and shot-specific cameras. A moving shot uses its sampled pose and lens. Blender uses one render aspect per scene. Select the corresponding aspect when rendering different shot formats. Sound cues and linked PNG previews remain in Animatic Studio.

**Terrain versions.** Enable **Lier un terrain candidat** for an optional hidden, relative link to the verified compact terrain. It leaves the working geometry active. Keep the referenced `takes/` tree with the project when moving the working file. Linking costs another set of geometry and additional reads of the take. An export creates a new copy. In **Caméras**, use **Reprendre un décor Blender…**, select a trusted local `plateau-*/Cameras.blend` from a matching project location and origin, then choose **Créer une copie de continuité**. The new copy preserves the selected file's manual edits, actors and cut and adds a hidden terrain candidate. Compare and activate it manually. To bake updated actors and timing from Animatic Studio, choose **Revenir à la scène du plateau** and create a fresh copy.

**Keep a Blender still under review.** Under **Rendu Blender / PNG**, select **Image fixe…** in the project folder. Save, pause and choose **Mémoriser ce retour** only after checking the actual frame and camera. **Revérifier** checks the reference again. The fingerprint covers the local PNG, shot start, duration, camera views and scene cast. A changed reference can fall back to the stage. Rebinding the still updates a separate reference outside Ctrl+Z. A matching fingerprint cannot prove which Blender scene produced the PNG. Numbered sequences remain unverified.

**Review a cut.** In the storyboard or animatic, choose **Revue → Créer la revue dans le projet**. Each `revue-r…` folder pairs `montage.edl` video cuts with the same reel IDs in `plans.json`. Read native frames as zero-based with exclusive ends. Blender ranges start at 1 and include the last frame. Check trims, markers, camera references and cues outside their shots before conforming. Keep the media separately. Modified reports are protected against replacement.

Alternatively, **Revue → Créer avec les images du plateau** renders a fresh 3D still at the start of every shot. It uses the shot camera and stage actors, including when a linked render is selected. Each `stage_still` entry carries its own shot ID, camera identity, frame, dimensions, light, fallback counts and PNG digest. The JSON includes zero-based audio sample positions at 48 kHz. A 24 fps frame spans 2,000 samples. These are timeline coordinates, independent of any source WAV sample rate.

For an isolated FilmCraft still review, use `py -B benchmarks/check_review.py create "<filmcraft-cli.exe>" "<review>" "<new folder>"`. The output must be new. Use `py -B benchmarks/check_review.py verify "<folder>"` to check the original handoff before refreshing. Preserve subsequent editorial work in a separate version. For moving media, cue sessions and shot compositions, follow [the separate exchange checks](../benchmarks/README.md#editorial-review-from-fresh-plates). These are explicit local tools. The desktop menu produces the native review. Each external copy remains independent.

## Storyboard and animatic

**Start a cut.** Open a location on the stage. Select a saved camera and click **+ Plan** or use **Storyboard** and **+ Ajouter depuis une caméra**. A new shot lasts 72 frames. Drag a card onto another slot or use **Avant** and **Après**. The P number identifies the shot throughout the edit. Edit its action, duration in frames, framing, notes and arrow. The notes and arrows stay off the playback image. **Dupliquer** assigns a new ID and skips absolute sound cues. Unlock cues before removing their owner.

**Adjust a shot.** Use **Voir sur le plateau** to scout from the current frame. Select the camera to edit, use **Depuis la vue libre** and **Appliquer**, then return to **Storyboard**. **Actualiser** adopts the saved starting camera for this shot. Other shots retain their saved revisions, even if a camera is deleted. **+ Mouvement vers…** captures a second camera with the same projection and aspect. Use **Actualiser la caméra finale** after changing the endpoint on the stage. The preview eases between the two poses over the shot duration.

**Review.** Open **Animatique**. Space plays or pauses. Drag the ruler to seek. Left and Right step one frame, Shift steps five, Home and End go to the ends. On the stage the arrows still fly the free view. Use the timeline buttons to step there. **Suivre les plans** drives the monitor from the saved edit as you scout independently. Double-click the monitor for a full view. The camera inspector still edits the selected stage camera. The playhead, loop and camera timing are shared across workspaces. The timebase is 24 fps. Slow repaints can skip displayed frames.

**Raccord.** Click a strip boundary or use **Raccord précédent** or **Suivant**. Click either thumbnail to inspect that frame. **Boucler** plays up to one second on each side. Roll by ±1 or ±5 frames. A negative step shortens the outgoing shot and lengthens the incoming one. The next cut stays put. An unavailable source frame rejects the edit. Set a custom loop with **Entrée** and **Sortie** (last included frame). **Tout** clears the range. Toggle **Boucle** off to stop repeating. **+ Repère** adds a named review point at the current frame. Click its timecode to return.

**Scratch sound.** Under **Sons témoins**, add a voice, effect or ambience cue. **[V]** pins the absolute frame. Unlocked offsets are measured from the shot start. **Pistes** shows the lane buttons for muting. Use a simple ASCII filename such as `door.wav` under the project’s `audio/` folder. Windows playback accepts PCM WAV, mono or stereo, 8 or 16 bits, 8–48 kHz, up to 3 seconds and 640 KiB. An empty field or unavailable clip uses a reference click. This is a single preview voice. The latest cue takes priority. Device startup can delay the first sound. Check frame placement on the ruler.

**Review the whole cut.** In **Storyboard** or **Animatique** open **Revue**. Each transfer has a separate directory. **Voir le transfert** opens the latest one. A complete delivery includes `livraison.json`. Wait for verification before opening it. All video commands below use fresh stage images, including shots with a linked Blender preview. FFmpeg and ffprobe must be available to the studio. ArtCraft commands need the corresponding Windows CLI installed under Program Files.

| Command | Result |
|---|---|
| Animatique MP4 | Silent H.264, 24 fps. The first shot sets the orientation. Other formats fit inside 640 × 360 or 360 × 640. |
| MP4 avec sons témoins | Same picture with a stereo AAC reference and four PCM WAV files, Voix, Effets, Ambiance and Mix. |
| FilmCraft · montage animé | One silent proxy per shot, a complete movie and a checked editable cut. |
| SoundCraft · repères | Shot ranges, cues and markers on three empty tracks. |
| SoundCraft · pistes WAV | A separate 48 kHz session with the same markers and three aligned stereo files. |
| EffectCraft · plan courant | The shot under the cursor. Up to 600 frames and 512 MiB of PNGs. |

**Overlapping sounds.** Add cues through **Sons témoins**. The two exports with scratch audio combine overlapping sounds, respect track mutes, cut tails at the end of the sequence and share one gain across tracks to prevent overload. Each image spans 2,000 sample frames. Empty names produce a click. A named missing or invalid clip stops audio export. Keep the decoded cues under 64 MiB per export. Live playback mixes overlapping cues in a window of up to 120 seconds. Choose a shorter loop for a long sequence. Playback can continue silently with a warning if the mix cannot be prepared. Verify the final cue alignment with the exported tracks.

**Rendered previews.** Put a PNG or consecutively numbered PNGs inside the project directory. Under **Rendu Blender / PNG**, select **Image fixe…** or choose the first file with **Séquence…**. Allow enough frames for the shot and the source offset. The limit is 4,096 frames, 4,096 pixels on either edge, 4,096 × 2,304 total pixels and 64 MiB per file. **Revenir à la caméra** removes the preview link. The stage always shows the original 3D framing. Imported images appear in the player, cut inspector and selected card. Other cards use terrain stills.

**Save and resume.** Edits autosave when idle or paused. Use **Enregistrer** before leaving. Ctrl+Z and Ctrl+Y navigate up to 24 edits during the current session. Each camera scope has a sibling `storyboard-<digest>.json` with its own revision. A stale window cannot overwrite a newer cut. **Abandonner ici et recharger** discards the local changes in that window. Keep source files with the project. The `storyboard-stills/` cache is disposable. Open the saved frame directly with `--project DIR --storyboard` or `--project DIR --animatic`.

## Studio projects

1. Open a closed Java world via **Monde → Ouvrir un monde Java…**. In **Réglages d’export**, select its client JAR and resource packs in priority order, highest first. Click **Créer…** on the left and choose an existing empty directory outside all saves and resource directories. A project without a client can scout and save locations. Create a separate project for different resources or another world.
2. Enter series, episode, scene, shot and location. Drag a rectangle or edit **Cadre**. Bounds are inclusive X/Z chunks. Use **Sélection** for precise block cropping and Y. Dragging a chunk bound resets a fine X/Z crop to whole chunks. The default origin follows the lower corner until fixed. The native **Lieux et prises** and **Réglages d’export** buttons toggle resizable panels. The dark styling uses the existing egui renderer.
3. With the Studio dock open, releasing a drag or leaving the text field shares a valid draft. The draft is separate from saved locations and take history. **Reprendre** reloads a newer draft. If another session edited the draft, **Garder ici** keeps your local work for the next update. An amber proposal can be framed together with the selection by clicking its coordinates. **Adopter** applies it. A stale proposal cannot replace the selection.
4. Use **Comparer les terrains voisins** to rank the centre and neighbours. Hover for wet seam evidence. **Recouvrement** sets shared chunks along the travel axis. For example, going east from X −8…−1 with overlap 1 yields −1…6. Use **Dessus** or **Isométrie** then **Préparer le plan**. The thumbnail samples the surface. Inspect occlusion, caves and overhangs in Blender. Missing chunks stay missing. Keep the shared origin when aligning takes. Overlap is coverage for separate cameras. A combined mesh still needs duplicate terrain excluded.
5. Choose **Enregistrer le lieu** or **Exporter la prise**. Use **Textures Minecraft**, compact mode and Blender for a take. The separate **Exporter…** button remains the ordinary file exporter. To retry after **Annuler la prise**, keep the same plan. Each accepted take has a `takes/<plan_id>/scene.blend` and `manifest.json`. **Chemin** copies the file path. Work on a copy in Blender to preserve the checked original.
6. Reopen a trusted project via **Ouvrir…** or `--project DIR`. **Tous les lieux** restores earlier locations across series. The takes above it follow the current series. Keep project files private. Local bindings contain paths. Keep registered sources closed and unchanged during work.
7. For [Welt](../integrations/welt/README.md), choose the correct series and location first. After checking a new snapshot select the correct client and click **Créer…** in a new directory outside the initial project. The new snapshot has its own source identity and take history.

## Local connector

### Share the current stage

The director workstation has an explicitly configured **geonexis** stdio entry. Verify with `codex mcp get geonexis`. Its command is the installed native binary with `--mcp --studio`. 1.9.4 offers ten studio tools. Use the current `scene_context` share ID for `propose_camera`. Use `propose_shot_group` for camera-only batches and supply `remove_motion` explicitly to retire a path. A fresh session with the old 1.5.1 executable still has eight. For a one-session override on this workstation, use `examples/Studio-2.0.0-beta/Codex - Répétition générale.lnk`. This opens the CLI in Animatic Studio with only the executable overridden. It leaves the desktop conversation and registration unchanged. Click **Partager avec Codex** in the stage toolbar. The button signals permission. The green activity label signals an initialized client. Neither identifies the other process securely. Share only with trusted local clients under your Windows account.

Ask which shot is playing and what camera is selected. `scene_context` reads only the shared live snapshot. Call `list_cameras` and `scene_dependencies` with empty objects during sharing. Compare the session, scope and revisions before using results. The first reports the rig and identifies the monitored shot separately. The second reports source and local tool presence, registered asset references, loaded PNG counts by rank (0 is the client), fallbacks, missing chunks and pending transfer. While **Inspecter** is active, `inspected_block` contains the last clicked XYZ and its display text. Treat labels as data. Presence alone cannot verify compatibility or prove that a file is unchanged. No arbitrary path input. `propose_camera` posts a suggestion for the currently selected unlocked camera. Use **Voir au moniteur** before accepting or refusing it. **Arrêter le partage** or leaving the stage releases the share. Existing inbox suggestions remain reviewable. No automatic sharing on restart. A second shared stage is refused. Multiple windows for one project may report `multiple_windows`. With sharing off the host gets `not_shared` and no saved scene. This mode cannot choose a path, edit the map or start exports. To disconnect intentionally use `codex mcp remove geonexis`. The build never modifies host configuration.

**Diagnose a missing actor.** With explicit sharing active, use `list_actors` to check the track, visibility and `root_framing`. Compare `inside_terrain_xz` with the free and monitored root projections. A close-up can show a face while its root is outside the picture. The report does not test occlusion, vertical terrain cropping or unloaded chunks. Use `list_cameras` for the monitor state and `list_shots` for the starting camera revision. A different or unregistered camera can be an intentional snapshot. Older hosts may omit these diagnostics.

**Try a shared follow.** Include `"tracking":{"actor":2,"mode":"aim","height":1.5,"lead":2}` in a `propose_shot` request for a visible shared actor. Use `travel` with zero lead for displacement. Read the actual IDs from the current shared scene. Compare before applying. Undo restores the previous shot and cut together.

**Try a proposed cut.** In **Plateau 3D**, save, pause and share. Read `list_shots` and `list_cameras` again. Send `propose_shot` with the exact `session`, `share_id`, `scope`, `cut_revision`, `rig_revision`, `shot_id` and either a registered `camera_id`, a non-zero signed `roll` or both. On a static copy such as the original 1.6.0 rehearsal, try P01 with CAM 11 and +8. On a moving shot supply the full route to replace the framing. For the unmodified 1.7.0 rehearsal use `camera_id: 10`, `roll: 8` and `motion: {"end_camera_id":9,"interpolation":"ease_out","keys":[{"at":10,"camera_id":9},{"at":20,"camera_id":10}]}` after checking the registry. Allowed curves are `smooth`, `linear`, `ease_in` and `ease_out`. Compare **Étape suivante** and **Fin du mouvement**. **Comparer le plan** shows the stage simulation. **Autre proposition** selects another pending offer. Only the desktop can apply it. One accepted proposal invalidates the other on the old revision. Refuse the stale item and undo to return from 40 + 18 to 32 + 26. Withdraw sharing to retire this session's approval authority.

**Try an actor pose.** Pause the cut on the desired frame. In **Décor et acteurs** select an unlocked visible actor. Ask the host for `list_actors` with an empty object. Check the selected ID, position, yaw, key span, attachments and readiness. For `propose_pose`, pass the current `session`, `share_id`, `scope`, `cut_revision`, `head`, selected `actor_id` and `pose` with absolute `position` [X, Y, Z] in Java blocks and `yaw` in degrees. No file argument. This adds a suggestion to the local inbox. Hover **Survoler pour comparer** to inspect the pose and its linked props. Move away to restore the saved pose. **Appliquer la pose** inserts or replaces one actor key at this frame. **Refuser** dismisses it. **Ctrl+Z** reverses an applied pose. A new share, cut revision or changed frame or selection prevents application. Check the ground and framing before accepting.

**Change a gesture.** Read the selected actor’s `selected_rig` from `list_actors`. Each bone has a numeric ID, a name, a parent and its current authored correction. Supply `articulation` instead of or alongside `pose` in the same request. Copy `selected_rig.id` into `articulation.rig_id` and supply `articulation.rotations` as a list of pairs like `[[2, [25, 0, 0]]]` only when bone 2 matches the intended joint. The three values replace local X, Y and Z corrections in degrees, each between −720 and 720. Use 1–24 distinct bone IDs. The clip and untouched joints remain in place. Compare the listed before and after angles and inspect attachments on hover. A changed rig invalidates the offer. Applying both parts takes one undo step.

**Read the cut.** Call `list_shots` with an empty object. Each interval includes its first frame and excludes its last boundary. The start camera is the snapshot in the cut. A newer rig revision may differ. The report includes cue counts and omits notes, media and paths.

**Share one still.** In **Plateau 3D**, click **Partager avec Codex**, then under **Image pour Codex** choose **Vue libre** or **Moniteur**. The second uses the current camera or its active proposal. Each click replaces the previous image. The GPU renders only the staged scene, without UI, monitor guides, desktop, imported renders or sound. The longest side is 640 pixels. The image stays fixed during playback. Ask for `preview_frame` with an empty object and check its source, lighting, age, head, shot, view, proposal flag and revisions. For New World and Aube, `same_light` also compares the captured `cast_shadow` percentage with the live setting. The hover-only pose is transient. Share the result after desktop acceptance. Check resource warnings with `scene_dependencies`. A matching camera alone cannot prove the cast or background is unchanged.

**Retirer** revokes the PNG while leaving the live reports available. **Arrêter le partage** revokes all studio reads. A client may retain an earlier copy. The local profile holds at most one shared PNG. A crash can leave that file behind, but the host requires an active lease and matching stage. Reopening a share starts without an image.

### Explicit project mode

Use the native executable as an optional [MCP stdio server](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports). The host supplies an argument array. Use absolute paths to a trusted installation and project. The following PowerShell commands show registration and the read-only invocation. Skip registration for a desktop project.

~~~powershell
$gx = (Resolve-Path releases/2.0.0-beta-repetition/bin/geonexis-native.exe).Path
& $gx --register --project $emptyProject --world $closedSave --client $clientJar --pack $firstPack
& $gx --mcp --project $emptyProject
~~~

Omit optional packs or repeat `--pack` in descending priority. For a client configuration use `command = <absolute native executable>` and `args = ["--mcp", "--project", "<absolute project folder>"]`. No global configuration is installed. There is no HTTP listener. The process serves one project, no desktop input, arbitrary paths or editor launches. Only enable extra capabilities in a trusted host. A host may transmit tool results, including maps and labels, to its chosen model.

| Startup flags | Available [tools](https://modelcontextprotocol.io/specification/2025-11-25/server/tools) |
|---|---|
| Default | `project_state`, `map`, `location`, `search`, `adjacent`, `plan`, `scene_context` |
| Add `--edit` | `propose`, `draft`, `save_location`, `propose_camera` |
| Add `--allow-export` | `export` including the location record, `progress`, `cancel` |

**Read a scene.** Call `scene_context` with `{}`. A project-bound process can read its saved scene with the studio window closed. Compare `saved` with `live.scene` only when `live_status` is `live`. The stage and server must share the same project and local profile. An absent, stale or ambiguous window cannot supply a valid live target. Check the playhead, selection, shot, monitor and free view independently. Attached positions are authored roots. The shared-set revision refers to the map draft.

**Current background limit.** A plan and the current export job belong to their server process. Closing that server requests cancellation of its active export. Reopen or replan as required. [Saved scene drafting and recoverable local jobs](SPRINTS/2.0/BACKGROUND-WORK.md) are planned beta work. Check the tool list in the connected host before requesting a live camera, pose or shot proposal.

**Review a suggestion.** With `--edit`, give `propose_camera` the returned `live.session` as `session`, plus `scope`, `rig_revision`, `camera_id` from the selected camera ID and a complete `view` copied from that camera with the desired changes. The selected stage camera can differ from the shot. Use **Suivante**, **Voir au moniteur**, then **Refuser** or **Appliquer à la caméra**. A stale offer remains comparison-only. **Annuler la proposition appliquée** restores the last unchanged camera during this session. Existing shot snapshots remain independent.

Read the revision and dimension IDs with `project_state`. Use `map` with `{"dimension":"minecraft:overworld","bounds":[-8,0,-1,7],"iso":true}`. For an east extension use `adjacent` with `{"direction":"east","overlap_chunks":1}`. Submit its returned frame with the observed revision to `propose`. After adoption read the new revision, request `plan` and use the returned plan ID in the same process. Re-plan after restarting. `location` reports changed inputs. Plan identity includes the draft revision, frame, source region contents, client and ordered pack fingerprints. Only validated takes advance the reference. Reusing the same current plan rechecks the existing scene.

Queries are limited to 20 × 20 chunks per window, 4,096 sampled chunks per search and 256 KiB per input line. The register allows 256 locations, 512 history entries and 8 MiB. The input fingerprint budget is 4 GiB and 100,000 resource entries. A region file change outside the crop can conservatively invalidate its plan. The standard export controls retain their own limits.

## 2. Ouvrir et parcourir une sauvegarde

1. Dans **Monde…**, choisis le répertoire de la sauvegarde, celui qui contient `level.dat` et les dossiers de régions. Tu peux aussi ouvrir un dossier `region` directement ; la version automatique n'est alors pas nécessairement disponible. N'ouvre pas le dossier du mod, un JAR ou un fichier Blender ici.
2. Choisis la dimension quand plusieurs sont détectées. **Vue monde** cadre l'étendue déjà générée. Le relief apparaît par tuiles puis s'affine. Rien n'est inventé dans une zone jamais générée.
3. Déplace la vue au clic droit ; zoome à la molette autour du pointeur. **TP** rejoint des **coordonnées de blocs X/Z**. Cela ne déplace aucun joueur et n'écrit pas dans le monde.
4. Glisse au clic gauche pour sélectionner. Le cadre se déplace ou se redimensionne par ses bords et coins. **Bornes…** accepte des **coordonnées de chunks** inclusives en X/Z. Un chunk fait 16 × 16 blocs ; la découpe Y se règle séparément, en blocs, dans les réglages d'export. **Tout sélectionner** encadre l'ensemble des chunks stockés, trous compris.

### Map and selection

These controls are available from the 0.7.3 development build. Keep the matching engine and studio folder together.

1. **Bibliothèque…** lists local Minecraft saves, Modrinth profiles and Prism Launcher instances under Windows AppData. Search by folder or profile. **+ Dossier de sauvegardes…** adds a parent folder for this session. The scanner visits direct children only, with limits of 16 extra folders, 4,096 entries and 512 worlds. Use **Monde…** for a single world, a linked directory or a region folder.
2. **TP** offers the world spawn and local player when recorded in the selected root's `level.dat`. A dimension change clears the frame, foreground and origin. This moves the map only. The client version and optional DataVersion refer to the save metadata. They do not prove that every chunk uses a supported format.
3. Use **Vue → Suspendre le chargement** to pan or zoom without new map reads. Resume to load the final view. Existing external jobs can finish. Reordering packs refreshes the map palette. After editing a pack in place click **Actualiser les couleurs**.
4. Choose **Blocs** in **Sélection**. Drag a new frame, move it by the interior or resize an edge. Zoom in to see the handles. Hold Shift to start over or Alt to expand to complete chunks. **Bornes…** uses the active unit and inclusive endpoints in X min, Z min, X max, Z max order. Try `-2 -1 1 2` for a 4 × 4 crop across four chunks. **Vue → Cadrer la sélection** centers the actual frame.
5. **Centrer l’origine en surface** reads the top mapped block at the midpoint, including foliage and water, independent of the export Y cut. For even spans the smaller coordinate wins. This anchor stays fixed across later edits until changed or reset. A missing sample preserves the current origin.
6. For a partial chunk choose **Blender (.blend)** with **Textures Minecraft** and compact mode. Other modes require whole chunks. **Chunks** deliberately expands the frame. Foreground sectors and the estimate still use the enclosing chunks. Presets and compact batches retain exact block coordinates. Export uses the frame at launch. Later edits apply to the next file.

### Water and biomes

From 0.8.0 onward select the client JAR and, if needed, a pack containing `data/<namespace>/worldgen/biome/<name>.json`. Map colours require Python. **Actualiser les couleurs** reloads a pack edited in place. The normal terrain view uses the biome's water tint, texture brightness, relief and water depth. **Biomes** displays region labels and contrast colours.

For the compact textured scene, open **Eau, biomes et grottes**. Enable **Niveaux, pentes, lave et blocs immergés** for water that follows straight, inner and outer Minecraft stairs, including upside-down stairs. Enable **Teintes de biomes en 3D** and **Lisser aux sommets** for continuous corner colours. Set **Rayon en blocs** to 1 to reproduce the seam test. Inspect the result in Material Preview. The map uses the sampled surface biome at each cell. The Blender shader interpolates vertex colours, so the two views can differ even with the same pack.

### Filters and occlusion

In the 0.8.1 development build, open **Contenu de l’export**. Under **Familles à retirer** choose **Feuillages** and type `oak_leaves` under **Exceptions aux familles retirées** to keep oak foliage. The CLI equivalent is `--rules=groups:leaves;except:oak_leaves` as one quoted argument. Exceptions only affect families. **Garder uniquement**, **Retirer** and the spatial volumes still apply. An individual object also has to pass these filters.

Under **Volumes XYZ**, **Ajouter la sélection** copies the exact inclusive X/Z coordinates and the chosen Y limits. Widen the export frame afterwards. **Traiter les volumes retirés comme de l’air** exposes the newly cut surfaces. Without it, a removed solid can still mask its neighbours. **Garder uniquement l’intérieur des volumes** exposes the cuts around the retained area.

Compact exports remove the shared wall between identical plain glass cubes. Different transparent colours, leaf cutouts and the open part of a slab remain visible. **Conserver aussi les faces internes des cubes texturés** disables automatic internal surface removal. Use it on a small frame first. For editable objects, use **Objets séparés dans Blender texturé**.

### Texture priority

The client provides the base. Put up to 15 overlays above it. The top row wins. After a compact export expand **Textures en conflit** to see how many used PNGs had multiple overlay providers. The panel lists the order at launch and the first 16 conflicts. In Blender, inspect an image's custom properties. `geonexis_pack_rank` is 0 for the base or the winning row number, starting at 1. `geonexis_shadowed_packs` lists other overlay rows with the same PNG path. This checks presence only. It does not validate lower files or compare their pixels. A replacement PNG only uses animation metadata from its own pack or a higher row.

### Regions and viewport relief

Open `Animatic Studio.exe`. Under **Scène compacte → Régions indépendantes**, add two frames with their own filters and heights. **Chevauchements** counts intersecting pairs and lists up to eight, using exact block coordinates before filtering. Disjoint Y ranges do not count. When origins differ, **Exporter avec l’origine de la région 1…** applies the first XYZ to this run only. The normal export button uses each original setting. Both keep overlapping geometry and create one file per region. Do not combine duplicated surfaces without checking for overlap.

For an optional overview, export a scene with both foreground and background. Choose **Navigation 8 × 8** on a frame with several sectors, mark one with **Éditer FG**, click **Préparer l’ouverture progressive**, then uncheck **Ouvrir Blender après l’export**. Open the untouched file with **Relief allégé…**. In the Solid view, zoom out to see the simplified backdrop around the detailed foreground. Press Esc to remove it. Direct opening, progressive loading and close exploration remain separate choices.

Relief draws a temporary shaded surface at four-block intervals from stored geometry. Repeated blocks use an approximate one-block height. Foliage and roofs can hide lower features. The edge walls mark the outside cut. There are no matching UVs, interior passages or detailed water in the backdrop. Use a normal opening for editing. The full scene stays available for rendering.

### Saved entity anchors

1. Use a closed Java save with separate `region` and `entities` directories in the selected dimension. Choose **Textures Minecraft → Scène compacte → Entités et mouvements**. Leave **Modèles visibles et équipements** off to get arrows. Check any combination of frames, glowing frames, paintings, armor stands, block, item and text displays, dropped items and [saved creatures](#saved-creatures). All are off by default. Each saved region remembers its own list. Use **Désactiver les entités** to skip entity reads.
2. Select the rectangle and optional height range. A point belongs to the block containing its saved position, including at negative coordinates. The block filters and foreground switches do not filter anchors. Export a fresh file. The result shows the number of anchors. Missing entity regions count as empty. A malformed selected chunk or more than 4,096 matching anchors stops the export. Reduce the frame or disable the feature.
3. Open **Animatic Studio Entities** in Blender's Outliner when the count is positive. Each arrow is an Empty showing the saved yaw and pitch. Look under **Object Properties → Custom Properties** for `gx_entity_pos`, `gx_entity_rotation`, equipment IDs by slot, explicit `gx_pose_*` angles in degrees, `gx_frame_eighth_turns` and `gx_visual_id` where present. These are top-level records only. In this mode the arrows are excluded from rendering. Use the visible option below to export geometry and display transforms.

For a reproducible example across X and Z zero, load the [synthetic test world](HANDOFF/JAVA.md#saved-entity-anchors), open **Régions indépendantes** with an empty list and use **Ajouter un lot JSON…** with [entity-regions.json](../fixtures/entity-regions.json). The two entries share a 4 × 4 crop. Hover the type count to see each list. Export into an empty folder and compare the two and three arrows in the respective scenes.

### Equipment and motion

1. Under **Entités et mouvements**, select at least one of the seventeen types and enable **Modèles visibles et équipements**. The exporter accepts 1,024 selected top-level records. Missing types stay absent. A text display becomes a striped plaque. The reader omits free text, UUIDs, commands, players and passengers.
2. Check the client JAR and pack order. The frame uses its block model, including its backing, with a separate luminous material for the glowing version. Armor stands use six editable pivots, posed arms and attached equipment. The helmet opening, collar, pauldrons, waist, legs and boots follow the alpha pattern of the worn equipment. Leather retains its saved RGB dye. Java 26.3 trim patterns use a 64 × 32 mask and an eight-colour palette. Missing or unsupported resources can produce simplified pieces. Inspect `gx_entity_fallback`, `gx_trim_pattern`, `gx_trim_material` and `gx_equipment_rgb` on the relevant objects.
3. For static models leave the motion checkboxes off. For an editable four-second example choose **Salut du porte-armure · bras droit et tête** and **Rotation et flottement des objets au sol**, frames 1–97 at 24 fps. Play 1–96 for a seamless repeat. Frame 97 closes the loop. Each motion requires its matching visible type. These are authored transform keys. They do not reconstruct gameplay.
4. For wind, put `fern,poppy` in **Contenu de l’export → Blocs par identifiant et objets individuels → Objets séparés dans Blender texturé** and enable **Faire osciller les petits végétaux séparés**. Only supported individual plants move. Each retains its position-based phase when the crop changes. The terrain counter excludes entity meshes.
5. Motion uses frames 1–24,000 in ascending order and 1–120 fps. When animated Java textures are enabled, change the shared timeline under **Matériaux et animation Java**. Reduce the selection or duration if it exceeds 65,536 entity keys, 1,024 moving plants or 131,072 plant keys. Use the [workshop preset](../fixtures/gallery.json) with the [generated workshop](HANDOFF/JAVA.md#equipment-and-motion) to inspect all three motions.

### Saved creatures

1. Open a closed save or dimension in **Textures Minecraft → Scène compacte → Entités et mouvements → Créatures sauvegardées**. Pick cows, pigs, chickens, sheep, zombies, skeletons, creepers, spiders or endermen. Turn on **Modèles visibles et équipements**. The limit is 256 articulated creatures within the 1,024 visible records. Smaller selections also reduce key counts.
2. Select **Immobile** for editable poses with no animation, **Repos animé** for head and secondary motion or **Marche sur place** for a walk cycle. For a two-second loop, set 1–49 at 24 fps and play 1–48. The last sample closes the loop. Allow at least three frames. The world position sets the phase. The exporter never spawns additional creatures or runs AI. Empty terrain-only worlds remain empty.
3. In Blender, expand **Animatic Studio Entities**. Select a **GX Rig** and enter Pose Mode. Select a named bone to edit its rotation. The root keeps the saved position and yaw. Head pitch comes from the saved rotation. Actions are separate, while identical anatomy can share armature data. Make the data single-user before changing rest bones for just one actor.
4. The reader supports temperate, warm and cold coats for cows, pigs and chickens, shearing and wool dye for sheep, and young models for those four species and zombies. Skeletons and zombies have bone-mounted humanoid armor and held items. Inspect the [fixture and verification steps](HANDOFF/JAVA.md#saved-creatures) for coverage. Sleeping, attack poses, saddles, enchanted glint, carried blocks and pack-specific model controllers are outside this set.

### USD exchange

1. Use a trusted, self-contained compact Animatic Studio file with packed PNGs. In **Échanges USD** optionally enable **Exporter l’animation · 600 images maximum** and **Ajouter les matériaux MaterialX**. Choose **Convertir un .blend en USD…**, the file, then a parent folder outside the save. Repeat exports to the same destination are refused.
2. Move the entire `<stem>-usd` or `<stem>-usd-animation` directory together. Open `scene.usdc` with its relative `textures` directory. The stage uses Z up and one metre per block. The exporter limits input to 4 GiB, 12 million faces, 768 MiB of embedded PNGs and 60 million face-frames. Crop large scenes before converting. Geometry Nodes repeats can become explicit meshes. Shaders, texture animation and camera framing can differ between importers.
3. In a payload-aware USD editor, open the sibling `shot.usda` instead to load or unload the entire scene and change the `content` variant on `/Geonexis`. The default is `full`. With both groups present, `terrain` hides the entity roots and `entities` hides the terrain. `foreground` and `background` hide only the opposite terrain layer and keep the actors. These visibility choices share one payload. They do not split the geometry into separate files or guarantee lower memory use.
4. To restore a selection in Animatic Studio, choose **Préréglages… → Importer un JSON…**, select the bundle’s `settings.json` and choose **Appliquer les options compatibles**. Check the world, dimension, client and ordered packs yourself. No external path is activated. Scenes made before 0.9.2 can lack replay data. The manifest restores compatible settings, including the origin and entity options. It cannot reconstruct missing world data.

### Export 0.7.1

**Pour naviguer sur la sélection entière**, choisis **Textures Minecraft** et la scène compacte, puis **Navigation 8 × 8**. Chaque secteur couvre au plus 128 × 128 blocs. Ce choix active les deux partages. **Édition 2 × 2** garde les cases de partage et redonne une sélection plus fine. Si la conversion modifierait le premier plan, dépasserait 128 secteurs marqués ou changerait le calcul des grottes, le raccourci de changement de grille est désactivé.

1. Clique sur **Préparer l’ouverture progressive**. Le centre sert de premier plan si rien n’est marqué. Tu peux aussi choisir tes secteurs avec **Éditer FG**. Vérifie le coût de la carte entière avant d’exporter.
2. Laisse **Ouvrir Blender après l’export** et **Charger ensuite toute la carte dans Blender** cochés. Animatic Studio lance Blender et ajoute les zones après plusieurs dessins effectifs de la vue. **Échap** interrompt les ajouts sans retirer les zones déjà visibles. Le rendu conserve toute la sélection. Les zones ne sont pas déchargées quand tu quittes leur voisinage.
3. Pour rouvrir progressivement le fichier, clique sur **Ouvrir toute la carte par zones…** dans Animatic Studio. L’ouverture directe dans Blender utilise la visibilité enregistrée. Aucun script de navigation n’est intégré au fichier. Si tu as déjà activé certaines zones et enregistré cette visibilité, elle est conservée. Utilise une copie pour tester tes modifications.

**Pour explorer de près**, ouvre un export récent avec premier plan via **Explorer de près…**. La vue démarre au centre, distance 160, hauteur Y 80 ramenée dans la coupe. Le lanceur prépare les secteurs autour du pivot pour tourner sans reconstruire à chaque angle. Le compteur indique combien de secteurs sont actifs. Les autres sont temporairement masqués dans la vue 3D seulement. Le rendu garde le terrain complet. Les secteurs visibles conservent leurs matériaux, leurs UV et leur géométrie.

Utilise ce mode sur le fichier d’origine, dans une seule vue 3D. Les limites spatiales correspondent au terrain exporté. Un saut, une rotation verticale ou un grand dézoom peut nécessiter un délai de rechargement. **Échap** rend la main et restaure le premier plan. Quitte l’exploration avant modification. L’enregistrement déclenche aussi la restauration. Les anciens fichiers sans limites spatiales restent compatibles avec l’ouverture habituelle. Pour avoir les 96 secteurs actifs simultanément, utilise l’ouverture progressive.

**Partitionner pour le lancer de rayons** est une option séparée, désactivée par défaut. Elle découpe un secteur en quatre lots au maximum lorsque les boîtes englobantes estimées deviennent plus compactes. Elle peut augmenter les objets et raccourcir certaines fusions. Compare le temps de rendu sur ton plan avant de la généraliser.

**Régions indépendantes** se trouve sous la scène compacte texturée. Ajoute chaque sélection avec ses propres réglages. Pour une région MiEx, lis les avertissements dans **Préréglages…** puis utilise **Ajouter cette région au lot compact**. Vérifie la liste, les coupes, les origines, le monde, le JAR et les packs. Enregistre le lot JSON hors sauvegarde ou recharge-le avec **Ajouter un lot JSON…**. Le bouton d’export du lot crée dans l’ordre `Animatic Studio - 001.blend`, `Animatic Studio - 002.blend` et ainsi de suite, jusqu’à 128 fichiers. Un cadre commun aux deux régions est présent dans chacun des deux fichiers. Les chemins du monde et des ressources restent ceux de la session. Un nom déjà pris bloque le départ. L’annulation conserve les fichiers publiés.

**Mémoire à l’ouverture.** Sous Windows, Animatic Studio tient compte de la RAM libre avant d’ajouter chaque lot de zones. Si la marge estimée passe sous 3 Gio, il réduit le lot ou arrête la progression avec un avertissement. Les zones restantes restent disponibles dans **Animatic Studio Background** et au rendu. N’active pas tout d’un coup si la mémoire manque. Ce contrôle porte uniquement sur l’ouverture progressive.

### Rivage settings in the compact textured exporter

Choose **Scène compacte · gestion des surfaces** with a Java client or pack. The defaults keep the static Orbit appearance. Each region can store its own settings. Changing these options invalidates the standard cost estimate. Start with a small area when combining them.

- **Eau, biomes et grottes** controls water and lava levels, flowing surfaces, waterlogged blocks and biome colours. The blend radius runs from 0 to 16 blocks. **Lisser aux sommets** samples at mesh corners. Without smoothing, a block uses its own position. **Décalage des plantes** accepts comma-separated identifiers such as `short_grass,fern`. Both halves of a stem share an offset. Leave the lists empty to preserve position.
- In the filters, choose **Masquer les cavités fermées**, **Remplir les cavités fermées de pierre**, or both. **Recherche de grottes par énergie** is optional and needs one of those filters. It can remove deep passages connected to the outside. With both filters active, only sealed cavities selected by the depth test can receive stone. The filters never write to the save. Leave both off for a full-detail comparison.
- **Matériaux et animation Java** controls sidedness, overlapping faces, name length, tint gamma, alpha threshold and emission. Zero keeps original alpha and disables added emission. Check colours, transparency and animated textures in Material Preview or a render. Solid texture mode shows the base image.
- **Animer les textures .mcmeta** uses Blender keyframes. Set the scene frame range, frame rate, duration multiplier and phase in Java ticks. A duration of 200% plays at half speed. Interpolation also requires the resource to request it. Reopen with automatic script execution disabled. Scrub several frames and return to the start.
- **Explorer de près…** now tests individual mesh bounds in new scenes. Older Orbit scenes fall back to sector bounds. Only use this on unedited exports. End exploration before moving terrain or editing visibility. Large zooms and jumps can still require a new set of Geometry Nodes evaluations.

See the [Rivage measurements and reproduction commands](export-071.md) and [MiEx mapping](parite-miex.md).

**Fusion par texture** permet de conserver des faces unitaires pour les textures de ton choix. Entre des identifiants complets, par exemple `minecraft:block/stone` et `minecraft:block/grass_block_side_overlay`, séparés par des virgules ou des retours à la ligne. Maximum 64 textures et 4 096 octets. Ces exceptions et la case **Fusionner les surfaces compatibles** se sauvegardent dans les préréglages. Le partage par instances reste indépendant. Plus de surfaces peuvent dépasser les limites du moteur.

Les clés MiEx `runOptimiser` et `runFaceOptimiser` sont adaptées à cette case. Une désactivation globale est prioritaire. `noFaceOptimisation` accepte une liste d’identifiants explicites. Une liste invalide est ignorée en bloc avec avertissement. Ces paramètres agissent sur la scène compacte texturée. La clé `runRaytracingOptimiser` commande le partitionnement spatial. Les seuils MiEx, les sous-ensembles USD, les transformations animées de blocs et les chemins de ressources restent hors de cet import.

**Pour reprendre un calcul interrompu**, déplie **Reprise et dossier de travail** et choisis un dossier local neuf, privé, hors sauvegarde et ressources, sur un disque acceptant les liens physiques. Après annulation, sélectionne le même dossier et relance avec les mêmes paramètres et une destination libre. Rust valide la grille et la palette avant de rejouer la géométrie des secteurs terminés, prototypes et points compris. Blender recrée ses objets et ses textures avant publication. Prévois de la place pour les flux bruts, potentiellement plus volumineux que le fichier final. Un journal endommagé bloque la reprise. Choisis alors un dossier neuf. N’utilise jamais un dossier fourni par un tiers. Les données de la tâche sont nettoyées après publication réussie. Des fichiers d’une autre sélection ou d’un arrêt brutal peuvent subsister. **Désactiver la reprise** ne supprime pas le contenu du dossier.

**0.7.2 development build.** Keep the world closed and all resources unchanged while exporting. **Annuler** reports confirmed sectors for the current file. On retry, the final report gives the actual number reused. An edit to the selected terrain, pack order or contents, origin or fusion settings can make this zero. A successful export clears its own journal. Other requests and older builds keep separate journals.

With recovery enabled, Animatic Studio reads the client and each pack before starting the worker. For unpacked resources it checks `assets/`, `pack.mcmeta` and `version.json`. Each source has a 512 MiB input budget. A directory scan permits 65,534 entries, counts the pack root's immediate children and rejects nested links, reparse points and directories at depth 64. Use **Désactiver la reprise** to export without this scan. The usual asset reader limits still apply.

**Pour importer des régions MiEx**, ouvre **Préréglages…** et choisis un JSON de réglages. Si plusieurs régions sont proposées, sélectionne une seule entrée et vérifie ses bornes avant application. Le monde ouvert et les packs ne sont pas chargés depuis le JSON. Les exclusions entre régions et leur ordre ne sont pas reproduits.

**Exporter…** checks the compact estimate when starting an export. **Export étendu** asks for confirmation above 1024 chunks or when an estimate warning applies. Treat it as a rough warning. Vertical cropping, packs, missing chunks and dense builds affect the final cost.

Pour un fichier léger, laisse les deux options de partage actives. Pour éditer les surfaces directement, décoche **Instancier les modèles répétés**. Le mode intermédiaire ne partage que les modèles. Compare les [coûts mesurés](export-071.md) avant de choisir. Au-delà de 6 144 chunks ou en cas de dépassement des plafonds géométriques, utilise la sortie par secteurs.

Choisis **Blender (.blend)** puis **Textures Minecraft** et laisse **Scène compacte · gestion des surfaces** coché. **Instancier les modèles répétés** est activé au départ. **Partager les faces isolées** complète les instances par défaut. Pour ouvrir une partie de la carte, active **Éditer FG**, clique sur les secteurs à montrer puis coche **N’afficher que le premier plan à l’ouverture**. Le reste est conservé dans **Animatic Studio Background**, rendu inclus. Déplie cette collection et clique sur l’écran d’une zone pour afficher une zone supplémentaire (jusqu’à 2 × 2 secteurs en Navigation ou 8 × 8 en Édition). Le bouton **Annuler** se trouve en bas pendant l’export compact.

Le [mode compact](export-071.md) utilise le Python intégré à Blender. Il ne requiert aucun dossier de secteurs. Le mode classique et la reprise de secteurs restent accessibles.

Utilise **Ctrl+clic** dans le cadre pour retirer ou rétablir un secteur. Dans **Réglages avancés → Contenu de l’export**, précise les familles, les blocs et les volumes. Le mode **Blender (.blend)** produit automatiquement une seule scène dans la limite du budget. Voir [le guide complet et les mesures](export-068.md).

### Navigation 0.6.7

- **Vue → Cadrer la sélection** conserve la sélection et la centre avec une marge. **Vue → 1 pixel par bloc** règle l’échelle physique de la caméra. Le pas de lecture dépend du profil. **Vue monde** permet de retrouver la carte après un déplacement dans le vide.
- **Altitude** colore la surface du bleu au vert, puis à l’ocre et au crème. Les traits suivent les franchissements de tranches de 16 blocs. Réappuie pour revenir au terrain. **Biomes** et **Altitude** s’excluent.
- Le survol indique les X/Z du bloc et la hauteur de surface. Quand le pas est supérieur à un bloc, **≈Y** indique la hauteur d’un échantillon représentatif. Le mode terrain affiche aussi l’identifiant du biome quand il est disponible.
- Pour lire les changements après modification du monde, ferme le jeu puis rouvre le monde dans Animatic Studio. La carte conserve les données de la dimension en mémoire entre deux déplacements.

### Terrain, biomes et ressources

- En **Terrain**, la couleur provient, lorsque disponible, de la moyenne de la texture de la face supérieure du bloc échantillonné. Ce n'est pas une image du motif de chaque bloc. Relief, altitude et ombrage restent visibles. Le survol indique le bloc échantillonné ; une couleur de secours est possible pour les ressources inconnues.
- **Biomes** colore les biomes réellement enregistrés à la surface et permet d'en lire l'identifiant au survol. Si le format du monde ne fournit pas de valeur lue, Animatic Studio ne la devine pas. Un point lointain est un échantillon, pas une frontière de biome relevée au bloc près.
- Dans **Packs de ressources**, Animatic Studio peut choisir un client Java déjà installé si le nom de version lu dans `level.dat` correspond exactement et qu'aucune base manuelle n'est imposée. Sinon, indique son **JAR client…** ou un **Dossier d’assets…**. Le JAR n'est pas exécuté.
- Ajoute tes packs de ressources ZIP ou dossiers. **En haut = priorité maximale** au-dessus de la base. Le même ordre sert pour la carte et l'export. Certains modèles spéciaux ou textures de mods restent incomplets.

### Qualité et profils

Dans **Réglages avancés → Carte**, choisis ton profil suivant la zone à examiner.

- **Équilibré** (par défaut) conserve l'affinage progressif et convient pour parcourir la carte normalement.
- **Éco** réduit la densité de tuiles et le budget de cache ; c'est le premier réglage à essayer si la navigation est saccadée ou que la mémoire manque.
- **Détail** affine plus tôt et conserve davantage de données ; laisse la vue se stabiliser pour inspecter les frontières et le relief.

La grille et **Carte haute définition au dézoom** se règlent séparément. En 0.6.4, ces deux commandes existent déjà, mais sans les trois profils. La qualité de carte n'a **aucun effet** sur le niveau de détail des blocs ou des textures exportés. Pour traiter deux secteurs d'export en parallèle, voir [le guide Blender](export-blender.md).

Pour préparer la scène Blender, choisis **Terrain brut**, **Aperçu de jour** ou **Plan isométrique** dans **Scène Blender**. Ce sont des profils de caméra et lumière, pas des packs de ressources. En export par secteurs, ce profil s'applique à l'assemblage, pas à chaque fichier. Voir les [préréglages et limites côté export](export-blender.md).

## Si le monde ne s'affiche pas correctement

- Attends l'affinage des tuiles, puis zoom sur une zone réellement générée ; choisis la dimension voulue.
- Un monde Java de sections modernes Anvil est la cible. Un ancien format peut être **inventorié** sans être **décodable**. Bedrock et Hytale ne sont pas pris en charge.
- En cas d'erreur, conserve le message, le nom de version affiché et la dimension. Pour reproduire le problème, utilise une copie figée, jamais une sauvegarde en cours d'écriture.
