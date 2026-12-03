# Proposal

## Why

Wave 4 gives each Change an immutable schema/model identity, but it has no
Project-owned model of accepted architecture facts and no explicit architecture
delta for a proposed Change. A reader can see a schema pin and still cannot
answer which bounded contexts, aggregates, invariants or relationships the
Change intends to establish.

Adding this information inside each Change would create an inferred graph that
can diverge from the Project. Adding it only in prose would leave ownership,
stale-base detection and accepted-fact advancement unverifiable.

## Concept Impact

This Change establishes the governance concepts that turn architecture from
prose into accepted Project fact:

- `ContextMap`: the sole authority for accepted bounded contexts, aggregates,
  invariants, relationships and Spec associations;
- `ContextLanding`: a Change-owned proposal against an exact accepted map base;
- `ContextMapRevision`: the monotonic version advanced only by accepted
  structural architecture changes;
- `sdable-schema-v2`: the versioned schema/model asset that requires this
  governance path.

The existing Wave 4 `.sdable-governance.yaml` remains the immutable schema/model
pin owner. It gains only the exact Context Map base reference required to bind
the landing. `.sdable-context.yaml` contains the proposed delta and is never a
live map.

## What Changes

- Add a versioned governance asset `sdable-schema-v2` compatible with
  `sdable-governance-model` version 2. The existing v1 asset remains unchanged
  for existing pins.
- Add one Git-versioned Project Context Map at
  `openspec/sdable/context-map.yaml`.
- Mechanically initialize an empty revision-1 map when a Project explicitly
  selects the v2 governance schema. Do not infer map content from source.
- When a v2 Change is created, pin the exact map revision/digest in its
  governance sidecar and create a draft landing file.
- Require the landing to classify a Change as non-architectural, behavioral,
  structural or mixed and to provide the bounded context/relationship proposal.
- Validate landing syntax, identities, base freshness and proposed map
  transitions without mutating the accepted map.
- On Human Accept or the owning controlled closeout, apply the validated
  landing in the same Git material and commit as the accepted Change. Rejected,
  abandoned, conflicted or incomplete Changes publish no architecture fact.
- Keep Project entry and ordinary reading available when a v1 or pure Project
  has no Context Map. Invalid or missing v2 map material blocks only the
  schema-consuming Change action that requires it.
- Add the minimum read/validation boundary needed by Host and Agents to inspect
  the accepted map and validate a proposed landing.

## Capabilities

### New Capabilities

- `sdable-context-governance`: accepted Context Map authority, v2 Change
  landing, mechanical Project initialization, validation and accepted closeout.

### Modified Capabilities

- None. The v2 capability composes with existing Project and Accept owners
  without redefining their lifecycle.

## Non-Goals

- infer a complete existing Project model from source or documentation;
- populate Sdable's own Context Map before Wave 6 selects and reviews contexts;
- require pure, external or v1 Projects to migrate;
- split the v1 Context Map into per-context files or add a graph database;
- use a Context Map as a source-file inventory, component tree, Current Spec
  copy, UI state or ordinary task status;
- implement Wave 6 code restructuring or Context Map coverage promises;
- make OpenSpec CLI parse or validate Sdable Context Map semantics.

## Impact

Affected concepts are the governance asset package, Project schema
initialization/upgrade, Change governance metadata, a shared Sdable Context Map
parser/composer and Accept material preparation. OpenSpec continues to own its
schema and Change artifact graph; Sdable owns Context Map and landing semantics.
Git remains the durable material owner and no second runtime graph is added.
