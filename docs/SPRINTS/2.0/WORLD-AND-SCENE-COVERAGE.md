# 2.3.0-beta · Décor — World and scene coverage

**Builds on** 2.1.0, 2.1.2 and 2.2.1. **Demonstrable result** Trace episode routes on the canonical map and restore a scene-sized Blender set.

**Status · Local Windows candidate for director review.** [Sprint index](../README.md) · [Roadmap](../../feuille-de-route-java.md#after-20) · [Creative handoff](../../HANDOFF/VISION-STUDIO.md#after-the-rehearsal-beta)

## Director decisions

The director plans to use a custom world generated with the Chronogenesis configuration for Minecraft Java 26.3. Treat this as the intended source and verify the actual save and resource versions when a production project is bound. The director chooses the world, may scout it in Minecraft and supplies the writing, staging instructions and relevant coordinates. Agents use those instructions and any confirmed historical landmarks to propose the itinerary and prepare the actual scene coverage. Historical pilot coordinates apply when the director identifies them as relevant to the selected world.

Ordinary episodes use the existing generated terrain. An episode with a specific terrain brief can request a local edit through [integrated Welt](WELT-IN-CARTE.md), such as adding Minecraft trees or vegetation where a shot needs them. Keep the terrain edit optional in the daily route and qualify the complete edit-to-stage workflow for special episodes.

The director is the primary terrain editor and Minecraft builder. Agents normally scout, plan the itinerary and prepare scene coverage. They may perform a small terrain correction within the script or an explicit brief when authorized. Broader terrain design and building remain the director's work by default. Keep the tools, scene context and proposed corrections together in **Carte**.

New World uses a canonical pregenerated Java world. The studio map keeps the series spawn, scene regions and the geographical continuity of the characters' travel. A scene can be placed on this map while its Blender set is still pending. For production, first identify the real place and prepare that scene's Blender set, then stage the characters and animations. Blender receives only the terrain needed for the scene, with enough margin for action and framing.

- Keep the world, dimension and coordinates as the common reference. Give the series spawn a stable identity and a link to the relevant pilot or writing decision so an agent can find the same landmark in a later session.
- Show scene footprints and their order on the world map, including proposed regions and regions that have never been exported. Show what is planned, exported or needs a new check. The map can follow the story across adjacent areas and across places the film never shows.
- Build scene-sized Blender sets. Allow neighbouring cuts to share some territory when framing requires it. Preserve common world coordinates at the join and avoid duplicate overlapping geometry inside an individual set.
- Size each set from the episode script, the action and what its cameras need to show. Small sets suit the expected scale of most Season 1 scenes. A wide shot or large event can justify a larger Blender scene. Avoid a fixed crop size or a mandatory itinerary between every pair of scenes.
- Let agents prepare coverage and continuity proposals within the director's authorized scope. Show the proposed region or movement, affected scenes and the story or framing reason. Keep a record of acceptance and resulting changes. The director's workflow may allow an agent to apply a scoped instruction. The choice between one approval for the work package and approval per change remains open. Do not silently relocate pending scenes when one crop changes.
- After a terrain revision is accepted, automatically refresh the draft scenes that consume the changed area in the same world and dimension. Respect the crop, neighbour dependencies and any explicit terrain pin. Keep approved takes pinned to their accepted terrain. Show what refreshed, flag previews that need regeneration and keep the previous revision recoverable. Offer per-scene comparison, pinning and rollback in the advanced view. A preview or failed refresh leaves the previous usable scene state available.

## Series continuity on the 2D map

The [integrated Welt editing mode](WELT-IN-CARTE.md#carte--normal-and-édition) uses this same map and keeps its episode selections, scene footprints, actor positions and routes available during terrain edits.

Reuse the existing 2D map used for terrain selection and export as the single map surface. Opening a season folder applies a season view on that map with additional overlays. Individual seasons, episodes and arcs share the same world, coordinates and map controls. They do not create or duplicate map documents. Show episode and scene selections, including past crops and their chunk boundaries where useful. Distinguish a planned scene region from the verified coverage of a completed take.

Link each scene marker and region to its episode, scene and relevant take by stable identity. Opening the corresponding scene or take can reveal its region back on the same map. Show character positions and planned or approved movement as optional overlays. Let the director inspect and adjust a planned position or route in the context of its episode. Distinguish an authored position from one inferred from the previous scene.

The **Carte** tab is the visual entry point for this workflow. Select and inspect the scene area there, see its characters, trajectories and available visual references, and reach the linked storyboard, animatic or animation from the scene or actor. Show linked previews or thumbnails on the map for context. Open **Plateau 3D** from the same selection to stage it in 3D, and prepare the Blender coverage from the same map. Keep navigation between these views tied to the selected scene, area and source revision. Returning to **Carte** restores that selection. The stage and animatic retain their existing editing responsibilities.

The next season uses the same world and coordinates and can start from the preceding season's last known character positions. Retain the ending as a reference and show any explicitly written jump in time or location. An arc overview can collect the routes and scene areas across its seasons. Use episode, season and arc views over the same source, with overlays that can be shown or hidden. The map tracks geography and continuity in 2D. Prepare Blender sets only for the scenes that need them.

| Situation | Map shows | Linked action |
|---|---|---|
| A written scene with no export | Planned region, scene order, known actors and entry or exit when available | Reopen its selection, open the associated references or prepare the set. |
| A verified Blender take | Actual covered footprint and the source revision alongside its planned location | Open the take or reveal its exact coverage. A later plan edit does not silently move the verified footprint. |
| A return from stage or review | The scene that was being inspected, its previous selection and its linked storyboard or animatic | Continue on the same map without searching the episode again. Preserve the active navigation context if the linked preview has disappeared. |
| A later season or an arc view | Historical scene areas and positions on the same map, with transitions qualified as written, planned or unknown | Filter the overlays and inspect where the prior season ended. Only prepare another Blender set when a scene actually needs the territory. |

Record which geographic data is authored and which was suggested. A proposal to shift more than one scene states the affected scenes and crop changes. If a necessary set is outside the current coverage, report the missing area in world coordinates and keep the last verified take. A view filter or a change to the story itinerary does not rerun an export by itself.

## First product example

### Editable episode routes

The director can place, drag, insert or remove waypoints on **Carte**. Connect ordered points with editable segments and keep the route visible alongside episode selections and character markers. The simple view supports setting a departure, intermediate stops and a destination. Additional controls can attach an annotation to a point or segment, identify the relevant character or group, and link to a scene or story instruction. A route can include travel between scenes or through territory that needs no Blender set.

An agent reads the saved route, explicit story instructions and annotated places when drafting the episode. It can fill in unspecified portions and show its proposed route alongside the playable draft. Preserve authored waypoints and notes through agent passes. If a location conflicts with the script or existing terrain, flag the affected scene and offer an alternative. The normal review covers the resulting draft rather than requiring preapproval for each proposed route segment.

Use character selection to emphasize routes within the current map filters. With Tsumun selected, emphasize his route and keep Lye's route visible in the background. With both selected, give both routes primary emphasis and keep them distinguishable where they overlap. With no actor selected, show visible routes at the same baseline emphasis. Selecting a character changes the overlay presentation and keeps the route, annotations and viewport context intact.

Moving a waypoint updates the route overlay and identifies affected scene drafts. Preserve the related notes and accepted takes. Scene performance paths stay editable on the stage and can reference a route point when useful. Cancelling an edit or undoing it restores the prior route and annotation links.

Mark the spawn and three consecutive scenes on the map. The characters leave the first scene towards the second, and the third is farther along the same route. Show all three footprints and their order even though only the first has a Blender set. Prepare the second set from its own selected area, verify its relationship to the first, and retain the third as a pending location.

**Proposed on-map tools.** Name each scene footprint and show its entry and exit when known. A connection can describe an off-camera itinerary without making the intermediate chunks part of an export. Inspect the camera views, actor paths, foreground and sky or horizon requirements before accepting the bounds. Offer a recorded manual override and reuse the existing coverage and neighbouring-area tools where they fit.

## Acceptance

1. Reopen or relink the canonical Java source and find the same spawn, scene identities and dimensions. Show the planned sequence even when a scene export is absent.
2. Leave a scene through one edge and enter the next with consistent world position and direction. Compare the overlapping ground and landmarks where the shots need them.
3. Generate only the selected scene terrain and verify the corresponding Blender set reopens with the stated coverage. The set need not include the rest of the world or the entire journey between scenes.
4. Change the crop of a pending scene and verify its relationship to the existing sequence. Keep the standing verified delivery available during the comparison.
5. On the existing export map, filter to a season and reveal a past scene footprint and one character's route. Open its linked take and reveal its verified coverage back on the same map. Open the following season, check the inherited ending position or written departure, and use the arc view to see both on the same geographic reference. Verify that changing the view creates no duplicate map or export.
6. Place a departure and arrival, insert an annotated forest stop and drag the arrival. Reopen the episode and verify the same route, notes and affected scene links. Have an agent draft a route between the waypoints and present it with the playable episode. Check that the director's markers remain intact and that the intermediate off-camera segment creates no terrain export.
7. With two characters sharing an opening segment and then separating, select one, switch to the other, select both and clear the selection. Verify map emphasis follows the selection, both routes stay readable and annotations retain their original anchors.

## Proposed detail for this beta

Separate the intended story route and the verified coverage of each take. Show the first scene footprint whose camera or performance exceeds the current terrain, and propose the smallest useful additional crop. Keep corresponding coordinates and scale across neighboring sets.

**Witness case.** Move an annotated waypoint close to a crop boundary and verify which draft areas need review. Check that the existing located take still shows its exact exported footprint and that the planned route carries on through an unexported section.

## Local verification

Open **Animatic Studio.exe** at the repository root. The installed candidate
is `releases/2.3.0-beta-decor-r2`. Open a disposable project in **Carte**.
**Lieux et prises → Itinéraire et scènes** adds a departure point, scene
footprints and authored character routes to the existing map. The registered
project owns `episode-geography-v1.json`. The bound Java world and dimension
remain the shared coordinate reference. The scoped connector exposes
`scene_geography` for reading the saved record.

The three-scene Baie rehearsal saved the planned sequence, placed a departure
point and moved an annotated waypoint. Undo restored the previous route.
Reopening recovered the three footprints and the same route. A separate export
reopened in Blender 5.3.1 with 18,851 quads on four chunks
`[180, -59, 181, -58]`. The source region hashes matched before and after
export. After the planned crop was tightened to `[2883, -941, 2908, -916]`
in blocks, **Cadre de la prise** restored the original
`[2881, -943, 2910, -914]` bounds inside the same chunk envelope.
The read-only connector returned the two distinct areas and the same take ID.
The root launcher opened Home and the GPU stage. The native run passed 310
tests, with the route and take rehearsal executed separately.

The candidate keeps scene and route overlays at episode level. Season and arc
inheritance, terrain-driven refresh, coverage analysis across cameras, and
generated playable itinerary drafts remain open. The route and planned areas
can already be edited before making a Blender set.
