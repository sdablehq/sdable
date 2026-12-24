---
type: Architecture
title: Agent capability model
description: Understand which layer owns requests, permissions and delivery decisions.
tags: [sdable, agent-capabilities]
status: stable
generated:
  by: codex/gpt-6
  at: "2026-12-24T03:23:50Z"
sources:
  - id: sdable-baseline
    resource: "SDable repository at revision 72b8a8d90; apps/desktop/host/src/agent_runtime and openspec/specs/agent-collaboration"
    title: Sdable baseline
  - id: session-interactions
    resource: "../../../../openspec/specs/agent-collaboration/session-interactions/spec.md"
    title: Session interactions
  - id: turn-surface
    resource: "../../../../openspec/specs/agent-collaboration/turn-surface/spec.md"
    title: Turn surface
  - id: provider-protocol
    resource: "../../../../openspec/specs/agent-collaboration/provider-protocol/spec.md"
    title: Provider protocol
---

[简体中文](../../agent-capabilities/overview.md) · [Documentation](../index.md)

# Responsibilities

Core owns project and change rules, evidence, readiness and human acceptance. The desktop host selects tools for a turn, validates responses and handles persistence, cancellation and recovery. Providers negotiate capabilities and map requests to responses. Agents choose tools and provide results. The UI shows host requests and collects user input.[^session-interactions][^turn-surface][^provider-protocol]

| Capability | Entry point |
| --- | --- |
| [Questions, forms and links](human-interaction.md) | `sdable_request_user_input`, `sdable_request_form`, `sdable_request_url` and negotiated elicitation |
| [Permissions and actions](authority.md) | Permission requests and admitted domain tools |
| [Discovery and lifecycle](integration.md) | `sdable_list_capabilities`, session controller and host broker |

# Connections and historical evidence

In the 0.2 series Codex, Claude Code and OpenCode use ACP. Cursor uses an experimental local SDK. Check the installed connection before relying on a feature. The following tests describe the **0.1.0 preview** on 2026-12-02 only.[^sdable-baseline]

| Connection | Verified behavior |
| --- | --- |
| Codex ACP 2.6.0 and Codex CLI 0.155.0 | Completed a turn and continued the same provider session after host restart |
| Claude Agent ACP 0.106.0 and Claude Code 2.1.329 | Completed a turn and continued the same provider session after host restart |

Neither build advertised readable history through `session/load`. Resuming a conversation did not prove message replay. Cursor and OpenCode were not rerun. The earlier external Codex connector used the legacy `sdable.dev/codex-context-observation` key. The official build did not advertise it.

[^sdable-baseline]: SDable repository at revision 72b8a8d90, apps/desktop/host/src/agent_runtime and openspec/specs/agent-collaboration
[^session-interactions]: [session-interactions/spec.md](../../../../openspec/specs/agent-collaboration/session-interactions/spec.md)
[^turn-surface]: [turn-surface/spec.md](../../../../openspec/specs/agent-collaboration/turn-surface/spec.md)
[^provider-protocol]: [provider-protocol/spec.md](../../../../openspec/specs/agent-collaboration/provider-protocol/spec.md)
