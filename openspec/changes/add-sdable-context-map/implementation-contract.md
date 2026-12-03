# Wave 5 Implementation Contract

Status: frozen on 2026-11-23 after independent contract CR PASS.

This contract implements
`c2-sdable-governance-framework.md`
for Wave 5 only. Product behavior is owned by this Change's
`sdable-context-governance` delta.

## Context Map

| Boundary | Owns | Must not own |
| --- | --- | --- |
| Project governance | accepted Context Map file, selected v2 schema | Change proposals, code organization, runtime state |
| Change governance | exact Wave 4 schema/model pin, accepted map base and action-anchored binding | accepted map entries |
| Change landing | bounded proposed delta and rationale | accepted facts, schema/model pin |
| Sdable context validator | parsing, identity, canonical digest, transition and diagnostics | OpenSpec native schema validation |
| Accept preparation | one-time application in isolated accepted material | Human intent, automatic rebase |
| Host adapter | read/validation commands and projections | independent map/graph logic |

`ContextMap` is a Project-owned declarative value represented by Git material,
not an aggregate and not a runtime graph. `ContextLanding` is proposed Change
material, not a second live map.

`GovernanceBindingAnchor` is an immutable value containing the exact sidecar
binding digest and owning Definition-materialization Action identity. It is
stored in that Action's existing
`result_summary.governanceBinding` reserved subobject; it anchors the material
projection without copying the schema/model/map identity into a second pin.

## Versioning Boundary

### Existing v1

`sdable-schema-v1` and governance-model version 1 remain immutable. Existing v1
Changes keep their schema/model pins and have no Wave 5 map or landing
requirement.

### New v2

Add a separate packaged asset:

```text
apps/desktop/resources/sdable-governance/
  sdable-schema-v2/
    schema.yaml
    governance-model.yaml
    templates/
```

Requirements:

- `schema.yaml` declares positive integer `version: 2`;
- `governance-model.yaml` declares:

```yaml
name: sdable-governance-model
version: 2
compatibleSchema: sdable-schema-v2
```

- OpenSpec continues to own the native artifact graph and template validation;
- Sdable governance-model version 2 adds Context Map and landing semantics that
  OpenSpec does not parse;
- for any resolved schema, model `compatibleSchema` must exactly equal the
  actual native schema name. An external schema may carry model v2 by using its
  own external schema name in `compatibleSchema`; model name/version, not the
  schema namespace, activates Context governance;
- the existing canonical schema digest rules exclude `governance-model.yaml`;
- the existing model digest is over the exact model bytes;
- v2 becomes the explicit Sdable choice for new Project initialization;
- upgrading a Project default to v2 is explicit and affects future Changes;
- v1 remains resolvable for existing pins;
- no same-version rewrite of v1 files is permitted.

## Context Map File

Path:

```text
openspec/sdable/context-map.yaml
```

`openspec/sdable` and `context-map.yaml` must be regular Project-owned
directories/files. Symlinks, path escape, unknown fields and non-file objects
fail closed. Missing v2 material blocks v2 schema-consuming operations while
ordinary Project entry/reading remains available.

### YAML model

```yaml
model:
  name: sdable-governance-model
  version: 2
revision: 1
contexts:
  - id: runtime-delivery
    responsibility: Owns managed runtime identity and material delivery.
    owner: managed runtime delivery
    lifecycle: package staging through verified execution material
    aggregates:
      - id: bundle-manifest
        responsibility: Defines one runtime identity.
        invariants:
          - id: one-authority
            statement: One manifest owns each accepted runtime identity.
    specKeys:
      - managed-openspec-runtime
    decisionRefs:
      - docs/construction/c1-openspec-architecture-contract.md
relationships:
  - id: runtime-to-execution
    from: runtime-delivery
    to: command-execution
    contract: Execution consumes a verified runtime manifestation.
```

Rules:

- top-level, context, aggregate, invariant and relationship objects reject
  unknown fields;
- all fields are required except `specKeys` and `decisionRefs`, which default to
  empty lists;
- `revision` is a positive `u64`;
- IDs use lower-kebab syntax `^[a-z][a-z0-9-]*$` without empty, leading, trailing
  or repeated separators;
- context IDs are globally unique;
- aggregate IDs are unique within a context;
- invariant IDs are unique within an aggregate;
- relationship IDs are globally unique;
- relationship `from` and `to` name existing contexts and cannot be the same;
- directed relationship cycles are permitted; only self-relations are invalid;
- `responsibility`, `owner`, `lifecycle`, invariant `statement` and relationship
  `contract` are non-empty trimmed strings;
- `specKeys` contains unique non-empty capability paths using ASCII lowercase
  letters, digits, `-` and `/` with no empty path segment;
- `specKeys` may be unresolved; the read projection reports each unresolved key
  as an explicit coverage gap;
- `decisionRefs` contains unique Project-relative paths to regular accepted
  decision files; missing, symlinked or escaping references fail validation;
- for model v2, "accepted decision file" means a contained regular Project file;
  a separate machine-readable decision-acceptance marker is deferred to a later
  model version and SHALL NOT be inferred from prose or filenames;
- contexts may contain zero aggregates for non-aggregate projection/service
  boundaries; any aggregate that exists contains at least one invariant;
- the accepted map may contain zero contexts at the mechanical baseline or after
  an accepted structural retirement of the last context.

### Canonical digest

Apply this algorithm in one Core owner:

1. parse and validate the map into the normalized model;
2. sort contexts by ID, aggregates by ID, invariants by ID, `specKeys` by UTF-8
   bytes, `decisionRefs` by UTF-8 bytes and relationships by ID;
3. serialize the sorted model with the fixed Core JSON struct field order;
4. initialize SHA-256 with ASCII `sdable-context-map-v2\0`;
5. append the compact JSON bytes;
6. render `sha256:<lowercase-hex>`.

Formatting, comments and source entry order do not change identity. `revision`
is part of the normalized model and therefore part of the digest. The digest is
not stored inside the map.

### Revision

- mechanical empty baseline: revision `1`;
- every accepted `structural` or `mixed` landing: current revision plus exactly
  one;
- `behavioral` and `nonArchitectural`: map bytes and revision unchanged;
- no accepted landing may skip, repeat or decrement a revision.

## Change Governance Sidecar

Wave 4 path remains:

```text
openspec/changes/<change>/.sdable-governance.yaml
```

Wave 5 extends the strict document with a v2-only anchor:

```yaml
context:
  base:
    revision: 1
    digest: sha256:<canonical-context-map-digest>
```

Rules:

- `context` is required whenever the pinned model identity is
  `sdable-governance-model` version 2, regardless of whether the schema is
  `sdable-schema-v2` or a project-local external schema;
- pure, v1 and external selections without governance-model v2 omit `context`;
- partial/unknown context fields fail closed;
- `schema`, `model` and `context.base` remain updated only by their existing
  owning Change-creation or v1 bind command; no v2 bind command is added;
- no duplicated schema name, model name or current map snapshot is stored;
- the base is immutable for landing validation/closeout. A stale base is an
  explicit rejection, not an input to automatic merge/rebase.

The approved Definition-materialization Action SHALL store a strict
`GovernanceBindingAnchor` with:

```json
{
  "version": 1,
  "digest": "sha256:<binding-digest>",
  "actionExecutionId": "<owning-action>"
}
```

It lives only at `result_summary.governanceBinding`. The sidecar remains the Git
material projection; this Action result is the immutable binding fact.
Startup validates the confirmed Definition at the approved execution commit. The Action receipt records the original materialization for audit.

The reserved field has this exact envelope:

```json
{
  "<ordinary result fields>": "<existing Action-owned value>",
  "governanceBinding": {
    "version": 1,
    "digest": "sha256:<64 lowercase hex characters>",
    "actionExecutionId": "<exact owning ActionExecution.id>"
  }
}
```

An anchored execution's `result_summary` must be a JSON object. Ordinary fields
outside `governanceBinding` retain their existing Action-owned evolution and are
not interpreted by Context governance. The reserved object rejects missing,
partial, unknown, mistyped or additional fields. An execution without an anchor
retains its existing summary shapes.

The ActionStore SHALL enforce one immutable transition rule:

- absent -> present is allowed only through the dedicated shared
  Definition-materialization transition owned by the Change material owner;
  the Action must be an active/recoverable `DefineChange` Action with its bound
  Change and `actionExecutionId == execution.id`;
- generic `put`/`update` cannot introduce an anchor;
- present -> present requires exact typed equality; removal or any field change
  fails before persistence;
- present -> absent fails before persistence;
- a missing anchor is never rebuilt from the sidecar or any other current
  material. Existing Action transition helpers must preserve the exact anchor
  when they clear or replace ordinary summary fields;
- only this reserved subobject is source of the binding anchor; no generic
  `result_summary` value may be interpreted as one.

The one Core guard SHALL validate before every persisted Action transition,
including `put`, `update`, interruption/recovery, `prepare_commit`,
`finish_commit`, `begin_project_files_commit`,
`record_project_files_failure`, `complete()`, failure projection, restart and
any future write path. Pending-commit insertion validates the same transition,
and `finish_commit` revalidates its target before publication. A caller that
would erase the anchor receives the typed Action-store rejection; it must first
merge the original exact anchor into the next summary, not silently continue or
create a second fact. `complete()` and failure projection either preserve the
exact anchor by construction or return an error before the next persistence.

Binding an Attempt requires an approved Draft revision and execution commit. Native material alone cannot authorize a start.

The anchor value is a lowercase `sha256:` digest over the deterministic Core
JSON representation of the strict governance document (schema pin, model pin and
Context base), not raw YAML whitespace. The existing Definition Action record
stores this anchor in `result_summary.governanceBinding`; no new aggregate,
ChangeRecord field or storage-version migration is introduced.

## Change Landing File

Path:

```text
openspec/changes/<change>/.sdable-context.yaml
```

Draft:

```yaml
version: 1
status: draft
```

Complete:

```yaml
version: 1
status: complete
kind: structural
affectedContexts:
  - runtime-delivery
rationale: Establish the accepted invariant required by this Change.
behaviorSpecs: []
contextEvidence:
  - context: runtime-delivery
    rationale: The existing boundary already owns this invariant.
contexts:
  upsert:
    - <complete Context entry>
  remove: []
relationships:
  upsert: []
  remove: []
```

Rules:

- `version` is exactly `1`; `status` is `draft` or `complete`;
- a draft contains only `version` and `status`;
- a complete landing requires `kind`, unique `affectedContexts`, non-empty
  `rationale`, and explicit `contexts`/`relationships` objects;
- `kind` is `nonArchitectural`, `behavioral`, `structural` or `mixed`;
- `nonArchitectural` requires no architecture mutation and may have no affected
  contexts; `behaviorSpecs` is empty;
- `behavioral` requires at least one affected context that exists in the base,
  at least one contained Change `specs/**/spec.md`, and no
  context/relationship mutation;
- `structural` requires at least one context/relationship mutation and no claim
  of behavior change; `behaviorSpecs` is empty;
- `mixed` requires at least one contained behavior Spec, at least one behavioral
  affected context and at least one map mutation;
- `behaviorSpecs` contains unique Change-relative paths to regular files below
  `specs/` with basename `spec.md`; each must exist in the exact Change material;
- `contextEvidence` contains one unique entry for every affected context already
  present in the base; each rationale is non-empty; newly added contexts do not
  require evidence for themselves;
- upsert contexts/relationships are complete normalized entries;
- removed context IDs must exist; removed relationship IDs must exist;
- a relationship upsert/removal is explicit and no remaining relationship may
  reference a removed context;
- affected contexts include every upserted/removed context and every endpoint of
  an upserted/removed relationship;
- no current Context Map base, schema/model pin or digest may be duplicated in
  this file;
- unknown fields and path escape fail closed;
- only the shared landing validator may determine semantic validity.

The v2 schema templates/instructions direct the author to read the map and
produce this landing. OpenSpec CLI validation is not evidence that this file is
semantically valid.

Agent or Human edits, including changing `status` to `complete`, remain
Change-owned proposal material. No completion receipt is inferred. The landing
is revalidated at every schema-consuming boundary and at Accept.

## Project Initialization And Upgrade

### New Project

When Human explicitly selects v2:

1. resolve/validate the v2 schema/model through the existing governance seam;
2. run native initialization with the isolated core workflow profile;
3. create the empty revision-1 Context Map atomically;
4. write the native Project default through the one Wave 4 config adapter as the
   activation step;
5. report success only when schema/model and map all validate.

No source file analysis occurs.

The same map-first activation applies when an external schema carries
governance-model version 2.

### Existing Project

- pure/external/v1 open remains available without map material;
- explicit v2 upgrade validates an existing v2 map or creates the empty
  revision-1 baseline before activating the Project config;
- existing Change pins and files are not rewritten;
- explicit v2-to-v1 default change leaves the v2 map on disk but stops applying
  v2 semantics to new Changes;
- no migration is inferred from source files, existing Specs or Change content.

Map creation is the preparatory file effect; Project config activation is last.
If config activation fails, the map is inert and retry reuses it. A pre-existing
v2 config without a valid map fails closed and must be repaired through the same
governance selection operation; ordinary Project entry remains available.

## Change Creation

For a v2 Change:

1. resolve the v2 Project schema/model and native Change schema;
2. read/validate the accepted map and compute digest;
3. run `new change`;
4. publish the Wave 4 schema/model pin plus exact `context.base`;
5. publish draft `.sdable-context.yaml`;
6. re-read native metadata, pin/base and draft together.

Failure after native Change creation uses the existing owned creation
quarantine/recovery identity. It does not delete native or user-authored Change
files.

Creating a v2 Change against a missing/invalid map fails before Change creation
when the map is required for its base. Ordinary Project reading remains
available.

### Shared Change material owner

One shared governance-material owner participates in every path that creates or
rewrites a Change material set:

- managed `new change`;
- approved Definition fixed projection;
- projection retry/recovery;
- existing v1 legacy governance bind (unchanged, never creates model-v2 state).

The owner ensures the native `.openspec.yaml`, Wave 4
`.sdable-governance.yaml`, v2 base anchor and draft/validated
`.sdable-context.yaml` agree. Fixed projection target observation, conflict
checks, recovery maps and deletion/replacement sets include both governance
sidecars. A projection cannot create a v2 Change with only ordinary OpenSpec
documents, remove sidecars, or replace an existing binding with a new base.

The shared owner receives the exact Project/worktree root, governance resolution,
accepted Context Map, managed executor/resource/Node context and owning
command/action identity. `project_fixed_documents` must either delegate the
governance sidecars to this owner or be wrapped by an owner invocation; it may
not remain a second writer with no map/command inputs.

## Validation Boundary

One Core `ContextGovernance` owner exposes:

- parse/validate accepted map;
- parse/validate landing;
- canonical map/result digest;
- base freshness check;
- proposed transition validation;
- read-only projection for Host/Agent.

The validator:

- reads the accepted map, exact Change sidecar/landing, Project root for
  decision-reference containment, and the read-only Current Spec key inventory
  supplied by the existing Catalog/inventory owner;
- never mutates map during validate/read;
- applies the landing to an in-memory normalized model and validates the result;
- reports every `specKey` absent from the supplied Current Spec inventory as a
  coverage gap without treating it as a guessed association;
- treats `contextEvidence` as declarative author rationale for Human review; it
  does not infer completeness truth from that prose;
- reports `base revision/digest` and prospective `result revision/digest`;
- returns typed governance failures without invoking OpenSpec as a semantic
  oracle.

Host exposes the minimum read/validate projections. It does not reparse YAML,
recompute transition semantics or maintain a second cache authority.

## Accept Closeout

The existing workflow order remains: archive through managed CLI, materialize
the final Git tree, commit, publish target and clean up. The Context Map helper
does not archive; it runs after archive and before the archived material is
snapshotted/merged.

Context Map advancement belongs to the existing CommitWorktree preparation,
not ArchiveOpenSpec and not a new persisted Accept step.

### Application

One shared `advance_context_map_for_accept` helper must be used by both ordinary
Accept and prepared integration after archive and before archived material is
snapshotted/merged:

1. reject any Candidate worktree mutation to `openspec/sdable/context-map.yaml`;
2. locate the exact landing in the active or already archived Change;
3. validate the workspace Change pin/base and landing against the accepted
   source map;
4. if current accepted map equals the sidecar base, apply the landing;
5. if current accepted map already equals the canonical desired result, treat replay as
   applied;
6. if current map equals neither base nor result, fail stale/conflict;
7. structural/mixed results advance revision exactly once;
8. behavioral/nonArchitectural results leave map content/revision unchanged;
9. snapshot/commit the archived Change plus map together.

The ordinary path archives first, then invokes this helper in its managed
worktree before its CommitWorktree snapshot. The prepared-integration path
archives first, then invokes the same helper inside its preparation worktree
before the archived snapshot/merge. The helper must not archive or apply twice.

No source/map write occurs in the accepted Project until the existing target
fast-forward/publication commits it. Rejected, conflicted, incomplete, stopped
or failed material leaves source map unchanged.

### Recovery

Replay may inspect only:

- exact active/archived Change material;
- immutable sidecar base;
- landing;
- current accepted map;
- existing Accept preparation/receipt identity.

It must not infer base from current map, delete quarantine, auto-merge textual
contexts or publish a partial revision. Existing Accept receipts remain the
operation identity.

## Failure Semantics

| Failure | Required result |
| --- | --- |
| v2 Project map missing/invalid | ordinary Project entry/read available; v2 Change action fails closed |
| v1/pure/external-without-model-v2 Project | no Context Map requirement |
| external schema declares governance-model v2 | same map/base/landing requirement as Sdable v2 |
| sidecar context missing when model v2 is pinned | reject governed Change |
| sidecar context present without model v2 | reject malformed governance |
| model-v2 Definition Action anchor missing | validate the applicable confirmed Definition at its approved execution commit |
| generic Action write tries to introduce reserved anchor | reject before persistence |
| existing reserved anchor is removed or changed by any Action transition, pending commit, failure, restart or recovery | reject before persistence; never reconstruct |
| landing missing/draft | ordinary Change read allowed; schema-consuming operation fails |
| landing schema/invariant invalid | reject without map mutation |
| duplicate/invalid ID | reject |
| unknown relationship endpoint/self relation | reject |
| relationship cycle with explicit reciprocal contracts | accepted |
| unresolved specKey | accepted; reported as coverage gap |
| decisionRef missing/escaping | reject accepted map |
| remove context with retained relationship | reject |
| structural/mixed without mutation | reject |
| behavioral/nonArchitectural with mutation | reject |
| stale base at validation/closeout | reject; no auto-rebase |
| map current equals desired result | idempotent replay success |
| map current neither base nor result | conflict; preserve material |
| Candidate edits accepted context-map file | reject; no Candidate map bytes enter accepted material |
| Accept conflict/Stop/failure | source map unchanged |
| map path symlink/escape | fail before read/write |
| v1 pin | continue without Wave 5 semantics |

## Legal Seams

- Wave 4 governance resolver and sidecar: schema/model pin and v2 map base.
- Sdable context validator: map/landing semantics and transition.
- Project config/init adapter: v2 selection and mechanical map creation.
- Managed Change creation: native metadata + sidecar/base + draft landing.
- Accept CommitWorktree preparation: accepted map advancement.
- Git accepted material: durable Context Map and archived landing history.
- Host adapter: explicit read/validate projections.

## Prohibited Tracks

- source-code-derived Context Map;
- landing as a second live map;
- native OpenSpec validation treated as Sdable semantic validation;
- per-consumer map/landing parsers;
- per-command duplicate stale/revision logic;
- source map mutation before accepted Git publication;
- automatic textual map merge or stale-base rebase;
- second map/graph/database/cache authority;
- v1 asset mutation or forced migration;
- adding Wave 6 refactors, broad map population or source inventories;
- rewriting `.openspec.yaml` to add Sdable fields;
- inferring landing from changed file paths.

## Work/Review Protocol

The Work context records symptom/trigger, earliest wrong boundary, root cause,
shared owner and proof before each implementation fix.

The independent CR classifies findings as:

- **Frozen-contract violation**: blocking; return to shared owner.
- **New architecture requirement**: update the contract/OpenSpec before code.
- **Implementation smell**: record with owner; block only if it prevents this
  contract.

Minimum tests prove map/landing validity, stale/conflict/idempotent replay,
atomic Git closeout and v1/pure isolation. Do not expand Scenario matrices or
assert private structure.

## CR Checklist

- [ ] `sdable-schema-v1` and model v1 bytes remain unchanged;
- [ ] v2 schema/model identities are separate and resolvable;
- [ ] Context Map is one Git Project file, not runtime/database authority;
- [ ] one Core validator owns parse/digest/revision/transition;
- [ ] map canonical digest is deterministic across source order/formatting;
- [ ] sidecar anchors exact v2 map base without a second pin;
- [ ] the dedicated Definition-materialization Action transition anchors the
  exact sidecar bytes, and every later Action transition preserves it;
- [ ] draft landing is not treated as accepted facts;
- [ ] shared Change material owner covers creation, fixed projection and recovery;
- [ ] structural/mixed advances revision exactly once;
- [ ] behavioral/nonArchitectural leave map unchanged;
- [ ] stale base and conflicts never auto-merge/rebase;
- [ ] accepted map and archived Change land in same Git commit;
- [ ] ordinary and prepared-integration Accept share one map advancement seam;
- [ ] Candidate mutations to the accepted map are rejected/reconstructed;
- [ ] source map changes only through accepted target publication;
- [ ] failed/stopped/conflicted Accept preserves prior source map;
- [ ] replay recognizes exact applied result or fails stale;
- [ ] v1/pure/external remain readable without migration;
- [ ] external governance-model v2 follows the same base/landing rules;
- [ ] v2 map init is mechanical and never source-inferred;
- [ ] Project map creation precedes v2 config activation; retry repairs partial state;
- [ ] decisionRefs are contained regular accepted files;
- [ ] unresolved specKeys are explicit coverage gaps;
- [ ] explicit relationship cycles are allowed and self-relations rejected;
- [ ] path symlink/escape protection is owned once;
- [ ] OpenSpec CLI is not claimed to validate Sdable map semantics;
- [ ] no Wave 6 code organization/refactor appears;
- [ ] tests prove contract, not implementation shape or an expanded case matrix.

## Definition Of Done

- Wave 5 OpenSpec delta and this contract pass independent CR;
- v2 schema/model and map/landing assets are versioned and deterministic;
- new v2 Projects and explicit upgrades initialize/validate map material;
- v2 Changes pin exact map base and create draft landing;
- shared validator proves valid/stale/conflict transitions without map mutation;
- Accept includes exact map advancement in the accepted Git commit;
- idempotent recovery, Stop and conflict preserve prior map authority;
- v1/pure/external behavior remains unchanged;
- focused verification and final independent CR pass;
- no Wave 6 behavior or broad Context Map population is present.
