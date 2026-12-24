---
type: Capability
title: Permissions and governance
description: Keep one-time permissions separate from domain decisions.
tags: [sdable, agent-capabilities]
status: stable
generated:
  by: codex/gpt-6
  at: "2026-12-24T03:23:50Z"
sources:
  - id: provider-protocol
    resource: "../../../../openspec/specs/agent-collaboration/provider-protocol/spec.md"
    title: Provider protocol
  - id: session-interactions
    resource: "../../../../openspec/specs/agent-collaboration/session-interactions/spec.md"
    title: Session interactions
---

[简体中文](../../agent-capabilities/authority.md) · [Documentation](../index.md)

# Approving an operation

The host applies its policy to ACP `session/request_permission`. When a decision is needed, it shows a permission prompt. The response uses `allow_once` or `reject_once`. If the corresponding option is missing, the request is canceled. A general answer or form cannot expand a sandbox, grant file access or confirm a definition.[^provider-protocol]

# Domain tools

Project, change, definition, evidence and settings tools are admitted for the current session and turn. Core enforces the operation's constraints. Only a person can provide the required confirmation or acceptance. Tool discovery and successful tests cannot grant approval.[^session-interactions]

For Codex, Claude Code and OpenCode, ACP permissions and admitted tools pass through host policy and existing handlers. Cursor in the 0.2 series uses the local SDK. Check its negotiated capabilities separately. Never substitute permanent approval for an unsupported permission.

The host separates transport, permission policy and interaction handling under `apps/desktop/host/src/agent_runtime/`. Tests for once-only responses and session isolation do not certify every provider prompt. See [user interactions](human-interaction.md).

[^provider-protocol]: [provider-protocol/spec.md](../../../../openspec/specs/agent-collaboration/provider-protocol/spec.md)
[^session-interactions]: [session-interactions/spec.md](../../../../openspec/specs/agent-collaboration/session-interactions/spec.md)
