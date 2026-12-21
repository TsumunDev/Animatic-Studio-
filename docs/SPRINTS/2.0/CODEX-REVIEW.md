# 2.2.4-beta · Revue Codex — Codex review and complete drafts

**Builds on** 2.2.0 and 2.2.2. **Demonstrable result** Receive and review a complete playable single-scene proposal under scoped sharing.

**Status · Product design.** [Sprint index](../README.md) · [Roadmap](../../feuille-de-route-java.md#before-stable-20) · [Storyboard and animatic](STORYBOARD-AND-ANIMATIC.md) · [World and scene coverage](WORLD-AND-SCENE-COVERAGE.md)

The director wants to judge an agent's work in a coherent, playable scene. Offer enough visibility to understand what is being worked on, and enough control to compare, approve or revise the resulting work in the studio.

This sprint qualifies the live review surface. The successor [Arrière-plan sprint](BACKGROUND-WORK.md) reaches the same review workflow from a saved project and a closed window. In the live entry, display the connector catalog version and observed permissions, especially when an older host exposes only camera and pose proposals. Compare host discovery against the candidate package before promising shot or group editing.

## Confirmed decisions

- When asked to prepare an animatic for a scene, the agent should make reasonable provisional choices within its task and deliver a complete editable draft. A choice between two reasonable uncommitted framings is part of the work. Record the chosen alternative and why so the director can judge it in context.
- For an authorized episode draft, make each completed scene draft available for review as it becomes playable. The director can review or comment while agents continue independent draft work. Do not require approval of every draft scene to continue the next one. Keep scene draft availability, episode draft completeness and artistic approval distinct. Preserve the existing review requirements when later finishing a scene under a separate scope.
- Preserve already approved framing, locked timing and other approved creative constraints. If the task would require changing a protected decision, expose the conflict and continue with independent parts where possible. Missing resources remain explicit and the fidelity gate applies to any export.
- Keep the director's workflow simple. Advanced controls for permitted agent actions use the same domain rules, preview and revision checks as the studio. Visibility of agent activity depends on the connected host. A task may still show its target, state and results with no agent list.

The [Episode orchestration sprint](EPISODE-ORCHESTRATION.md#task-context-and-progress) carries the additional live collaboration direction: a visible **Agents** panel and storyboard or animatic updates as authorized draft work lands.

## Proposed first use

1. The director shares a specific project or scene and asks for a draft in Codex. The studio shows the shared scene, selected version and authorized scope. A task or session gives a plain-language description of the current target.
2. The agent reads the script, selected scene and verified assets. It proposes or creates the draft only within the authorized scope, with clear boundaries around approved work. A provisional camera decision should not require stopping halfway through a playable scene.
3. The task view links to the resulting draft and the affected shots. Show enough progress to distinguish working, waiting on a real missing input, playable draft ready, and artist review. A status change does not replace the current project version.
4. The director plays any ready scene in the studio, jumps to a flagged choice, sees what changed and compares an alternative if useful. A request for an episode draft can continue preparing independent scenes during review. Keep the prior accepted version available. Approval for a draft or an individual choice is explicit.
5. Test a new manual edit while an agent proposes a change. Refuse stale application and show the conflicting shot or resource. Keep undo coherent for each accepted operation or group. On sharing withdrawal, the host loses access while saved local work and offline review remain usable.

## Acceptance

1. Ask for a full draft of one scene with a deliberately open camera choice. The stage and animatic present a complete runnable pass, the camera choice is visible in review, and protected work matches before and after.
   Then request a two-scene episode draft. Review the first scene while the second is in progress. Confirm that viewing or commenting does not count as approval, and that both scenes can be reviewed together when the episode draft is ready.
2. Test an unavailable asset and a stale camera proposal separately. Show a useful blocked state, preserve current work and avoid duplicated edits after retry or reconnect.
3. Test the scope against the actual host, then unshare. Verify that only authorized context is available while shared and that state is withdrawn afterward. Record which activity signals really arrived from the host.
4. Accept or undo an edit from the studio, close and reopen, and identify the correct draft and version from its record. Record build, fixture, affected shots and exact limits in the version handoff.

## Proposed detail for this beta

Keep the first scoped capability on one scene. Expose which scene the agent can inspect, which operation it proposes and which revision the proposal was based on. Review at the studio’s current shot and allow the same undo entry as a local edit.

**Witness case.** Disconnect or withdraw sharing during a proposal. Reopen the scene, confirm the prior saved version is intact, and verify that reconnecting does not duplicate work or silently restore access.
