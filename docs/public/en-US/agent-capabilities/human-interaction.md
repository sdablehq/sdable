---
type: Capability
title: User interactions
description: Understand the answers, form data and URL responses an agent can request.
tags: [sdable, agent-capabilities]
status: stable
generated:
  by: codex/gpt-6
  at: "2026-12-24T03:23:50Z"
sources:
  - id: session-interactions
    resource: "../../../../openspec/specs/agent-collaboration/session-interactions/spec.md"
    title: Session interactions
  - id: spec-impact-routing
    resource: "../../../../openspec/changes/route-change-discussion-by-spec-impact/specs/change-definition/spec.md"
    title: Spec impact routing
  - id: codex-bottom-pane
    resource: "https://github.com/openai/codex/blob/1715e55076737158ba61d43158ede504de6d4ce1/codex-rs/tui/src/bottom_pane/mod.rs"
    title: Codex bottom pane
---

[简体中文](../../agent-capabilities/human-interaction.md) · [Documentation](../index.md)

# Questions and forms

`sdable_request_user_input` presents one to three identified questions with options and descriptions. A person can select an option, provide custom text or cancel. Successful answers return in `answers`.

The proposal for unbound project sessions routes changes affecting requirements or scenarios to a full review. Direct work remains subject to existing permissions. Ask for missing facts when scope is unclear. Preserve unrelated edits and inspect the Git state before retrying an interrupted commit.[^spec-impact-routing]

`sdable_request_form` accepts a flat `requestedSchema` with 1–12 fields. Supported types include strings, numbers, integers, booleans and string choices with required fields and finite bounds. Nested schemas, secrets and arbitrary extensions are unsupported. Successful submission returns `action=accept` and structured `content`. Rejection and cancellation remain distinct. Validation failures allow correction, including unknown fields.

# Links and native requests

`sdable_request_url` carries a message and an HTTPS URL. Opening the browser requires an active request and a deliberate action. Accepting only confirms a user response. External login or authorization requires separate evidence.

The bottom panel keeps drafts and attachments while leaving history and navigation available. Escape cancels the request when focus is inside the panel. The layout draws on the public Codex TUI composer pattern.[^codex-bottom-pane]

ACP `elicitation/create` form and URL modes use the same host lifecycle. Each reply is bound to the original RPC, session and turn. Unsupported schemas fail explicitly. Timeout, disconnection and late replies cannot settle another request.[^session-interactions]

# Verification scope

For Codex, Claude Code and OpenCode, test shared tools and negotiated native modes separately. Cursor now uses a local SDK. Earlier live Codex checks included a synthetic form, declining a URL and continuing execution. Browser and protocol tests cover lifecycle and validation. Other provider combinations and native external-browser launch require independent checks.

[^session-interactions]: [session-interactions/spec.md](../../../../openspec/specs/agent-collaboration/session-interactions/spec.md)
[^spec-impact-routing]: [change-definition/spec.md](../../../../openspec/changes/route-change-discussion-by-spec-impact/specs/change-definition/spec.md)
[^codex-bottom-pane]: [bottom_pane/mod.rs](https://github.com/openai/codex/blob/1715e55076737158ba61d43158ede504de6d4ce1/codex-rs/tui/src/bottom_pane/mod.rs)
