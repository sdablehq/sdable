---
type: Integration Policy
title: Discovery and integration
description: Discover the current tools and preserve request identity through completion.
tags: [sdable, agent-capabilities]
status: stable
generated:
  by: codex/gpt-6
  at: "2026-12-24T03:23:50Z"
sources:
  - id: turn-surface
    resource: "../../../../openspec/specs/agent-collaboration/turn-surface/spec.md"
    title: Turn surface
  - id: session-interactions
    resource: "../../../../openspec/specs/agent-collaboration/session-interactions/spec.md"
    title: Session interactions
---

[简体中文](../../agent-capabilities/integration.md) · [Documentation](../index.md)

# Discovery

`sdable_list_capabilities` describes tools actually admitted for this turn. It derives their identities, schemas, effects and mappings from DynamicTools. Duplicate IDs are rejected. The list excludes itself and provider tools outside that scope.[^turn-surface]

# Lifecycle

The host binds a pending interaction to a session and an active turn. It checks the response against the original payload and saves the discussion before returning the result. A failed save leaves the request available for retry. Native form and URL requests preserve their RPC identity.[^session-interactions]

The panel temporarily replaces the composer while keeping drafts and attachments mounted. Remounting retrieves the pending request. Stopping or disconnecting ends the wait. Late, duplicate and cross-session responses are rejected. Restarting cannot manufacture approval.

# Adding a connection

1. Compare existing shared tools, provider support and negotiated native entry points. Codex, Claude Code and OpenCode use ACP. Check the experimental Cursor SDK separately.
2. Adapt tools and native requests to the same host broker and UI. Preserve option descriptions, custom answers, limits, RPC identity and completion notifications.
3. Report unsupported schemas explicitly. Distinguish refusal, cancellation, timeout and disconnect. Keep approvals, secrets and external completion separate.
4. Exercise invalid input, retries, save failure, interruption, late replies, UI recovery and resumed execution. Verify equivalent behavior with a live connection before hiding a shared tool.

Record source support, protocol fixtures, browser tests and live runs separately. Update the OpenSpec change and coverage before adding runtime behavior. See `apps/desktop/host/src/agent_runtime/` for discovery, interaction handling and transport.

[^turn-surface]: [turn-surface/spec.md](../../../../openspec/specs/agent-collaboration/turn-surface/spec.md)
[^session-interactions]: [session-interactions/spec.md](../../../../openspec/specs/agent-collaboration/session-interactions/spec.md)
