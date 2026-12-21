# 2.1.2-beta · Fidélité — Java fidelity and Coquelicot look

**Builds on** 2.1.0. **Demonstrable result** Make the native stage and animatic look like Minecraft Java on the Coquelicot witness scene, and verify its separate cinematic finish in Blender.

**Status · [Local candidate with open visual qualification](../../HANDOFF/2.1.2-beta.md).** [Sprint index](../README.md) · [Roadmap](../../feuille-de-route-java.md#before-stable-20) · [Shared fidelity requirements](../SPRINT-STUDIO.md)

## Implementation boundary

The existing terrain mesh records resource identity per quad. The stage GPU and cast own visibility and pose at the requested frame. Review plates and exchange consume checked readbacks before publication. Working viewports and reference captures stay inspectable. The registered pack reader and stage atlas own animated texture playback. No save migration or new client settings.

## Director decision

Coquelicot V11 is the absolute production reference. Begin with the late conversation and extend the comparison to the bay, relief, water and foliage. Use the scene's ordinary Minecraft view for the native target and the delivered Coquelicot V11 picture for the Blender target.

**Native stage and animatic.** Make the live 3D view feel like being in Minecraft Java. Resolve exact block and item models, textures, animation textures, player skins and cutouts from the registered Java client and pack order. Match in-game lighting, sky, fog, fluids and biome colours for the declared world and visual settings. Use crisp Minecraft texture sampling and preserve silhouettes, occlusion and foot contact in motion. Keep shot controls, overlays and gizmos out of the clean image.

**Blender deliverable.** Reuse the approved set, materials, Blockbench motion, framing and timeline from Animatic Studio. Apply the Coquelicot V11 cinematic shading, atmosphere and grain in the Blender production path. Display a returned render beside the native animatic when reviewing the final look. Artistic changes to the pilot reference wait for director approval after the reference is matched.

**Export quality rule.** Refuse the export when an approximate or missing Minecraft resource is visible in the requested output. Check the requested camera, aspect and frame range, including details revealed by motion. A visible issue reported by the check blocks the requested export until corrected, including an export intended as a test. Keep the shot available for inspection in the studio. The refusal should identify the first affected shot and frame, the affected block or resource and the reason, with a way to jump to the problem. Keep the current edit and any existing verified delivery intact. Recheck after the correction before producing a new delivery.

## Reference and technical starting point

The pilot reprise identifies the Coquelicot plate, Blender source scenes, original animation assets and retained FilmCraft outputs. The pilot image combines source poses and terrain with an OpenGL render and later assembly. Use the delivered image and its identified source frame as the baseline. The EEVEE samples from the rehearsal beta serve a separate technical exercise.

- In the pilot's V11 scene scripts, `duo.py` installs the atmosphere and lighting adaptation from `ile.py`. The latter contains an explicit luminance-grain stage before the chat overlay. The texture pixel pattern, the shading, the atmospheric depth and the screen grain each need a comparison.
- Improve the native renderer and resource resolver against matched in-game Java captures. Record the client, packs, dimension, time, weather, camera and visual settings. Reuse these approved resource identities and scene geometry in the Blender transfer. Qualify the Blender-specific look on the same framing and source revision.
- Keep reference frames at native scale and compare a short moving span as well. Grain and visibility can change while a camera moves, while the time is paused, or after a cut. Compare the actual rendered or encoded preview before accepting a match.

## Comparisons and failure handling

| Check | Hold constant | Inspect |
|---|---|---|
| Late dialogue, first witness | Pose, camera, aspect, story frame, source set and resource pack order | In the native view, compare skin pixels, contacts, shade and texture filtering with Minecraft. In Blender, compare the pilot shading, atmosphere and grain before dialogue overlays. |
| Terrain and bay, second witness | Scene revision, coverage, viewpoint and time | Compare native foliage cutouts, shore edges, fluids and sky with Minecraft, then compare the cinematic depth, shadows and atmosphere with the Blender reference. |
| Java resource fidelity | Matching client version, state, pack priority and camera | Resource identity, geometry, texture, axes and visible material handling. Inspect a problematic face instead of accepting a plausible-looking substitution. |
| Export quality refusal | The requested whole shot span and actual output aspect | A defect revealed after a camera move, early diagnostic, preservation of a prior export, and a clean retry after correction. Keep ordinary working previews visually identifiable as working previews. |

Preserve distinct evidence for a technically matching input and an accepted look. Use stills to compare pixel structure and a short reference clip to compare motion, grain stability and cuts. Record the first affected frame if only part of a range differs. A renderer setting, pack revision or camera change can invalidate the relevant previous check. Do not silently substitute a cheaper image or reuse a stale acceptance when the output would change.

## Exit scenarios

### Three independent sources of fidelity

Use the [end-to-end production audit](../../feuille-de-route-java.md#end-to-end-production-audit) to distinguish the comparisons. Check Java appearance in the native stage and animatic, Blockbench animation in the stage and Blender, and the Coquelicot V11 cinematic image in the returned Blender render. Use the same instant, scale, camera and crop across linked references. Include a moving span to detect foliage, fluids, temporal grain and interpolation issues.

The rehearsal beta documents residual proxy differences in background blocks, water and lighting. Keep that evidence separate from production qualification. Show full-fidelity availability at the shot while continuing the existing refusal for visible missing or approximate content in a requested export. Surface the first affected frame, whether the culprit is a terrain resource, a rig/clip or the verified preview. Keep the last accepted render.

### Witness cases

1. Reproduce the late dialogue in landscape and portrait on the actual native stage and in the animatic. Match the Java reference for silhouettes, skins, held objects, shade on the sand and foliage edges at the same instant. Check the same composition and motion in the Blender return against Coquelicot, then verify its cinematic shading, grain and dialogue overlay order.
2. Check pause, seek, reopen and export on the same scene. Verify the animatic holds its Minecraft appearance and Blender holds the pilot finish. The linked camera, timing, textures and poses must survive the handoff.
3. Use a second witness on the bay and relief. Compare water, transparency, depth, shadow and atmospheric transition. Keep the approved settings of the dialogue witness and identify differences due to the actual viewpoint and scene.
4. On matching Java views, inspect a door or fence, foliage and a waterline using the chosen client and packs. Identify the resource source and visible approximations. Introduce a visible unresolved resource on a disposable project, including one revealed midway through a camera move. Verify that export is refused, that the diagnostic takes the director to the affected shot and frame, that any previous verified file survives, and that correcting the resource allows the export after another check.
5. Record the approved reference frames, differences and actual performance on the stated machine. Keep custom looks or further realism as later proposals with their own comparison.

## Proposed detail for this beta

Use a small reference matrix keyed by shot, scene frame, camera, aspect, resource order and pilot render revision. Capture the dialogue and one changing view across the bay for both targets. Measure stage drag, seek and playback on the same coverage and appearance. Prefer faster resource resolution, mesh reuse and visible-first loading. When the quality view has pending data, keep the last valid image or show the exact pending state. Qualify the clean native preview before treating it as comparable with the in-game reference.

**Witness case.** Introduce a missing texture which only becomes visible on a later frame. Confirm the first reported frame is actionable, the existing verified file is retained, and the same requested range exports after repair. Record the tested asset families and scenes.
