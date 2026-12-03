# Design

## Context

See proposal.md. Wave 4 already treats the selected schema/model as an immutable
Change identity:

- native `.openspec.yaml` owns the schema name;
- `.sdable-governance.yaml` owns the exact source/version/digest pin;
- the Sdable governance package separates OpenSpec schema behavior from Sdable
  model semantics.

Wave 5 must add architecture state without changing those responsibilities.

## Ownership

| Boundary | Owns | Must not own |
| --- | --- | --- |
| Project governance | selected schema and accepted `openspec/sdable/context-map.yaml` | Change proposals, runtime profile, code organization |
| Change governance | exact schema/model pin and immutable Context Map base | live Context Map facts |
| Definition Action `GovernanceBindingAnchor` | exact governance sidecar binding digest and owning Action identity | a second pin or live map |
| Change landing | proposed context/aggregate/invariant/relationship delta and rationale | accepted state or a second map |
| Sdable context validator | canonical map/landing parsing, identity, base and transition validation | OpenSpec schema graph, Project lifecycle |
| Accept closeout | applying one validated landing in the accepted Git material | rejecting Human intent, auto-rebase or partial publication |
| Host adapter | read/write command contracts and diagnostics | independent map composition or staleness rules |

`ContextMap` is a Project-owned declarative value, not a runtime aggregate. Its
durable representation is Git material. Sdable may cache a parsed projection,
but no database row or live graph becomes the architecture authority.

The Definition Action's `GovernanceBindingAnchor` is an integrity anchor for the
exact sidecar bytes at `result_summary.governanceBinding`. It is not a second
schema/model pin: the sidecar remains the material projection, while the Action
result proves that projection is the one created by the owning command.

## Versioning

### Wave 4 v1 remains immutable

`sdable-schema-v1` and its governance-model v1 bytes remain valid and unchanged.
Existing v1 Changes retain their pins and do not require a Context Map.

### Wave 5 v2 requires Context Map governance

Wave 5 adds:

```text
apps/desktop/resources/sdable-governance/
  sdable-schema-v2/
    schema.yaml
    governance-model.yaml
    templates/
```

The v2 schema is compatible with `sdable-governance-model` version `2`. Its
templates and instructions require the author to read accepted context facts and
produce a bounded landing. OpenSpec still owns the artifact graph; it does not
parse the landing's Sdable semantics.

For every resolved schema, the governance model's `compatibleSchema` must equal
that schema's exact native name. A project-local external schema can therefore
opt into model v2 by declaring its own name there; model name/version, not the
schema-name namespace, activates Context governance.

`sdable-schema-v2` becomes the new explicit Sdable choice for new Project
initialization. Existing Projects are not moved automatically. An explicit
Project schema upgrade to v2 performs or verifies Context Map initialization.
Pure, external and v1 choices remain unchanged.

## Context Map

### Location and identity

Path:

```text
openspec/sdable/context-map.yaml
```

The `openspec/sdable` directory and map file must be regular, contained Project
material. The map has one file in v1. A second graph store, per-context directory
tree or generated code inventory is prohibited.

### Shape

```yaml
model:
  name: sdable-governance-model
  version: 2
revision: 1
contexts:
  - id: runtime-delivery
    responsibility: Owns managed asset identity and staging.
    owner: managed runtime delivery
    lifecycle: packaged delivery and runtime verification
    aggregates:
      - id: bundle-manifest
        responsibility: Defines one packaged runtime identity.
        invariants:
          - id: single-source
            statement: There is one accepted manifest identity per runtime.
    specKeys:
      - managed-openspec-runtime
    decisionRefs:
      - docs/construction/c1-openspec-architecture-contract.md
relationships:
  - id: runtime-to-gateway
    from: runtime-delivery
    to: command-execution
    contract: The gateway consumes one verified runtime identity.
```

All fields are required except `specKeys` and `decisionRefs`, which default to
empty lists.
Unknown fields fail closed. `revision` is a positive integer. Context,
aggregate, invariant and relationship IDs use lower-kebab-case and are unique in
their containing scope. Relationship endpoints must name known contexts and
cannot be self-referential. Directed relationship cycles are permitted because
bounded contexts may have explicit reciprocal contracts.

`specKeys` may remain unresolved in the accepted map. The read projection
reports unresolved capability keys as explicit coverage gaps rather than
silently treating a typo as a valid association. `decisionRefs` are unique
Project-relative paths to regular accepted decision files; missing, symlinked or
escaping references fail map validation. In model v2, accepted-decision status
is represented by the contained regular file itself; a separate machine-readable
acceptance marker is deferred to a later model version.

The map cannot contain:

- source paths or file inventories;
- component trees or private type/method names;
- Current Spec or Requirement body copies;
- task, Session, Turn, UI or runtime status;
- generated analysis snapshots without accepted Change material.

### Canonical digest

The canonical Context Map digest is SHA-256 over:

1. ASCII `sdable-context-map-v2\0`;
2. a deterministic compact JSON representation of the validated map;
3. contexts sorted by ID, aggregates sorted by ID, invariants sorted by ID,
   `specKeys` and `decisionRefs` sorted as UTF-8 bytes and relationships sorted
   by ID;
4. JSON field order fixed by the Core serialization contract.

The digest is rendered as `sha256:<lowercase-hex>` and is not stored inside the
map. The map's positive `revision` advances by exactly one when an accepted
landing changes architecture facts. A non-structural accepted Change leaves map
bytes and revision unchanged.

## Change Governance Extension

The Wave 4 sidecar remains the immutable pin and gains a v2-only base anchor:

```yaml
schema: ...
model: ...
context:
  base:
    revision: 1
    digest: sha256:<canonical-map-digest>
```

For governance-model version 2, `context.base` is required regardless of the
schema name, including an external schema that declares model v2. For pure and
v1 selections without model v2, it is omitted.
Unknown or partial `context` fields fail closed. This is a reference to accepted
Project fact, not another schema/model pin.

## Change Landing

Path inside the Change:

```text
.sdable-context.yaml
```

Draft shape:

```yaml
version: 1
status: draft
```

Complete shape:

```yaml
version: 1
status: complete
kind: structural
affectedContexts:
  - runtime-delivery
rationale: Establish a new invariant without changing another context.
behaviorSpecs: []
contextEvidence:
  - context: runtime-delivery
    rationale: The existing runtime boundary already owns this invariant.
contexts:
  upsert:
    - <complete Context entry>
  remove: []
relationships:
  upsert: []
  remove: []
```

Kinds:

- `nonArchitectural`: no context/relationship mutation; affected contexts MAY
  be empty; `behaviorSpecs` is empty; rationale is required;
- `behavioral`: at least one existing affected context, at least one contained
  Change `specs/**/spec.md`, and no map mutation;
- `structural`: at least one context or relationship mutation and no behavior
  spec;
- `mixed`: at least one contained Change behavior Spec and at least one map
  mutation.

`affectedContexts` is unique and must include every explicitly upserted/removed
context and every relationship endpoint whose accepted definition changes.
A new context may be affected only when the landing upserts it. A removed
context cannot retain a relationship; relationship removal must be explicit.

The landing does not duplicate the map revision/digest or schema/model pin.
Those are owned by `.sdable-governance.yaml`.

For every affected context already present in the base, a complete landing
requires one `contextEvidence` entry with a non-empty rationale. A newly added
context does not need evidence for itself.

## Lifecycle

### Project initialization

1. A new Project explicitly chooses v2 Sdable schema.
2. Sdable validates the managed v2 schema/model.
3. Sdable creates `openspec/sdable/context-map.yaml` with revision 1, no
   contexts and no relationships.
4. Only after the map is valid does the existing OpenSpec Project-config
   adapter write the native schema as the activation step.
5. No source analysis or sample Change is required.

If map creation fails, final Project governance initialization fails while
preserving ordinary Project files. Existing pure/external/v1 Projects remain
readable without a map.

The same map-first activation applies when a project-local external schema
declares governance-model version 2.

### Explicit v1-to-v2 Project upgrade

An explicit default-schema upgrade to v2 either:

- validates the existing v2 map and leaves it unchanged; or
- atomically creates the empty revision-1 map when none exists, then writes the
  v2 Project config as the activation step.

It does not infer contexts, rewrite old Changes or change the active v1 map
absence into speculative architecture. Existing v1 Changes retain their v1
pins and no landing requirement.

If map creation succeeds but config activation fails, the map remains inert
until retry. A v2 config without valid map material is a recoverable
half-activation and blocks only v2 schema-consuming operations; ordinary Project
reading remains available.

### Change creation

For a v2 Change:

1. read and validate the accepted Context Map;
2. compute its canonical digest;
3. create the native Change and exact Wave 4 schema/model pin;
4. extend the sidecar with the exact map base;
5. create `.sdable-context.yaml` with `status: draft`;
6. admit the Change only after the pin, base and draft are mutually consistent.

Failure uses the existing owned Change-creation quarantine/recovery boundary.
It does not delete native or possibly user-authored material.

The approved Definition materialization Action stores `GovernanceBindingAnchor`
in its existing `result_summary.governanceBinding` for the exact governance
sidecar binding, including schema/model pin and Context Map base. The sidecar is
the material projection; the Action result is the immutable binding fact. One
ActionStore guard owns the dedicated absent-to-present transition and rejects
any later generic write, completion, failure, pending commit, retry or recovery
that removes or changes the reserved anchor, while ordinary result-summary
fields retain their existing lifecycle. Startup uses the confirmed Draft at the approved execution commit. Execution and recovery validate the material owned by the Attempt independently of the historical Action receipt.

### Landing authoring

The Agent or Human may edit the landing and mark it complete. Completion is a
proposal assertion, not accepted architecture and not a receipt-bearing Sdable
command. Before Change execution/validation, Sdable verifies:

- the landing is a regular contained file;
- syntax and status;
- the owning Change has exactly one v2 schema/model pin;
- the affected identities and proposed replace set;
- the current Context Map still matches the sidecar base;
- the proposed transition produces a valid next map;
- `contextEvidence` covers every affected context already present in the base.

Direct edits remain untrusted proposal material and are revalidated.

### Accept closeout

The CommitWorktree effect owns Context Map advancement, not the Archive step and
not a new persisted Accept step.

One shared Accept material helper SHALL be used by both ordinary Accept and
prepared-integration paths after archive and before snapshot/merge:

1. reject Candidate worktree changes to `openspec/sdable/context-map.yaml`;
2. reconstruct the map from the accepted base/source map and landing, never from
   Candidate map bytes;
3. apply the landing in isolated accepted material;
4. snapshot/commit archived Change plus updated map together.

The ordinary path archives first, then calls the helper before its CommitWorktree
snapshot. The prepared-integration path archives first, then calls the same
helper in its preparation worktree before the archived snapshot/merge. Neither
path implements a second transition rule, and the helper never archives.

Before material snapshot/merge:

1. validate the landing against the accepted map at the Change's base;
2. compute the desired map result and, for structural/mixed, next revision;
3. write the result into the isolated Accept material;
4. snapshot and commit the archived Change plus updated Context Map together.

The source Project branch sees the map only through the existing
fast-forward/publication effect. A conflict, rejection, interrupted
preparation or failed commit leaves source map unchanged.

Replay is idempotent:

- current map equals the base: apply the landing;
- current map equals the canonical desired result: treat advancement as already
  applied;
- current map equals neither: fail stale/conflict and preserve material.

Recovery can locate the landing in the active or exact archived Change. It does
not silently rebase the sidecar, infer a new base or publish a partial context.

## Failure Semantics

| Failure | Required result |
| --- | --- |
| v2 Project has no map | ordinary Project read remains available; v2 Change action fails closed |
| malformed/unknown map or landing field | reject schema-consuming operation; preserve files |
| duplicate/invalid context, aggregate, invariant or relationship identity | reject |
| unknown relationship endpoint or dangling removed context | reject |
| explicit reciprocal relationship cycle | accept; self-relationship remains invalid |
| unresolved specKey | report coverage gap; do not guess Current Spec |
| decisionRef missing or escaping | reject accepted map |
| stale sidecar base | reject for explicit revalidation; no auto-merge |
| v2 Change lacks landing or remains draft | ordinary read allowed; schema-consuming execution/admission fails |
| landing contains no architecture change under structural/mixed | reject |
| nonArchitectural/behavioral landing contains map mutation | reject |
| map advance interrupted before commit | retry from exact active/archived landing |
| map already advanced in isolated material | no-op success for replay |
| Candidate edits accepted map | reject Candidate bytes; rebuild from base + landing |
| merge conflict, Stop or stale target | no source map publication |
| v1/pure/external-without-model-v2 Change | no Context Map requirement |
| external schema with model v2 | same Context Map requirement |

## Legal Seams

- Wave 4 governance sidecar: schema/model pin plus v2 exact map base.
- Context Map file: accepted Project architecture material.
- Change landing file: proposed delta only.
- Sdable governance validator: one parser/composer/digest/transition owner.
- Project schema selection: v2 initialization/upgrade entry.
- Accept CommitWorktree preparation: sole accepted map advancement effect.
- Host adapter: explicit context-map/landing read and diagnostics.

## Prohibited Tracks

- deriving the map from source code or filenames;
- treating landing as a second live map;
- per-command map validation with independently implemented rules;
- updating source Context Map before the accepted Git commit;
- automatic stale-base rebase or textual merge;
- a second map file, graph database, runtime aggregate or permanent cache;
- changing v1 schema/model behavior to require Wave 5;
- using OpenSpec CLI validation as proof of Sdable landing semantics;
- inferring context landing from file paths or changed directories;
- adding Wave 6 refactors or broad Context Map population in this Change.

## Risks / Trade-offs

- Explicit base pin plus stale rejection can require a Change to restart after a
  competing accepted architecture change. This is deliberate over silent merge.
- Single-file v1 can grow. It stays bounded to accepted architecture identity;
  splitting is deferred to a later model version.
- The map and landing are not native OpenSpec semantics. Their validator is a
  first-class Sdable governance boundary and must not be hidden in UI code.
- Existing Sdable v1 Projects need an explicit v2 upgrade before gaining map
  governance. This avoids forced migration.

## Migration Plan

No automatic Project migration. Explicit new Project selection or default-schema
upgrade to v2 creates or validates the Context Map. Existing v1 Changes and
pins remain readable. Reverting a project default to v1 leaves the v2 map
material in place without interpreting it as v1 semantics.
