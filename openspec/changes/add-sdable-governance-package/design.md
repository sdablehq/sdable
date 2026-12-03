## Context

See proposal.md and
[`implementation-contract.md`](implementation-contract.md). The program shape is
frozen by
`c2-sdable-governance-framework.md`.

Verified OpenSpec `2.1.1` behavior:

- `profile` and `workflows` are global configuration. `init --profile` accepts
  `core` or `custom`; the core profile contains `propose`, `explore`, `apply`,
  `update`, `sync` and `archive`.
- Project default schema is stored as `schema: <name>` in the active supported
  Project config (`openspec/config.yaml` first, then `config.yml`).
- Schema resolution checks project, user and package locations in that order.
  `schema which --json` reports `source` as `project`, `user` or `package`; the
  managed gateway's isolated data roots make `user` invisible.
- Change `.openspec.yaml` stores only a schema name. It has no version or digest
  field and ignores unknown keys.
- `new change --schema <name>` chooses the workflow schema explicitly.
- `schema.yaml` declares the positive integer schema `version`; `schema which`
  and `schema validate` do not return that version.

## Goals / Non-Goals

**Goals:**

- isolate the machine-level profile without mutating user configuration;
- ship one versioned default Sdable governance package;
- keep pure OpenSpec and project-local external schemas valid;
- pin exact Change governance content;
- make upgrades and failure semantics explicit;
- keep the existing OpenSpec runtime/Project semantic boundaries.

**Non-Goals:**

- generate or validate real Context Map content;
- implement Change landing;
- refactor Sdable contexts;
- introduce standalone OpenSpec download or signature policy;
- support arbitrary user-global schemas inside the managed environment;
- add a second persistent governance database or profile selector.

## Decisions

### One managed profile baseline

Every Sdable-managed OpenSpec process uses the existing isolated HOME,
XDG/APPDATA, data and cache roots. Wave 4 fixes workflow materialization
(`init`/`update`) to OpenSpec `core`; user-global custom profile state is
isolated and never inherited. Other commands inherit only the isolated
environment and do not acquire a profile readiness gate. Project and Change
documents do not select or pin a profile.

The same isolation makes a user-global schema invisible to managed resolution.
Wave 4 does not probe the un-isolated user store: such a schema cannot be read,
selected, inherited or used as a pin fallback. A project-local schema that
shadows a reserved managed name is visible and fails closed.

Native `init` owns initial Project bootstrap and may create `spec-driven`.
When another selection was requested, the same initialization workflow
validates it and then routes the final write through the one Sdable Project
config adapter. Direct user, Agent-snapshot or native CLI edits are unmanaged
material: they acquire no cached authority and are validated afresh on use.

The managed runtime manifest declares the `core` workflow-materialization
baseline. Build/runtime validation rejects an unsupported Wave 4 profile value.

This is an `isolate` policy, not an attempt to overwrite or reject the user's
global profile outside the managed process.

### Schema and governance model are separate responsibilities

An OpenSpec schema owns the artifact graph, templates, paths and instructions
understood by the OpenSpec CLI. A Sdable governance model owns Context Map and
Change-landing semantics that OpenSpec does not understand. Wave 4 ships a
strict identity declaration (`name`, `version`, `compatibleSchema`) and its
validator; Wave 5 defines the actual Context Map and landing content.

The two may live in one versioned package. Their failure owners remain separate:
OpenSpec reports schema parse/graph/template failures; the Sdable governance
resolver reports model absence, malformed identity, incompatible schema and
content mismatch. Change admission/closeout consumes that resolved identity in
Wave 5; it does not reimplement schema parsing.

### Versioned default schema

`sdable-schema-v1` is a kebab-case OpenSpec schema. Its directory may contain
`schema.yaml`, regular files below `templates/`, and
`governance-model.yaml`. Only the OpenSpec schema inputs contribute to the
canonical schema digest. The model has its own identity and raw-byte digest. A
separate runtime/package tree digest may cover both for delivery integrity
without replacing either semantic identity.

Schema links accepted by OpenSpec participate in that identity. The resolver
follows project/package schema links only inside the owning Git worktree or
verified package. `schema.yaml` and model links stay inside the canonical schema
root; template links stay inside the canonical `templates/` directory. It
records logical paths and hashes dereferenced bytes; dangling, cyclic or
escaping links fail closed. The target material therefore remains reproducible
from the same commit/package.

The schema is staged into the managed OpenSpec package under
`openspec/package/schemas/sdable-schema-v1`. The existing runtime manifest and
runtime tree identity cover that content. Sdable reads and validates the same
resolved schema directory after `schema which --json`.

Runtime releases retain versioned schema directories used by supported Change
pins. A later default schema is a new versioned directory; it does not mutate
`sdable-schema-v1`.

### Project selection

The Project may explicitly choose one of:

- pure OpenSpec: native default `spec-driven`;
- Sdable: `sdable-schema-v1`;
- external: a named project-local schema under `openspec/schemas/<name>`.

The choice is stored only through the OpenSpec-supported Project default schema
configuration. Existing Projects remain unchanged until an explicit selection
or upgrade command.

External schema resolution must report project source. A user-global or
package-only schema is not accepted as an external Project selection.

### Exact Change pin

Because native `.openspec.yaml` cannot store a version/digest, Sdable writes a
Change-owned sidecar at:

```text
openspec/changes/<change>/.sdable-governance.yaml
```

The sidecar contains the unmodified OpenSpec source (`package` or `project`),
schema version and canonical schema-tree digest, and when present the governance
model name/version/digest. Native `.openspec.yaml` remains the sole schema-name
authority. The sidecar applies to every new managed Change, including pure
OpenSpec and project-local external schemas.

The sidecar is ordinary Git material. OpenSpec ignores it. Sdable owns its
creation, validation, archive travel and recovery semantics. It is not a second
schema authority; the exact resolved schema content remains the executable
authority and the sidecar only binds its immutable identity.

If sidecar publication or final binding validation fails after native Change
creation, the Change remains quarantined and inadmissible. The existing owning
Change/command receipt is the retry identity. Sdable does not delete the
directory because native creation may already coexist with user-authored files.

Schema inspection uses a gateway-owned cwd-bound command scope. `schema which`
and `schema validate` receive an exact absolute root and never perform their own
store/nearest-root selection. This preserves the single gateway boundary even
though the CLI commands have no root envelope.

An external schema remains Versioned Project material under
`openspec/schemas/<name>`. It travels in the same Git commit/checkout/attempt
worktree as the Change material; Wave 4 does not introduce a pre-Attempt
Workspace or copy a second schema body into the Change directory. Exact pin
validation therefore follows the actual owning worktree and remains stable when
the source checkout later changes.

The Agent-facing snapshot has no governance mutation authority. Native material
created through it remains unbound and is not admitted until explicit binding to
the native schema name and exact resolved content.

### Upgrade

Upgrading the Project default schema changes only the default used for new
Changes. Existing Changes retain their sidecar pin. Missing pinned content,
digest mismatch or project-local reserved-name shadowing fails closed. User
global profile/schema state is not consulted.

Project material migration is not in Wave 4. If schema/model content used by an
existing Change must change, that requires a separate OpenSpec Change with its
own command, owner, validation, recovery and Human approval. The default-upgrade
command only changes future selection; it never rewrites an active Change or
its pin.

## Risks / Trade-offs

- A sidecar adds one Sdable-owned file per Change. The alternative is trusting a
  mutable same-name schema, which violates replayability.
- Runtime packages must retain old versioned schemas or the owning Project
  material must retain the exact content. Silent fallback is not allowed.
- External schemas may omit the Sdable model. Wave 4 must represent that absence
  explicitly rather than inventing a model identity.
- Profile isolation may prevent user-global custom workflows from influencing
  Sdable. This is deliberate; managed custom profiles require a future explicit
  runtime asset.

## Migration Plan

1. Add and stage `sdable-schema-v1` without changing existing Project config.
2. Add governance resolution and sidecar validation behind explicit selection.
3. Allow new Projects to choose pure, Sdable, or external schema.
4. Add explicit Project default upgrade. Do not rewrite existing Change
   `.openspec.yaml` or sidecars.
5. Existing Projects remain readable with their current schema. A legacy Change
   without a sidecar SHALL remain ordinarily readable but must use an explicit
   binding operation before schema-consuming write/execution; a Change without
   native schema metadata cannot borrow the Project default.
