## Context

See proposal.md. Existing call sites resolve the managed CLI below `resource_dir/openspec/package`, use the selected Node runtime, and construct commands in `crates/sdable-core/src/openspec/*`. `managed_tools.rs` also copies a project-local CLI snapshot, and Agent context currently tells consumers to invoke that path directly. Packaging stages the package and its dependency closure as separate runtime resources.

The current active Change `unify-managed-process-execution` owns general process lifecycle. This Change depends on that execution contract but only owns the OpenSpec-specific command identity and environment boundary.

The cross-Wave owner, seam, invariant and CR rules are frozen in
`c1-openspec-architecture-contract.md`.

## Goals / Non-Goals

**Goals:**

- one typed OpenSpec gateway;
- explicit runtime and Node basis;
- isolated global config/data/profile;
- stable JSON and error contracts for future runtime upgrades;
- no executable authority through PATH.

**Non-Goals:**

- upgrading the staged OpenSpec version in this prerequisite slice;
- external download/install;
- changing Project OpenSpec files or schema;
- redefining Requirement semantics.

## Decisions

### Runtime descriptor and command plan

Use a small Core-owned descriptor containing the explicit Node command, CLI entry, runtime identity and isolated environment roots. The resource directory, Node command and resolved CLI must be absolute. The manifest also carries the package and CLI file digests; the resolved CLI is canonicalized and must remain inside the canonical runtime resource.

The gateway accepts typed operations, not arbitrary argv. It constructs the process plan and submits it to the existing injected `CommandExecutor`, whose shared managed-process owner retains timeout, cancellation, supervision and reclamation.

The gateway returns raw stdout/stderr/status and transport-level failure. Canonical JSON decoding, envelope invariants and semantic OpenSpec error classification belong to the prerequisite projection adapter.

### Environment isolation

Per command, set explicit `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, Windows config/data equivalents and PATH policy, and remove unsafe inherited OpenSpec/Node injection variables. The isolated roots are Sdable-owned and never the user's global config.

The child PATH starts with the selected Node directory. Unix additionally exposes the OS-owned `/usr/bin` and `/bin` so Node shims can use basic system utilities; the user's PATH is never inherited and OpenSpec is never resolved through PATH.

### Project authority

The gateway never copies Project `openspec/` into a private authoritative store. It receives an exact Project root or managed worktree. Project files remain the semantic authority. The runtime manifest is the single generation input for package, version, Node floor, integrity and CLI entry; actual command results are rejected when their reported root differs from that exact scope.

## Risks / Trade-offs

- The separately owned runtime upgrade may change the package version and Node
  floor. This Change requires staging, readiness and execution to consume the
  resulting manifest rather than duplicating release constants.
- Temporary isolation directories add minor filesystem work per command; they do not scan user state.
- Node shims that require tools from user-owned directories remain outside the supported boundary; selecting a direct Node executable is preferred.
- The Agent-facing project-local tool snapshot remains a separate execution entry in this slice. It consumes the verified nested runtime identity, while its migration to the typed gateway remains outside this Change.

## Migration Plan

Introduce the gateway with the current staged runtime, migrate current operations, delete feature-local command construction, verify hostile global environments, then perform runtime upgrade in a follow-up Change.
