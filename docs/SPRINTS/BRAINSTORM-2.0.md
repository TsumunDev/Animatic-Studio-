# New World · Animatic Studio 2.0 discussion sheet

[Start here](../HANDOFF/README.md) · [Sprint map](README.md) · [Decision table](SPRINT-STUDIO.md#decisions-for-a-real-design-session) · [Proposed release test](../feuille-de-route-java.md#proposed-20-acceptance-for-new-world)

**Status · Direction approved, detailed choices open.** See the [Poursuite result](../HANDOFF/1.8.0.md). These examples test proposed choices. They do not authorize a sprint or change the screenplay. Follow the director's own example first if one is supplied.

## One cut, three different edits

**Known fixture.** Vallée has six shots at 24 fps. Frames are numbered 0–431. P02 ends just before 168. P03 begins at 168, exactly seven seconds in. The shared stage was inspected at 184, sixteen frames into P03. The current timing model uses absolute scene frames. See [F](SPRINT-STUDIO.md#f-animatic-timing-and-sound).

**Thought experiment.** Imagine the wave starts with a locked voice cue at 168. Use the same gesture for three separate trials. Reset before each trial. The proposed behaviors below are design options.

| Director's action | What changes on screen | What should remain protected |
|---|---|---|
| Roll the cut from 168 to 167 | P03 starts one frame before the line. The viewer sees one extra frame of anticipation. | The voice and gesture stay at 168. Camera timing changes at the boundary. |
| Move the entire P03 card twelve frames later | If the gesture belongs to the shot, it begins at 180. If it belongs to the voice, it still begins at 168, now before P03. | Keep the voice locked. Preview the twelve-frame separation and identify the shot that would now show the gesture. |
| Change only the gesture | Start the wave at 172. The response is four frames late by design. | Keep both the cut and voice at 168. Refresh affected pictures only. |

**Recommendation for discussion.** Start by keeping existing scene keys fixed. Offer an explicit move with linked action. Show the affected gesture, sound and camera before applying. Preserve the locked voice, keep one undo for the operation and flag a returned preview when its source no longer matches. Never silently discard a key that ends up outside a shot.

**First question for the director.** When P03 moves and the line stays fixed, should Maëlle wave on the line even if the previous camera sees it, or should she wait until the new shot starts?

The answer guides [B proposals](SPRINT-STUDIO.md#b-shared-context-and-mcp), [E clips](SPRINT-STUDIO.md#e-blockbench-actors-and-motion), [F timing](SPRINT-STUDIO.md#f-animatic-timing-and-sound) and [H returned frames](SPRINT-STUDIO.md#h-production-handoff-and-return). No implementation order changes follow automatically.

## Questions worth a separate conversation

Use one row at a time. The middle column is a suggested starting position. The last column names a failure the choice must survive.

| Situation | Starting position to discuss | Counterexample to try |
|---|---|---|
| A character begins outside a newly cropped set | Show a warning, the first affected frame and a choice to locate, expand or reposition. Keep the original track. | A planned entrance would be ruined by automatic clamping. A bridge and a path share the same XZ position. |
| Two proposals arrive while the director rotates a camera | Require review for changes to creative state. Group related edits with a visible before/after. | The newer manual camera must survive acceptance of an older gesture proposal. Show what can still be applied safely. |
| A pack changes the shape of the fence in front of a face | Judge silhouette and occlusion from the Java shot camera. Compare the optional New World lighting separately. | A beautiful preview hides a wrong gap or removes a visible hand. |
| A portrait composition needs a different camera move | Share acting and sound. Give each framing its own camera overrides and preview status. | A portrait correction must leave the approved landscape view unchanged. |
| A Blockbench update renames the hand bone | Pin the approved asset version. Compare one instance and resolve the prop link before adopting the update elsewhere. | The old shot must still play if the replacement removes a clip. |
| The same place changes between episodes | Keep a reusable location, accepted set revisions and explicit local variations. | Restoring an earlier bank must not remove a later episode's tree or shift actor coordinates. |
| A light was edited in Blender after export | Preserve the production copy. Compare a separate camera update and identify the source of the returning frame. | A beautiful old render must remain viewable without becoming the approved preview for a newer cut. |
| The external editor or audio tool is unavailable | Keep local playback, clearly mark missing media and preserve an explicit exchange manifest. | Reconnect without duplicating a shot, losing a cue or assuming an MCP exists. |

## What would make 2.0 usable

Demonstrate the [eight-step exercise](SPRINT-STUDIO.md#end-to-end-exercise) on a copy of one production sequence. At each change, keep a record of the shot, frame, selected actor, camera, aspect, source revision and expected difference. Close and reopen both workspaces. Ask the next conversation to identify the accepted take and explain which preview is stale.

A proposed minimum includes one believable performance, a moving camera, independent landscape and portrait views, overlapping reference sound, an external model revision and a Blender return that keeps a manual light. A fixed frame-rate target, comprehensive automatic acting, a professional editing suite and every optional external connector can wait.

## Closing the discussion

Before moving on, restate the director's choice in plain French. Show one example of what will change, one thing that stays fixed, how to undo it and the one unresolved exception. If the answer is still tentative, keep it open. The [sprint decision table](SPRINT-STUDIO.md#decisions-for-a-real-design-session) is the permanent record when documentation is requested.
