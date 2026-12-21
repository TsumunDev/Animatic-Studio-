# 2.3.1-beta · Planches — Storyboard boards

**Builds on** 2.2.0. **Demonstrable result** Share a clean storyboard image using the board’s selected layout.

**Status · Local Windows candidate for director review.** [Sprint index](../README.md) · [Roadmap](../../feuille-de-route-java.md#after-20) · [Storyboard and animatic](STORYBOARD-AND-ANIMATIC.md) · [Screening and alternatives](SCREENING-AND-ALTERNATIVES.md)

Share a clean storyboard image that looks like the board in Animatic Studio. Use the same typography, visual style, panel proportions, layout and reading order as the selected board view.

## Confirmed delivery

- The director chose an image as the sprint's shareable output. Use PNG as the proposed first format to preserve text and linework. A document template and PDF export are outside this sprint.
- Preserve the board's visual appearance using the same presentation rules. Remove editor controls such as navigation, selection outlines, drag handles and scrollbars from the exported view. Keep the approved panel contents and their visible labels.
- Keep export straightforward. The proposed normal action is **Exporter l’image** on the current board with a preview of the result. Long boards can use an explicit scene or panel selection to keep text readable in the shared image.

## First use

1. Open a scene where Lye hesitates before handing over an object. In a single 96-frame shot, choose panels at local frames 0, 36 and 95. Use the reaction image at frame 36 to show the hesitation. The animatic retains the one camera shot.
2. Select the clean view or show annotations when the recipient needs them. Keep drawing, external reference and captured stage panel sources identifiable in the editor. A storyboard note can record intent, action, reveal, attention, emotion, continuity or sound and link back to its script passage. Agent suggestions remain proposals.
3. Preview the image in the board's displayed layout. Preserve panel aspect, order, shot numbering, revision and any visible timing labels. Review exactly which notes and images will be shared. The local export does not publish or send the file.
4. Save the image and reopen it in a normal viewer. A pending source is clearly identified in the editor. If output is refused, show the affected panel and preserve any previous export. Rendered panels follow the [fidelity requirements](JAVA-FIDELITY-AND-COQUELICOT.md).

## Acceptance evidence

1. Compare the preview and reopened image with the studio board. Verify the same typography, weights, spacing, panel aspect, image crop and labels. Check long French text, accents and a dense row for clipping.
2. Add and reorder beat panels inside the single shot. Verify shot count, cut times, audio and notes remain tied to their intended moments. Reopen the project and repeat the export from the same view.
3. Export both a clean and an annotated selection. Verify the preview matches the final file and that hidden notes and editor chrome stay out of both images. Check a multi-scene selection at a readable scale.
4. Simulate a missing panel source and a failed save. Check the message, retry after correction and verify the prior image is still available.

## Proposed detail for this beta

Export the board as a composition independent of current scroll and window size, preserving its visible layout, typography and selection. Provide a compact preview that makes legibility and any visible notes clear before choosing the local destination.

**Witness case.** Try a narrow studio window and export a long board selection. Check that the image still contains each selected panel with readable long labels, and that unrelated editor controls or hidden annotations stay outside the image.

## Local candidate

The storyboard grid and PNG use the same Rust card painter and egui typeface,
including the selected grid width and number of columns. **Exporter l’image…**
takes a range of up to 24 consecutive panels. The offscreen image includes the
full selected rows and an optional annotation layer. The preview and save use
the same pixels. Editor thumbnails have a bounded cache independent of the
animatic player. The PNG is written locally and an occupied destination
keeps its existing contents.

**Vignettes du plan** adds images at the current shot-relative frame and keeps
their presentation order in the shot card. Moving those panels leaves the shot
duration, sound and action timeline in place. Earlier project documents open
with the primary panel only. Missing linked images and frame quality problems
identify the affected panel before export. The board in this increment belongs
to the open scene. Episode publication can group scenes in a later increment.

The narrow 812-point rehearsal used eight real Blender frames from the six-shot
Vallée copy, including three distinct moments of the first shot. The clean PNG
measured 1024 × 5464 and the annotated PNG 1024 × 6400. The output was compared
pixel for pixel against the preview; the 2× density regression checks the right
edge. A missing linked PNG blocked the selected panel, an occupied filename
preserved the earlier image, and all shot durations and panel times reopened.
The installed Passerelles r3 launcher showed all eight thumbnails together
across four columns on the same board.
