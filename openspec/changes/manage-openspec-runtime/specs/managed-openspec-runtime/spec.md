## Purpose

让 Sdable 以显式、隔离且可持续升级的运行时执行 OpenSpec 命令，使 Project 的 OpenSpec 语义材料不受机器级安装、profile 或缓存影响。

## ADDED Requirements

### Requirement: OpenSpec runtime identity is explicit and isolated

Sdable SHALL select the OpenSpec executable from its own runtime manifest and explicit Node basis. It SHALL NOT execute an `openspec` binary found through PATH or infer authority from a user's global OpenSpec installation. The selected runtime SHALL receive isolated machine-level configuration and data roots, while the bound Project's `openspec/` directory remains the only project semantic authority.

#### Scenario: User global OpenSpec differs from Sdable runtime

- **WHEN** a user has another OpenSpec version, custom profile, broken config or executable on PATH
- **THEN** Sdable SHALL execute only its explicitly selected runtime and SHALL keep user global state unchanged

#### Scenario: Selected runtime is unavailable

- **WHEN** the managed executable or required Node basis cannot be resolved
- **THEN** OpenSpec-dependent operations SHALL fail closed with the runtime error and SHALL NOT fall back to a global executable

### Requirement: Runtime identity and command roots are exact

Sdable SHALL derive the complete managed runtime identity and exact command scope from one manifest. Package content and its dependency closure SHALL remain distinct resources. Readiness, staging and execution SHALL consume that same identity without independently pinning a version or accepting an incomplete manifest.

#### Scenario: Manifest identity is incomplete or mismatched

- **WHEN** the managed runtime manifest is missing, malformed, lacks package integrity, or disagrees with its staged package identity
- **THEN** the operation SHALL fail closed with a manifest/runtime error
- **AND** SHALL NOT use a stale version, global executable or incomplete command path

#### Scenario: Nested worktree cannot select a parent root

- **WHEN** an OpenSpec command runs in a managed worktree nested below another OpenSpec project
- **THEN** the command result's reported root SHALL resolve exactly to that managed worktree
- **AND** a different nearest-ancestor root SHALL be rejected before its JSON result is consumed

### Requirement: OpenSpec commands have one owning gateway

All Sdable first-party OpenSpec command execution SHALL pass through one typed command gateway that owns working directory, runtime identity, isolated environment, raw output and command-level failure identity. The gateway SHALL submit execution through the shared managed-process owner; it SHALL NOT redefine process timeout, cancellation, supervision or reclamation. JSON decoding and OpenSpec semantic error classification remain owned by the canonical projection boundary.

#### Scenario: Feature operation uses the managed runtime

- **WHEN** a caller requests OpenSpec root inspection, Change creation, validation, JSON projection or archive
- **THEN** the gateway SHALL execute the selected runtime with the caller's exact Project or managed worktree scope and return the bounded command result

#### Scenario: Agent project tool snapshot remains available

- **WHEN** an Agent needs to invoke OpenSpec inside an Sdable-managed Workspace
- **THEN** the existing project-local managed tool snapshot MAY remain the Agent-facing entry while Sdable first-party commands use the gateway
- **AND** neither path SHALL acquire authority through PATH or a user global OpenSpec installation

#### Scenario: Historical direct execution path remains

- **WHEN** implementation review finds a reachable feature path that directly invokes OpenSpec outside the gateway
- **THEN** the Change SHALL reject completion until that first-party path is removed or converted to the gateway
