## Purpose

Define a versioned Sdable governance asset and immutable Change binding without
turning the machine profile, Project configuration or Change sidecar into a
second semantic authority.

## ADDED Requirements

### Requirement: Managed workflow profile has one isolated baseline

Sdable-managed OpenSpec execution SHALL use an isolated global configuration.
Operations that materialize workflows SHALL use the `core` baseline. Other
operations SHALL inherit the isolated environment but SHALL NOT invent a profile
readiness gate. A Project or Change SHALL NOT pin or own a workflow profile.

#### Scenario: User global custom profile differs

- **WHEN** the user's global OpenSpec configuration selects the `custom` profile and a managed command materializes workflows
- **THEN** the command SHALL use isolated global roots and the `core` baseline
- **AND** the user's profile file SHALL remain unchanged

#### Scenario: Managed profile baseline is unavailable

- **WHEN** init/update workflow materialization cannot apply the managed core profile baseline
- **THEN** that operation SHALL fail closed with the runtime/profile error
- **AND** SHALL NOT fall back to user-global configuration

### Requirement: Versioned governance package has exact identity

Sdable SHALL treat an OpenSpec schema and an optional Sdable governance model as
separate versioned responsibilities delivered in one governance package. The
OpenSpec CLI SHALL own schema structure, templates and artifact workflow. Sdable
SHALL own governance-model identity and later Context Map semantics. A governance
model declaration SHALL contain exact `name`, positive integer `version` and
exact `compatibleSchema` fields without unknown fields.

#### Scenario: Sdable governance schema validates

- **WHEN** the managed runtime supplies `sdable-schema-v1`
- **THEN** OpenSpec SHALL validate its schema and templates through the managed CLI
- **AND** Sdable SHALL resolve the same schema directory and verify its declared governance-model identity

#### Scenario: Governance model identity is malformed

- **WHEN** the governance package declares an incompatible or malformed governance-model identity
- **THEN** the Sdable governance validator SHALL reject the package before Project selection or Change creation
- **AND** SHALL NOT infer a missing model version or digest

### Requirement: Change fixes exact governance identity

Each managed Change SHALL pin the exact resolved schema source, version and tree
content, plus optional governance-model content, in a Change-owned sidecar. This
applies to pure, Sdable and project-local external schemas. The native OpenSpec
schema name SHALL remain the sole name authority in `.openspec.yaml`; the
sidecar SHALL bind that name's immutable source/content identity.

#### Scenario: Change created under managed governance

- **WHEN** Sdable creates a Change with a pure, Sdable or external schema
- **THEN** the native Change metadata SHALL name that schema
- **AND** the governance sidecar SHALL record the exact source, version, schema digest and optional model identity before admission

#### Scenario: Governance pin creation fails

- **WHEN** native Change creation succeeds but sidecar publication or final binding validation fails
- **THEN** Sdable SHALL retain the Change material as quarantined and not admit it as a valid governed Change
- **AND** the owning creation command SHALL remain the recovery identity for retry
- **AND** recovery SHALL NOT delete possibly user-authored Change content

#### Scenario: Same-name schema is shadowed or changed

- **WHEN** a project-local schema with a pinned managed name resolves to different content
- **THEN** Sdable SHALL reject the governed Change operation
- **AND** SHALL NOT substitute the differently resolved schema

#### Scenario: Accepted schema links contribute to identity

- **WHEN** a schema root, schema file or template link accepted by the managed OpenSpec runtime is encountered
- **THEN** governance identity SHALL follow supported links contained in the owning Project/worktree or verified package and hash dereferenced content
- **AND** a dangling, cyclic or template-escaping link SHALL fail closed

#### Scenario: User global schema has the selected name

- **WHEN** the user-global schema store contains a schema with the selected name
- **THEN** managed resolution SHALL remain within isolated configuration and data roots
- **AND** SHALL NOT read, register or substitute that user-global schema as a shadow

#### Scenario: Project default upgraded

- **WHEN** a Project explicitly changes its default schema for future Changes
- **THEN** new Changes SHALL pin the new default
- **AND** existing Changes SHALL retain their original native schema name and sidecar identity
- **AND** existing metadata, pins and schema material SHALL remain unchanged
- **AND** changing material already used by a Change SHALL require a separate explicit Change

#### Scenario: Pinned content is missing

- **WHEN** a Change pin names a schema or model whose exact content is unavailable
- **THEN** the governed read or write SHALL fail closed with the binding error
- **AND** SHALL NOT use the current default or another installed version

### Requirement: Governance binding follows owned material

Schema-consuming Change operations SHALL validate the pin against the
worktree/checkout that owns the Change material. Running SHALL use bound Change
Workspace material, not mutable Project source. External schema material SHALL
remain Project Git material rather than a second copied schema body. Native
material without a sidecar SHALL remain unbound until explicit binding from its
native schema metadata.

#### Scenario: External schema source changes after Change creation

- **WHEN** a Project source checkout changes an external schema after its Change has bound workspace material
- **THEN** Running SHALL continue to validate the schema in that bound Change workspace
- **AND** the Project source edit SHALL NOT become a Running blocker or implicit schema migration

#### Scenario: Legacy Change has no governance pin

- **WHEN** a pre-Wave-4 Change has native schema metadata but no governance sidecar
- **THEN** ordinary reading SHALL remain available
- **AND** schema-consuming write or execution SHALL fail closed until an explicit bind records the exact current schema identity
- **AND** a missing native schema name SHALL NOT be inferred from the Project default

#### Scenario: Agent-created native material has no pin

- **WHEN** Agent-facing OpenSpec material or direct native CLI usage creates a Change without the Sdable sidecar
- **THEN** schema-consuming admission SHALL fail closed as unbound material
- **AND** appearance after Wave 4 SHALL NOT be treated as an implicit managed bind
