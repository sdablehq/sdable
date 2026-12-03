# Wave 4 Implementation Contract

Status: frozen on 2026-11-23 after independent contract CR PASS.

This contract implements
`c2-sdable-governance-framework.md`
for Wave 4 only.

## Context Map

| Boundary | Owns | Must not own |
| --- | --- | --- |
| Managed OpenSpec runtime | runtime manifest, package layout, staged schema assets, isolated execution environment | Project schema selection, Change pins, OpenSpec semantic content |
| OpenSpec profile binding | isolated machine profile and core workflows for init/update materialization | Project/Change state, other command readiness or user-global mutation |
| OpenSpec schema resolver | cwd-bound schema name resolution, schema validation and analysis artifact graph | Sdable model identity, Change lifecycle |
| Sdable governance resolver | canonical schema/model identity, exact pin validation and source policy | OpenSpec workflow semantics or Project content |
| Project authority | default schema selection in the active supported `openspec/config.yaml`/`config.yml` and Project material | runtime profile, Change replay identity |
| Change authority | native `.openspec.yaml` plus Sdable governance sidecar | profile selection or a second schema body |
| Host adapter | explicit Project selection/upgrade commands and read projection | independent schema resolution, digest or pin rules |

## Core Model

| Concept | Kind | Identity / meaning |
| --- | --- | --- |
| `WorkflowMaterializationProfile` | runtime value | isolated `core` workflows used only by init/update; no Project/Change identity |
| `GovernanceAssetIdentity` | immutable value | OpenSpec-reported source (`package` or `project`), schema version/content digest plus optional model name/version/digest |
| `ProjectGovernanceSelection` | Project configuration projection | schema mode derived from the reserved name namespace and source |
| `ChangeGovernancePin` | Change-owned Git sidecar | exact source/version/digests for the native schema name |
| `GovernanceResolution` | read result | resolved source, actual path, canonical assets and manifest-proven user-state isolation |

These are not aggregates. Project and Change remain the owning aggregates.

## Assets

### Canonical Sdable assets

```text
apps/desktop/resources/sdable-governance/
  sdable-schema-v1/
    schema.yaml
    templates/
    governance-model.yaml
```

Staging places the same directory at:

```text
Resources/openspec/package/schemas/sdable-schema-v1/
```

The OpenSpec package tree digest and runtime manifest cover the staged files.
`governance-model.yaml` is ignored by OpenSpec and read only by Sdable.

The schema tree digest covers only OpenSpec schema inputs (`schema.yaml` and
regular files below `templates/`). The governance model has an independent
digest. A broader package digest may exist for runtime integrity but is not
reused as either semantic identity.

The exact `schema.yaml` content is finalized by implementation, but it must be
a valid OpenSpec schema with core-compatible artifacts and no dependency on
Wave 5 Context Map content.

Wave 4 `governance-model.yaml` is an identity declaration only:

```yaml
name: sdable-governance-model
version: 1
compatibleSchema: sdable-schema-v1
```

The file rejects unknown fields. `name` and `compatibleSchema` are exact; both
version fields are positive integers. Wave 4 validates compatibility and
content identity only. Context Map and landing semantics remain deferred to
Wave 5 and do not appear as placeholder product fields.

### Identity

- the managed runtime manifest declares the workflow-materialization profile
  baseline `core`; build checks reject another Wave 4 value;
- schema name: `sdable-schema-v1`
- schema version: the positive integer `version` read from the resolved
  `schema.yaml`;
- schema digest: SHA-256 over a canonical OpenSpec schema tree consisting only
  of `schema.yaml` and regular files below `templates/`, excluding
  `governance-model.yaml`;
- model name: `sdable-governance-model`
- model version: `1`
- model digest: SHA-256 of the exact model declaration

Canonical schema identity is independent of runtime-tree and package identity:

1. resolve the schema directory and reject a root outside its declared OpenSpec
   source;
2. resolve the schema root to an existing canonical directory inside its owning
   material scope: the verified managed package for package selections, or the
   exact Project/managed-worktree root for project selections. A supported root
   directory link MAY be followed only to a target in that same scope;
3. accept `schema.yaml`, `governance-model.yaml` when present, and files below
   `templates/`. A `schema.yaml` or model link MUST resolve inside the canonical
   schema root. A template link MUST resolve inside the canonical `templates/`
   directory, matching OpenSpec schema validation. Follow supported directory
   links with cycle detection and reject dangling, cyclic or escaping entries.
   Entries outside this accepted input set are ignored by governance identity.
   Identity records the logical relative path and the dereferenced bytes;
4. encode relative paths as UTF-8 with `/` separators, preserving case, and
   sort them by encoded path bytes;
5. initialize SHA-256 with ASCII
   `sdable-openspec-schema-tree-v1\0`; for each sorted schema file append its
   path byte length as unsigned big-endian `u64`, the path bytes, its content
   byte length as unsigned big-endian `u64`, and the content bytes;
6. render the final digest as `sha256:<lowercase hex>`.

The model digest is `sha256:<lowercase hex>` over the exact
`governance-model.yaml` bytes. Model absence is represented by omitting `model`;
no zero digest or placeholder is persisted.

Core owns runtime identity derivation for resolved schemas. TypeScript build
checks use the same framing and accepted-file rules to reject a noncanonical
built-in `sdable-schema-v1`; they do not become a second runtime identity
producer or publish a parallel digest manifest.

## Project Selection

Supported modes are derived from the native schema name and exact source. No
second Project mode field is introduced.

| Mode | Project config `schema` | Source requirement |
| --- | --- | --- |
| Pure OpenSpec | `spec-driven` | managed package |
| Sdable | `sdable-schema-v1` | managed package |
| External | caller-supplied kebab-case name | project-local `openspec/schemas/<name>` only |

The Project default is stored only through the supported OpenSpec project
configuration. Sdable does not add a second database/config schema field. One
Core Project-config adapter owns every Sdable governance selection/upgrade
write: validation, preservation of existing keys and values, symlink rejection,
semantic re-read, atomic replacement and failure.

Native `openspec init` remains the initialization producer and may create the
initial `spec-driven` config as bootstrap material. The owning initialization
workflow validates the selection first, runs native initialization, then always
makes the one adapter write the final selected schema, including when the
selection is `spec-driven`. No other Sdable command invokes a native config
writer.

Direct edits by a user, Agent snapshot or native CLI are unmanaged Project
material, not an already verified Sdable selection. They receive no cached
authority: the next Sdable read or schema-consuming command derives and
validates the current native configuration. `schema init --default` is not an
Sdable command and is not used to perform a managed Project selection.

The active file follows OpenSpec 2.1.1 resolution: update
`openspec/config.yaml` when present; otherwise update `openspec/config.yml` when
present; create `config.yaml` only when neither exists. It never creates a new
second config while the other supported file remains active.

Reserved namespaces:

- `spec-driven` is always pure managed-package mode;
- names beginning `sdable-` are reserved for managed Sdable governance assets;
- external names MUST NOT equal `spec-driven` or begin `sdable-`.

A project-local schema with a reserved name causes fail-closed shadowing. It is
not accepted as an external override of pure or Sdable mode.

External selection:

- schema name must satisfy OpenSpec kebab-case validation;
- reserved names and prefixes are rejected;
- it must resolve to `source: project`;
- package-only and user-global schemas are rejected;
- an optional `governance-model.yaml` is included only when present and valid;
- the selection entry and every followed schema/model/template link target MUST
  remain in the owning Project or managed worktree material.

OpenSpec source values are preserved exactly:

- pure and Sdable selections resolve as `source: package`;
- external selections resolve as `source: project`;
- `source: user` can never satisfy a Project selection, Change pin or resolved
  governance identity.

Managed execution is isolated before OpenSpec resolves a schema. A user-global
schema is therefore outside the managed Project/user/package view and cannot
shadow, replace or satisfy managed material. Wave 4 does not run a second
un-isolated shadow probe and does not read or mutate the user's schema store.
A project-local schema that shadows a reserved `spec-driven` or `sdable-*`
name remains visible in the exact Project and fails closed.

Existing Projects remain on their current default until an explicit selection or
upgrade command.

## Change Pin

Path:

```text
openspec/changes/<change>/.sdable-governance.yaml
```

The native `.openspec.yaml` schema name is the sole name authority. The sidecar
contains no schema name.

Required shape:

```yaml
schema:
  version: 1
  source: package
  digest: sha256:<schema-tree-digest>
model:
  name: sdable-governance-model
  version: 1
  digest: sha256:<model-digest>
```

Rules:

- `model` is omitted only when the selected schema has no governance model.
- the sidecar binding applies to the schema name in native `.openspec.yaml`;
- `source` is the unmodified OpenSpec resolution source and is either `package`
  or `project`;
- the pin contains no profile, runtime version, Node path, Context Map content or
  architecture facts;
- a user-global schema cannot be observed through the isolated gateway and
  therefore cannot satisfy a pin;
- pin creation is owned by managed Change creation for pure, Sdable and external
  schemas, not Agent input;
- update/archive/recovery preserves the same sidecar identity.

## Schema Inspection Seam

OpenSpec `schema which --json` and `schema validate --json` are cwd-bound and do
not return a root envelope. The gateway SHALL expose them as a distinct command
scope:

- the caller supplies the exact absolute Project or managed-worktree root;
- the gateway verifies that root is a regular directory and sets it as cwd;
- the command is rejected if a store flag or other root-selection option is
  present;
- no Host or resolver caller performs a second root check;
- root-reporting commands retain their existing exact `root.path` validation.

This is a gateway-owned command classification, not an exception implemented by
schema callers. The exact Project root remains the regular-directory command
scope from Waves 1-3; supported schema links are resolved below that root by the
governance resolver with the containment and cycle rules above.

## Lifecycle

### Project initialization

1. Human selects pure, Sdable or external.
2. Gateway validates choice through the cwd-bound schema inspection seam.
3. OpenSpec initialization runs with isolated global roots and core profile.
4. Native initialization may create a bootstrap config; the one Sdable adapter
   then atomically applies the final selection, including `spec-driven`, to the
   active supported Project config file.
5. No Change pin or Context Map is created.

### Change creation

1. Resolve Project default or explicit managed selection and source.
2. Validate schema and optional model identity.
3. Invoke `new change --schema <name>` through the gateway.
4. Verify returned Change schema and root.
5. Write `.sdable-governance.yaml` with exact source/version/digest.
6. Verify native metadata and sidecar agree before admitting the Change.

Pin creation applies to pure, Sdable and external Changes.

For an external schema, `openspec/schemas/<name>` remains Versioned Project
material. It travels with the normal Git checkout/attempt worktree used by the
existing Workspace lifecycle; Wave 4 does not copy a second schema body into
`openspec/changes/<change>` or create a new pre-Attempt Workspace aggregate.
Managed Change creation binds the schema tree present in its actual isolated
material. The sidecar and schema are committed together when the Change
material is committed.

Schema-consuming work at a later stage validates the schema in the Git
worktree/checkout that owns the Change material. Running uses the bound Attempt
workspace under `managed-execution`; a later Project source edit does not
invalidate that Running Change or become its semantic basis. A missing external
schema in the owning commit/worktree fails closed.

The existing Sdable Change/command receipt and exact `openSpecChangeName` prove
creation ownership. If sidecar write or final validation fails, the Change is
retained as quarantined and non-admissible. Recovery retries the sidecar from
the same owning command. It does not delete the directory, native metadata or
any possibly user-authored file.

### Change execution/read

1. Read native metadata and sidecar.
2. Resolve schema by managed CLI.
3. Recompute exact schema/model content identity.
4. Reject missing, shadowed, changed or non-matching-source content.
5. Execute the OpenSpec operation only after identity matches.

The exact check applies to schema-consuming operations in the root that owns
the Change material. Ordinary listing/read projection does not invent a schema
identity. Running continues to use the bound Change Workspace under the existing
`managed-execution` contract.

Agent-facing snapshots are execution material, not governance mutation
authority. If an Agent or user invokes native OpenSpec directly and creates
Change material without the Sdable sidecar, that material is unbound and fails
schema-consuming admission exactly like legacy material. It does not become a
managed Change merely because it appeared after Wave 4. An explicit bind may
adopt it only from its native schema name and exact resolved content.

### Legacy Change binding

Changes created before this Wave may have a native schema name but no sidecar,
or may rely on the native Project default when metadata is absent.

- ordinary read remains available;
- schema-consuming write/execute fails closed with `GovernanceBindingMissing`;
- an explicit bind command resolves the current exact schema/model for that
  native name and writes the sidecar;
- binding never changes `.openspec.yaml`, Project default or material content;
- a Change without native schema metadata requires explicit native material
  repair before binding; Sdable does not invent the schema name from the current
  default.

### Default upgrade

1. Human chooses a new Project default schema.
2. Sdable validates the new asset and writes Project config explicitly.
3. Existing Changes keep their native schema name and sidecar pin.
4. New Changes use the new default.
5. No material migration or old Change rewrite occurs implicitly.

### Material migration boundary

Wave 4 does not implement active Change material migration. Default upgrade is
not material migration. If a selected schema/model or Change material cannot
satisfy its existing pin, schema-consuming work fails closed and retains all
material.

Changing schema/model content already used by a Change requires a separate
explicit OpenSpec Change with its own owner, migration command, validation,
interruption/failure recovery and Human approval. Until that Change exists,
there is no automatic copy, sidecar rewrite, `.openspec.yaml` rewrite or
fallback. This boundary is a Wave 4 non-goal, not a hidden implementation step.
The future Change's producer is the Project governance command, its consumer is
the owning Change material, and failures must retain the original material and
pin. No Wave 4 code may pre-create that seam.

## Failure Semantics

| Failure | Required result |
| --- | --- |
| global custom profile present | isolated for every command; never used by init/update materialization; user file unchanged |
| managed workflow profile baseline unavailable | init/update materialization fails closed |
| schema name invalid or unknown | reject before Change materialization/config write |
| external schema not project-local | reject; no user/package fallback |
| reserved name used by project-local schema | reject pure/Sdable mode shadowing |
| user-global schema has the selected name | invisible under managed isolation; never resolve or substitute it |
| schema/model digest mismatch | reject pin validation; no CLI semantic result accepted |
| same-name project schema shadows pin | reject exact resolution |
| native metadata and sidecar disagree | reject Change |
| pin missing on a new managed Change | reject admission |
| legacy Change lacks a pin | allow ordinary read; reject schema-consuming write/execute until explicit bind |
| legacy Change lacks native schema metadata | require explicit native repair; do not infer from Project default |
| pinned version absent after upgrade | fail closed; retain existing Change |
| schema upgrade selected | affects new Changes only unless explicit migration exists |
| direct native config mutation | treated as unmanaged current Project material; validated afresh and never inferred as a cached Sdable selection |

## Legal Seams

- Managed runtime manifest: runtime/package identity.
- OpenSpec CLI: schema parsing, validation and native artifact behavior.
- Sdable governance resolver: exact schema/model identity and pin.
- Project config: sole Project default schema selection.
- Change sidecar: exact Change governance pin.
- Host adapter: explicit command input/output only.
- Agent snapshot: exact execution material only; unbound native Change writes
  are not governance admission.
- Change Workspace: owns the material scope used by Running and exact pin
  validation.

## Prohibited Tracks

- Project-selectable or Change-pinned profile.
- Reading or mutating user-global OpenSpec profile/config.
- Reading the user-global schema store in the managed resolver or adding an
  un-isolated shadow probe.
- Applying a profile readiness gate to commands that do not materialize workflows.
- A second Project schema registry in Sdable storage.
- A second schema body copied into each Change.
- A second pre-Attempt Change Workspace or an implicit external-schema snapshot.
- Duplicating the native schema name in the governance sidecar.
- Name-only replay acceptance.
- User-global or package-only schema accepted as external Project selection.
- Treating an Agent snapshot or direct native CLI write as managed Change
  admission without a sidecar.
- Silent fallback when a pin is missing or mismatched.
- Context Map or landing fields in Wave 4.
- A Wave 4 active material migration, sidecar rewrite or native config writer
  outside the owning adapter/bootstrap sequence.
- Inferring pure/Sdable/external selection from existing files without an
  explicit command.

## Work/Review Protocol

The separate work context must record symptom, trigger, earliest wrong boundary,
root cause, shared owner and proof for every implementation fix.

The independent CR classifies findings:

- **A frozen-contract violation**: blocking, return to the shared owner;
- **new architecture requirement**: update this contract/OpenSpec first;
- **implementation smell**: record with owner; block only if it prevents this
  contract.

Tests cover the minimum success, rejection and recovery behavior. No expanded
Scenario matrix, private structure assertion or source-byte freeze is required.

## CR Checklist

- [ ] profile remains isolated, core-only for init/update materialization and outside Project/Change state;
- [ ] OpenSpec schema and Sdable model responsibilities remain separate;
- [ ] one canonical asset identity producer exists in Core and TS build checks;
- [ ] schema inspection is owned by a gateway cwd-bound command seam;
- [ ] Project default uses only OpenSpec project config; native init bootstrap
      is followed by the one Sdable governance writer;
- [ ] reserved names prevent pure/Sdable shadowing;
- [ ] external schema is project-local only and avoids reserved names;
- [ ] Change native metadata and sidecar agree;
- [ ] the sidecar binds identity without duplicating the native schema name;
- [ ] exact pin uses OpenSpec `package|project` source without renaming;
- [ ] project-local reserved-name shadowing fails closed and user-global schema
      state is absent from the managed environment;
- [ ] schema version and canonical digest rules are reproducible by Core and
      built-in build checks;
- [ ] schema and model incompatibility have separate failure ownership;
- [ ] default upgrade affects only new Changes;
- [ ] legacy binding is explicit and does not infer missing native schema;
- [ ] missing/mismatched pinned content fails closed;
- [ ] external schema identity follows the owning Git checkout/worktree
      material, adds no second schema body and does not turn Project source
      edits into Running blockers;
- [ ] Agent snapshot writes cannot become managed admission without a pin;
- [ ] no Context Map, landing or Wave 6 refactor enters this batch;
- [ ] tests prove the contract rather than implementation shape;
- [ ] host/UI exposes explicit selection without inventing defaults.

## Definition of Done

- Wave 4 OpenSpec delta and this contract pass independent CR;
- `sdable-schema-v1` and governance model identity stage with the managed
  runtime;
- profile isolation/core baseline is executable;
- Project explicit selection and explicit default upgrade work for pure,
  Sdable and external project-local schemas;
- managed Change creation writes and validates the exact pin;
- project-local same-name shadowing, missing content and upgrades fail or
  advance exactly as defined;
- user-global profile/schema state is isolated and cannot substitute managed
  material;
- external schema pin validation follows the owning Git checkout/worktree rather
  than mutable Project source, without a parallel schema snapshot;
- Agent snapshot or direct native Change material is not admitted without an
  explicit binding;
- focused verification and final independent CR pass;
- no Wave 5/6 behavior is present.
