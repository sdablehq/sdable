## Context

See proposal.md. `crates/sdable-core/src/openspec/filesystem.rs` currently scans Markdown and owns `parse_requirements`; `change_operations.rs` already consumes official `show --json --deltas-only`. Core exposes both through the same `openspec` module, so callers cannot tell which semantic authority produced a document.

The active Change `adopt-latest-openspec-plan` owns the behavior that replaces fixed four-document Definition handling with complete native OpenSpec result versions. This prerequisite Change only implements its canonical semantic read boundary; it does not duplicate or replace that behavior delta.

The cross-Wave owner, seam, invariant and CR rules are frozen in
`c1-openspec-architecture-contract.md`.

## Goals / Non-Goals

**Goals:**

- one DTO/decoder for Current Specs and complete-result Specs;
- names preserved;
- local Markdown semantic parser deleted;
- explicit CLI-unavailable behavior.

**Non-Goals:**

- full native Definition versioning and acceptance semantics;
- the active Definition writer's whole-`specs/` replacement set and nested
  capability write validation;
- schema changes;
- UI redesign;
- persisted projection database.

## Decisions

### Prerequisite runtime upgrade

OpenSpec `1.10.0` does not expose Requirement or Scenario names in its JSON parser. This Change therefore depends on an explicit runtime upgrade to `2.1.1` whose package declares Node `>=22.20.0`, or an equivalent managed standalone artifact. Business commands use the configured Node and report its actual execution result. No lossy “name optional” production adapter is accepted as completion.

### Shared projection model

Define one OpenSpec Requirement/Scenario/Spec projection in Core. Current Specs use `show <spec> --json --type spec`; complete result Specs use the material produced by the active plan. Change delta JSON may be retained only as authoring diagnostics. It is not acceptance authority.

### Filesystem boundary

`OpenSpecCatalog::inspect` may keep file inventory and physical fingerprints, but Requirement content comes from the official JSON projection. Neither the Rust `parse_requirements` nor quality `parseScenarios` semantic parser survives.

Inventory follows the managed CLI's discovery shape: nested capability
`spec.md`, no root-level `specs/spec.md`, no dot entries and no followed
directory links. A contained `spec.md` file link remains readable. Git-frozen
Definition material keeps its existing regular-file and no-link boundary.

### Cache and unavailable behavior

Projection uses one bounded, process-local immutable cache. Entries are keyed by
the official CLI identity, parser contract version, Spec identity, source
digest and project schema/config digest. The source and context digests are
checked before reuse and again after a fresh CLI read so a file or schema
change cannot be published under an older semantic snapshot. No database or
second persistent authority is introduced.

The context digest follows the schema/config paths accepted by the pinned CLI,
including supported file or directory symlinks, and rejects directory cycles.

A semantic read unavailable due to CLI failure returns the managed runtime
error. Inventory remains readable only as physical paths, titles, fingerprints
and raw display material.

## Risks / Trade-offs

- Current reads become dependent on the managed runtime. This is explicit capability dependence, not a silent regression.
- A naive Current Spec migration would spawn one process per Spec; an immutable snapshot cache keyed by source digest and CLI/parser version is required.
- Current UI needs a separate raw source snapshot because `2.1.1` Requirement/Scenario JSON is normalized display semantics, not byte-preserving Markdown.

## Migration Plan

First land the managed `2.1.1` runtime upgrade. Then add the shared official projection, migrate Current Spec and quality consumers, delete both Markdown semantic parsers, and verify parity with `adopt-latest-openspec-plan`.
