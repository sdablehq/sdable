---
type: Engineering Capability
title: Local test workbench
description: Select OpenSpec scenarios, run tests and inspect evidence on your Mac.
tags: [sdable, testing, engineering]
status: draft
generated:
  by: codex/gpt-6
  at: "2026-12-24T03:23:50Z"
sources:
  - id: behavior
    resource: "../../../openspec/specs/release-verification/catalog/spec.md"
    title: Behavior
  - id: existing
    resource: "../../../openspec/specs/release-verification/run/spec.md"
    title: Existing
  - id: placement
    resource: "../../../openspec/specs/release-verification/distribution/spec.md"
    title: Placement
  - id: repository
    resource: "../../../quality/contracts/workbench-api.md"
    title: Repository
  - id: commands
    resource: "../../../package.json"
    title: Commands
  - id: typecheck
    resource: "../../../quality/typecheck.ts"
    title: Typecheck
  - id: type-policy
    resource: "../../../tsconfig.base.json"
    title: Type policy
---

[简体中文](../testing-workbench.md) · [Documentation](index.md)

# Find and run tests

Browse Spec → Requirement → Scenario. A binding identifies the test intended to cover a scenario. A passing group command only proves the scope and result actually reported. The writable catalog is `quality/catalog/definitions.json`. The local run is the execution record. Allure can rebuild a read-only report.[^behavior][^existing][^repository]

From a configured development checkout run the following commands.[^commands]

```sh
pnpm quality:setup
pnpm quality:workbench
```

Open `127.0.0.1:4174` or set `SDABLE_WORKBENCH_PORT`. The UI and CLI share one runner. Use `pnpm test:fast`, `pnpm test:full` or `pnpm test:fast --workers 2 --no-report`. Empty selections do not run everything. Browse plans with `pnpm check -- --list`.

# Maintain coverage

A scenario needs attention when its requirements, baseline or executable tests change. A changed parent affects all children. A title match can suggest a rename. It cannot transfer evidence. Complete bindings still require execution. Shared tests run once.

Explicit maintenance freezes the full pending scope, independent of UI filters. An authenticated local Codex CLI can propose changes in read-only batches. The workbench checks ownership, paths and revision before writing generated tests under `quality/generated/` and publishing catalog references. Already committed batches survive later failures. Shared, manual, multi-step, native and agent-driven cases may require manual work. A catalog update cannot record a pass.

# Interpret results

Keep unit tests near the source. Put integrations, end-to-end tests and shared fixtures in `quality/`. Rust test modules require test-only compilation. Check discovery, execution, framework receipts and production artifact isolation separately.[^placement]

Use Node.js 24+ for repository scripts. `pnpm typecheck` covers product and build projects. The catalog also checks test references through `quality/typecheck.ts`. Projects share strict TypeScript settings.[^typecheck][^type-policy]

Each run freezes code, specifications, catalog, selections, options and applicable inputs. Missing product materials produce an unavailable environment. Skips, failures, cancellation, timeouts and incomplete work remain distinct from passes. Old runs keep their original results. Desktop, provider and upgrade checks require their own environments and evidence.

[^behavior]: [catalog/spec.md](../../../openspec/specs/release-verification/catalog/spec.md)
[^existing]: [run/spec.md](../../../openspec/specs/release-verification/run/spec.md)
[^placement]: [distribution/spec.md](../../../openspec/specs/release-verification/distribution/spec.md)
[^repository]: [contracts/workbench-api.md](../../../quality/contracts/workbench-api.md)
[^commands]: [../package.json](../../../package.json)
[^typecheck]: [quality/typecheck.ts](../../../quality/typecheck.ts)
[^type-policy]: [../tsconfig.base.json](../../../tsconfig.base.json)
