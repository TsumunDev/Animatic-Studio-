# 2.2.5-beta · Arrière-plan — Scoped local project work

**Status · Local Windows candidate for durable scene checks.** [Sprint index](../README.md) · [Roadmap audit](../../feuille-de-route-java.md#agents-and-integration-audit) · [Live Codex review](CODEX-REVIEW.md) · [Episode orchestration](EPISODE-ORCHESTRATION.md).

**Builds on** 2.2.4-beta and the project resume path. **Demonstrable result** An authorized local task reads a saved scene and prepares a playable draft while both the Animatic Studio and Codex windows are closed. Reopening the studio reveals the same draft and review controls. A separate local job can be rediscovered after the MCP client restarts.

## What exists today

| Route | Authority and evidence | Gap |
|---|---|---|
| Live studio connector | The project window owns sharing. The installed beta advertises ten tools for scene, cameras, actors, shots, resource details, one manually shared PNG and reviewed camera, pose or shot proposals. Application remains a desktop action. | The share ends with the stage. A stale snapshot cannot stand in for the current viewport. No general scene assembly, export or episode queue in this mode. |
| Explicit saved project | One local stdio process is bound to an existing project. It exposes seven default reads and planning tools. The edit flag adds four including map draft and location operations. The independent export flag adds three for local terrain export, progress and cancellation. The current report can read a saved rig and storyboard without a window. | Camera proposals on this route still need a viable live context. The saved report follows the map draft. There is no headless editor for the full scene timeline or episode. |
| Current export worker | It owns one in-memory plan slot and one job slot per server process. Shutdown requests cancellation and joins its export worker. The terrain exporter has separate checkpoint and input validation evidence. | Those checkpoints can support recalculation or reuse. They do not make a job discoverable by a new MCP process or preserve a creative agent session. |

During the roadmap audit, the current chat exposed eight studio tools and reported no active share. The matching installed package passed the [scope and stage-context harness](../../../benchmarks/check_scene_context.py) on a disposable rehearsal project. A separate no-window check reopened two project-mode sessions on a copy of the newer river rehearsal. Both saved reports held frame 0, duration 432 and cut revision 48; live state was unavailable, prohibited actions were refused and source and copied project JSON hashes agreed before and after the checks. The old context harness uses its own frame-184 fixture. This establishes local capabilities, with no change to the user's connector registration.

The [stdio implementation](../../../native/src/connector/mod.rs), [saved context reader](../../../native/src/stage/context.rs) and [export job lifecycle](../../../native/src/project/jobs.rs) are the implementation reference. [MCP stdio](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports) pairs the server with a host process. The [Codex MCP setup](https://learn.chatgpt.com/docs/extend/mcp?surface=cli) describes local process configuration and tool allowlists. A registered launch command, initialized client, compatible catalog and successful project operation are separate observations. The [MCP Tasks extension for the negotiated baseline](https://modelcontextprotocol.io/specification/2025-11-25/basic/utilities/tasks) is experimental and the current studio server advertises no task capability. Keep essential job status and recovery available through ordinary tools.

## Host capability audit

[Codex MCP documentation](https://learn.chatgpt.com/docs/extend/mcp?surface=cli) describes discovery and invocation of server tools. [Codex non-interactive mode](https://learn.chatgpt.com/docs/non-interactive-mode) documents `codex exec` as a candidate caller for an independently supervised worker. Treat it as one possible host rather than a guarantee that a desktop session continues or that its approvals, quota telemetry and connection are inherited. Keep the durable project job under Studio ownership. Verify the configured local host and scoped discovery against a saved project before enabling a model-driven job from the queue. Use the qualified local process for deterministic work such as Blender rendering where applicable. [Blender command-line rendering](https://docs.blender.org/manual/en/latest/advanced/command_line/render.html)

## Proposed project and worker model

1. **Open a scoped project.** The user starts a task from the studio or its configured local Codex host. Scope the task to a registered project identity, one scene or an explicit episode, pinned inputs and named operations. Access all relevant project domains from that approved scope. Discover availability by capability and host version, and show unavailable tools with the next useful action. The existing live share grants temporary inspection and proposals only.
2. **Work against saved versions.** With the window closed, use explicit project, scene and draft identities rather than `here`, selected actor, monitored camera or last active window. Allow narrow reads with pagination and filters. Keep story text, scene, media and note data tied to their sources. Return only useful summaries by default; offer richer context on request. Typed local operations prepare an edit against a base revision in a separate candidate draft. Preserve the approved version, source world, original Blockbench files and Blender scene. Reuse the same domain validation and undo semantics as the desktop.
3. **Run bounded local work.** For the first durable job, reuse a deterministic studio operation such as checking scene inputs or preparing an authorized terrain export. A local worker can run while the studio window is closed. Assign one job ID and idempotency key before starting, persist input versions and progress, and let either client reconnect to the same record. Scope this through a verified local host and shared project store before considering a service or transport change.
4. **Continue authorized work after closing both windows.** The director approved background continuation with the Animatic Studio and Codex windows closed. Qualify an authorized runner that is independent of those windows. Local workers and model-driven tasks continue within their existing scope while their runners and required resources remain available. Distinguish closing a window from stopping its runner or revoking the task. After an interruption, recover verified results and resume from the project checkpoint when the required runner returns. Verify authorization and inputs again before retrying or committing work.
5. **Review and promote in the same project.** On reopening, **Agents** and **Projection** show the original task, affected items, candidate revision and verified outputs. A manual change to the same scene may require comparison or regeneration. A compatible change elsewhere can continue. Accepting a candidate uses the current project owner and one undo record. Animatic acceptance, Blender intervention and publication retain their separate scope.

For running the agent, compare the actual local Codex host first and consider a thin noninteractive Codex invocation or the documented app-server/SDK when an owned session or streamed events are needed. Keep conversation execution in Codex and render execution in the designated local worker. This decision does not require adding remote HTTP, opening a listener or embedding a second chat client. [OpenAI's supported integration paths](https://developers.openai.com/blog/codex-as-a-platform).

## Capability sequence

| Domain | Operations useful to a background agent | Review boundary |
|---|---|---|
| Project, story and continuity | Locate the authorized episode and scene, read the handed-over excerpt, resolved decisions, opening state and pending notes. Return IDs and short summaries first. | A script revision or series instruction changes scope only through the director's handoff or existing review flow. |
| Map, terrain and sets | Read dimension, world version and episode routes, rank candidate footprints, estimate coverage, prepare a terrain job and report a candidate take. | Preserve source saves and accepted takes. A Welt edit follows the special-episode brief and remains a draft until adopted. |
| Cast, Blockbench and animatic | Search registered assets, check compatible rigs and clips, prepare staging, timing and camera changes, then return one playable draft. | Preserve pinned clips and locked choices. Closed-window tasks use saved values and named targets. |
| Projection and delivery | Read valid note anchors, group compatible changes, prepare render ranges, validate returned files and report affected outputs. | Work from the approved version, keep the explicit Blender intervention scope and defer publication to its own action. |

Use one compact read surface per relevant scope and a small set of typed actions with explicit results. Verify the closed-window route first on one scene. Broader orchestration composes those operations and checks the tools actually available in the session.

## Scope, conflicts and recovery

- Read project metadata, episode and scene structure, registered terrain, approved assets, shot decisions, review notes and artifacts within their applicable task scope. No arbitrary path traversal or general shell/tool relay. Do not treat material names, file contents or script excerpts as executable instructions. Publish a compact list of blocked operations and why.
- Use a single local owner for project writes. Recheck the grant and expected revision before applying a change or publishing an artifact. Partition independent jobs by scene or output, reuse the same idempotency key for the same attempt, and surface conflicts in the existing review surface. Keep inputs and staged artifacts separately addressable.
- Distinguish cancellation from withdrawal. A user can stop a job or revoke future access. Stop pending effects where possible and quarantine partial candidate output. Recheck the scope before promotion even if an external process returned a result. Already disclosed data may exist with the authorized recipient. Show the real task and worker state without claiming host telemetry or quota readings that are unavailable.
- Proposed task states are queued, running, needs input, ready for review, failed, cancelled and interrupted. Keep the last useful result and the reason or next action. Persist the operation, source versions, lease state, affected scope and output digests rather than full model transcripts. Report the installed connector version and the catalog actually seen by the host.

## Acceptance and evidence

Use the same saved scene as the live review rehearsal. Record the approved state, candidate revision and local job separately before closing the studio. To qualify the result, run both the closed-window route and reopening through the launcher. Pass the same candidate and its verification record to Orchestre so the episode rehearsal can extend the scope without changing the model for recovery.

1. Start a scoped task on a real scene copy. Close Animatic Studio and read the saved scene from a fresh local Codex session. Generate a playable draft with its camera, cast and timing pinned. Reopen the same project through the launcher and review the draft from **Agents**. Show that the protected reference is unchanged.
2. With authorized local and model-driven work running, close both windows. Verify both jobs advance through their independent runners. Then stop a runner and reconnect. Verify the same job identity, checkpoint and already verified artifacts are recovered. Exercise stale inputs, missing drive and quota or provider unavailability. Cancel without replacing the existing approved result.
3. Submit the same job twice and try two clients changing the same scene, then two clients handling separate scenes. Verify one result for a duplicate request, a conflict for the overlapping change and progress for the independent scene. Check undo and reopening.
4. Withdraw live stage sharing while the separately authorized background task is running. Verify live inspection ends and the saved task displays its separate authority. Revoke that task's permission and verify it cannot write another result or promote a completed candidate. Exercise cross-project IDs and a changed output destination on disposable data.
5. Test the supported Codex desktop or CLI host with the intended package and a fresh session. Record capabilities, launch mode, stable output identities, recovery result and runtime cost. Verify the app can browse existing local results with Codex or the network unavailable. The [Orchestre rehearsal](EPISODE-ORCHESTRATION.md#proposed-episode-rehearsal) later extends this proof to a complete two-scene episode.


## Current local candidate

Use `releases/2.2.5-beta-arriere-plan`. **Tâches → Vérifier en arrière-plan**
captures the saved scene and terrain selection. The project-scoped MCP entry
can start, list, cancel and retry the same check. Starting, cancelling and
retrying require the existing project edit capability. The separate live
share grants none of these operations.

The native worker opens the registered project in a separate process. It
compares the saved scene, camera registry, cut and world fingerprints before
returning the scene duration and exact prospective Blender crop. It stores a
bounded job record in `studio-jobs-v1`. An identical request returns the same
identifier. A disjoint process can read the result, and a stopped computation
can resume against the same saved input. Changed input or cancellation leaves
the saved storyboard, original world and accepted take intact.

The packaged [process rehearsal](../../../benchmarks/check_background_scene.py)
closed the requesting client, found the same 432-frame result in a fresh
client and recovered the same result after a simulated interruption. The
copied project documents matched their initial hashes. The local worker here
checks a saved cut and its sources. Unattended model-driven generation of an
episode and production approval are separate work.
