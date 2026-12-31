---
type: Capability
title: Change descriptions and OpenSpec
description: Keep user intent separate from a confirmed implementation plan.
tags: [sdable, change, openspec]
status: stable
generated:
  by: codex/gpt-6
  at: "2026-12-24T03:23:50Z"
sources:
  - id: definition-delta
    resource: "../../../openspec/specs/change-definition/fixed-material/spec.md"
    title: Definition delta
  - id: revisions
    resource: "../../../openspec/specs/change-definition/revisions/spec.md"
    title: Revisions
  - id: host-save
    resource: "../../../openspec/specs/change-definition/delivery/spec.md"
    title: Host save
---

[简体中文](../change-definition.md) · [Documentation](index.md)

# Describe the work

A change has a `title` and a `description`. Write intent, boundaries and desired outcomes in the description, even when the approach is uncertain. An optional OpenSpec package adds a proposal for scope and impact, a design for technical decisions, specs for requirements and scenarios, and tasks for implementation.[^definition-delta]

The description appears above the document tabs. If a valid plan is missing, the description stays visible. Changing the base branch requires confirmation and clears the plan and derived requirements. Canceling, viewing the page or receiving commits on the same branch leaves them intact.

You can select snapshots as reference material in a new draft. Starting from a snapshot preselects that version. Selecting a snapshot creates no requirements. Link each selected snapshot to one or more existing requirements in the definition, or remove it from the draft. Check the scope before confirmation. Implementers and reviewers use the same pinned versions. Changing a reference or its scope requires a new confirmation.

# Create and revise a plan

Use `sdable_create_change` for lightweight creation. Agents prepare plans with `sdable_create_definition_plan`, `sdable_edit_definition_plan` and `sdable_list_definition_plans`. After a person confirms the exact review in the dedicated UI, the host sends the saved review to Core. A project plan creates a separate draft. Saving into an existing draft retains its description.[^host-save]

Retries use the same command, review and source commit. A disconnection or newer unconfirmed proposal does not revoke an accepted save. A version conflict prevents overwriting newer work. If creating files fails after draft creation, retry the same draft.

During execution `sdable_propose_definition_revision` proposes a revision. Its description must match the current intent or the user's separately submitted revision. Applying it requires confirmation. The execution snapshot is called FrozenDefinition.[^revisions]

# Evidence

Old fields and chat messages cannot substitute for approval. Recovery requires the original review, confirmation, turn and materials. Earlier checks covered persistence, host targets, local MCP transport and browser tabs. Codex, Claude Code, Cursor and OpenCode share the host entry point. Each live provider still needs independent verification.

[^definition-delta]: [fixed-material/spec.md](../../../openspec/specs/change-definition/fixed-material/spec.md)
[^revisions]: [revisions/spec.md](../../../openspec/specs/change-definition/revisions/spec.md)
[^host-save]: [delivery/spec.md](../../../openspec/specs/change-definition/delivery/spec.md)
