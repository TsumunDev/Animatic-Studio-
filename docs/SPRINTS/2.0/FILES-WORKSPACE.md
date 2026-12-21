# 2.5.0-beta.1 · Fichiers — Documents and media workspace

**Status · Local Windows candidate.** **Builds on** Explorateur, Accueil and Orchestre. **Next** [Projection](SCREENING-AND-ALTERNATIVES.md).

The director can open a project or a standalone folder, read its Markdown, play an MP4 and inspect references inside Animatic Studio. The folder tree and file tabs start at the left, with the content beside them. Use the screenshot as a layout reference and keep the studio theme and controls.

## Scope

- Keep the existing tree, lazy folder loading and tab ownership. A click previews and double-click or **Ouvrir dans un onglet** keeps a file available. Closing a file returns to the current workspace. Standalone folders also use the existing session bar and Home action.
- Render Markdown in a reading view and offer the original text. Inline links can open local files or headings within the opened folder. Restrict external opening to explicit HTTP and HTTPS clicks. Display common photo formats, play local MP4 with timeline controls, and keep the existing image, WAV and Blockbench paths. Every ordinary file can open an inspection tab. Offer readable text or a hexadecimal excerpt for types without a dedicated viewer. Preserve **Afficher dans l’Explorateur**.
- Show the current folder's repository and branch in muted text when local Git identifies it. Show the last opened repository discreetly on Home. Metadata uses local read-only Git commands and sanitizes GitHub origin names.
- Check stage continuity, the existing **+** and tab close behaviour, same-project session restoration and the prior Orchestre / Welt entry points. Defer the expanded Welt toolset.

## Home and navigation follow-up

Wrap **Premiers pas** as a complete toolbar control at compact widths.
Use left and right arrows for view history and a search shortcut near the
workspace controls. Give the primary world and project actions the same
compact button style. Keep the existing overflow menus.

The director mentioned rearrangeable Home sections as a later possibility.
Review shared layout preferences in a future interface pass.

## Acceptance on a copy

1. Open a standalone folder from Home, expand a nested folder and open a Markdown with headings, a code block and a list. Switch between **Prévisualiser** and **Texte source**. Follow a relative link with a heading fragment, then use both arrows to verify the navigation history. Pin the tab and open an image. Confirm the tree and tabs start on the left.
2. Open a local H.264/AAC MP4 and try play, pause and seeking. Check audio when available. Change tabs during playback and verify it stops. Exercise invalid media and a file without a dedicated viewer. Compare source bytes before and after.
3. Open a local Git repository and a folder without a repository. Check the branch and repository name, the missing-Git behaviour and the muted Home footer. Verify a credential-bearing origin is never printed.
4. Reopen a copied project at a saved animatic frame, inspect its media, return to that frame and restore the session. Exercise **+**, a narrow window and a missing pinned file. Record results here before moving on to Projection.

## Local verification

The Windows package `releases/2.5.0-beta.1-fichiers-r3` opened Home and the
saved Vallée animatic on disposable copies. The native interaction check
followed an inline link to a second document with a space in its name,
scrolled to the requested accented heading and recovered both locations
with the arrows. The reader issued the browser-open command only after
a hyperlink click. The file refresh action stayed available in the **…**
menu.

The native file workspace rehearsal opened a copied Git folder on branch
`revue`, rendered a nested Markdown document, switched from **Texte source** to
**Prévisualiser**, pinned it, opened a JPEG and played, paused and sought
within an H.264/AAC MP4. It
opened the binary fallback, exercised both arrows and **+**, then reopened
the pinned file via session restoration. The media and document bytes
matched the initial copy. Git origin display is limited to sanitized
owner and repository names.

The Home regression tested **Premiers pas** and **Affichage** at widths
of 530, 650, 780, 1024 and 1280 points. The existing project explorer
rehearsal reopened the same animatic frame after inspecting PNG, WAV and
Blockbench files and recovered from a missing pinned PNG. The copied
Welt relief and Orchestre scene navigation rehearsals also passed.
