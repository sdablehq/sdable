---
type: Engineering Capability
title: Engineering checks and Golden Journeys
description: Verify user and maintainer outcomes in the desktop app.
tags: [sdable, testing, engineering]
status: draft
generated:
  by: OpenAI Codex
  at: "2026-12-31T08:40:30Z"
sources:
  - id: journeys
    resource: ../../../docs/plans/golden-journeys.md
    title: Golden Journeys
  - id: commands
    resource: ../../../package.json
    title: CLI
  - id: behavior
    resource: ../../../openspec/specs/release-verification/catalog/spec.md
    title: Release verification
---

[简体中文](../testing-workbench.md) · [Documentation](index.md)

# Golden Journeys

Pick a [user or maintainer goal](../../../docs/plans/golden-journeys.md) and run it in the actual desktop app. A user might deliver a change with a custom Claude configuration. A maintainer might check every supported Agent from Settings, one real conversation each. Report each result separately, including anything blocked by missing credentials.[^journeys]

Record the version, starting state, observed outcome and unverified paths with the PR or release. Use disposable copies for destructive operations. Keep secrets out of evidence.

# Engineering checks

Run `pnpm test:fast` from the repository root for architecture, strict types and release structure. Before the first offline check run `cargo fetch --locked --manifest-path quality/checks/rust-imports/Cargo.toml`. Native tools read the working tree and report failures directly.[^commands]

On a prepared Mac, `pnpm test:full` and `pnpm check:release` also build Rust and the frontend, exercise storage migrations and inspect the existing app package. The historical commit must be available locally. Use an isolated checkout and a matching app for release verification. These commands do not run app journeys.[^behavior]

See [individual commands](../../../quality/README.md). Historical reports remain tied to their original runs.

[^journeys]: The journey guide lists starting points, real actions and outcomes.
[^commands]: The root package defines the CLI commands.
[^behavior]: The release verification specification separates engineering results from app outcomes.
