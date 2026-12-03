# Spec Delta

## Purpose

Define one Project-owned Context Map for accepted architecture facts and one
Change-owned proposed landing, without creating a second semantic authority or
runtime aggregate.

## ADDED Requirements

### Requirement: Context Map is the single accepted architecture authority

Sdable SHALL store accepted bounded contexts, aggregates, invariants,
relationships, owners, lifecycle boundaries and capability/Spec associations in
the Git-versioned Project file `openspec/sdable/context-map.yaml`. The map SHALL
NOT contain source inventories, private implementation structure, Current Spec
body, task/UI state or runtime facts. A parsed map or Host projection SHALL be
read-only cache, not persisted architecture authority.

#### Scenario: Map contains unsupported or contradictory facts

- **WHEN** the map has unknown fields, duplicate identities, an unknown relationship endpoint, a self relationship or invalid identifiers
- **THEN** the schema-consuming operation SHALL fail closed with a governance diagnostic
- **AND** the original map SHALL remain unchanged

#### Scenario: Explicit context boundaries remain representable

- **WHEN** two contexts declare reciprocal contracts, a context owns no aggregate, or a structural landing retires the final context and its relationships
- **THEN** the normalized map SHALL preserve the reciprocal contracts and accept the zero-aggregate context or higher-revision empty map
- **AND** a self-relationship, fake aggregate or negative revision SHALL remain invalid

### Requirement: Context Map coverage metadata remains explicit

Optional `decisionRefs` SHALL identify contained accepted architecture decision
files. Unresolved `specKeys` SHALL be reported as coverage gaps rather than
guessed or silently treated as a valid Current Spec association. Spec-key
coverage SHALL consume the existing read-only Current Spec inventory.
`contextEvidence` SHALL remain declarative rationale for Human review, not an
inferred proof of completeness.

#### Scenario: Coverage gaps and decision references remain explicit

- **WHEN** the map contains an unresolved capability key or a decision reference
- **THEN** unresolved keys SHALL be reported from the Current Spec inventory as coverage gaps
- **AND** each decision reference SHALL resolve to a contained regular Project file or fail validation

### Requirement: Context Map identity is canonical and revisioned

The Context Map SHALL carry the compatible governance model identity, a positive
monotonic revision and a deterministic canonical digest. Its normalized identity
SHALL depend on accepted semantic entries rather than comments, indentation or
source entry order.

#### Scenario: Accepted map is read and validated

- **WHEN** Sdable reads a Context Map for a v2 Project
- **THEN** it SHALL validate the model identity, revision, bounded entries and relationships before returning a projection
- **AND** it SHALL report the canonical digest used by Change base pins
- **AND** unresolved `specKeys` SHALL be returned as explicit coverage gaps while contained decision references remain validated
- **AND** comments, indentation or entry order SHALL NOT change the canonical digest or revision

### Requirement: v2 Project selection initializes architecture governance mechanically

The versioned `sdable-schema-v2` asset SHALL be compatible with governance model
version 2. A new Project explicitly selecting that schema SHALL receive an empty
revision-1 Context Map with no inferred contexts. An explicit Project upgrade to
v2 SHALL validate existing v2 map material or create the same empty baseline
when none exists. Map preparation SHALL complete before Project config
activation. Pure, external without model v2, and v1 Projects SHALL remain
readable without forced migration.

#### Scenario: New Project selects v2 governance

- **WHEN** Human explicitly initializes a Project with the v2 Sdable schema
- **THEN** the native Project schema and managed model identity SHALL validate
- **AND** Sdable SHALL create the empty revision-1 Context Map without analyzing source
- **AND** Project config SHALL become active only after the map is valid

#### Scenario: Existing Project upgrades to v2

- **WHEN** Human explicitly changes an existing Project default to v2
- **THEN** Sdable SHALL preserve existing Changes and create or validate the Context Map only through that explicit operation
- **AND** it SHALL NOT infer contexts from existing source or Specs
- **AND** map preparation failure SHALL leave the prior schema active and retry SHALL reuse valid inert map material before activation

#### Scenario: Governance mode follows model identity

- **WHEN** a Project is pure, v1 or external without model v2, or an external schema declares model v2
- **THEN** only the model-v2 case SHALL require Context Map base/landing/closeout
- **AND** missing map material SHALL NOT block ordinary reading for the other modes
- **AND** schema-name namespace alone SHALL NOT decide Context Map semantics

### Requirement: Change landing is a proposed delta against exact accepted facts

Each model-v2 Change SHALL have one `.sdable-context.yaml` landing and one exact
Context Map base revision/digest in its Wave 4 governance sidecar. The landing
SHALL NOT duplicate schema/model identity or become a live Context Map.

#### Scenario: v2 Change is created

- **WHEN** Sdable creates a Change under a compatible v2 Project governance selection
- **THEN** the governance sidecar SHALL retain the exact schema/model pin and record the accepted Context Map base
- **AND** Sdable SHALL create a draft landing without publishing architecture facts
- **AND** the owning Definition-materialization action SHALL store the anchor in its durable reserved result

#### Scenario: Proposal edits remain distinct from binding edits

- **WHEN** Agent or Human marks a landing complete or edits its affected contexts and evidence
- **THEN** the edit SHALL remain untrusted proposal material until shared validation rechecks it
- **AND** completion SHALL NOT require or infer a separate Sdable command receipt
- **AND** material validation SHALL check the sidecar base against the applicable accepted map; Action transitions SHALL preserve any recorded materialization receipt
- **AND** an anchor missing from existing managed material SHALL NOT be reconstructed from the sidecar

#### Scenario: Landing remains draft or contradictory

- **WHEN** a v2 Change has a draft landing, invalid kind/mutation/evidence, missing existing-context evidence or a behaviorSpec outside the Change
- **THEN** schema-consuming Change validation SHALL reject it
- **AND** ordinary reading and the original proposal material SHALL remain available

#### Scenario: Accepted map advanced after landing base

- **WHEN** the current Context Map revision or digest no longer matches the sidecar base
- **THEN** landing validation and closeout SHALL reject the stale base
- **AND** SHALL NOT rebase, text-merge or infer a newer architecture base

### Requirement: Model-v2 binding anchor is immutable and managed

The owning Definition-materialization Action SHALL store a governance binding
anchor for the exact sidecar in its durable reserved result. After first write,
the Action owner SHALL reject removal or change of that anchor through generic
writes, completion, failure, pending commit, restart or recovery. Native files alone SHALL NOT authorize an Attempt. The confirmed
Draft revision and approved execution commit SHALL determine startup admission.

#### Scenario: Confirmed Draft revision starts without a materialization Action

- **WHEN** a governed Draft has an applicable confirmed Definition and an approved execution commit but no historical DefineChange Action
- **THEN** startup SHALL validate its actual materials and atomically establish the frozen basis and Attempt under the approved Draft revision
- **AND** execution, inspection, acceptance and recovery SHALL consume their owned materials and receipts independently of any Definition-materialization Action digest

### Requirement: Complete landing classifies and evidences architecture impact

A complete landing SHALL declare change kind, affected accepted contexts,
bounded context/relationship upserts or removals when applicable, rationale,
and completeness evidence for affected existing contexts. A mixed landing SHALL
have both at least one contained Change behavior Spec and an architecture
mutation.

#### Scenario: Complete landing supplies classification and evidence

- **WHEN** a landing is marked complete
- **THEN** it SHALL include a valid kind, rationale and evidence for every affected existing context
- **AND** a mixed landing SHALL include both behavioral context impact and architecture mutation
- **AND** structural or mixed mutations SHALL produce a valid proposed Context Map

### Requirement: Landing validation is one non-mutating governance boundary

One Sdable governance validator SHALL own Context Map parsing, canonicalization,
landing parsing, base freshness and proposed transition validation. Reading or
validating a landing SHALL NOT modify the accepted Context Map. OpenSpec schema
validation SHALL NOT be treated as validation of Sdable Context Map semantics.

#### Scenario: Agent or Host validates a proposed landing

- **WHEN** a Change landing is submitted for validation
- **THEN** the shared Sdable validator SHALL evaluate the exact sidecar base and proposed transition
- **AND** a successful result SHALL expose the unchanged base and prospective result identity without writing the live map
- **AND** native OpenSpec schema validation SHALL NOT establish Context Map or landing semantic validity

#### Scenario: Approved Definition materializes a v2 Change

- **WHEN** managed Change creation or approved Definition projection/materialization writes Change material
- **THEN** one shared material owner SHALL preserve or create the native schema, governance pin/base and landing together
- **AND** observation, conflict and recovery SHALL include both governance sidecars

### Requirement: Accepted Change advances Context Map atomically

For an accepted model-v2 Change, the validated landing and resulting Context
Map SHALL land in the same Git material and commit as the archived Change.
Structural and mixed landings SHALL advance the map revision by exactly one.
NonArchitectural and behavioral Changes SHALL leave map facts and revision
unchanged. Rejection, conflict, Stop, failed merge or failed commit SHALL NOT
publish a partial source map.

#### Scenario: Structural Change is accepted

- **WHEN** Human accepts a Change with a complete valid structural or mixed landing
- **THEN** the accepted commit SHALL contain the archived Change and its proposed Context Map result
- **AND** the source Project revision SHALL advance only through the existing target publication effect

#### Scenario: Behavioral Change is accepted

- **WHEN** Human accepts a Change whose landing kind is behavioral or nonArchitectural and valid
- **THEN** the accepted map facts and revision SHALL remain unchanged
- **AND** the landed Change history SHALL remain readable

### Requirement: All Accept paths use one Context Map material seam

Ordinary Accept and prepared integration SHALL use one shared CommitWorktree
preparation seam after the existing archive step. It SHALL reconstruct the map
only from accepted material plus the complete landing and SHALL reject Candidate
edits to the accepted map. The seam SHALL NOT archive again.

#### Scenario: Accept conflicts or is interrupted

- **WHEN** map application, archive, merge, commit, Stop or target publication fails or becomes conflicted, or the Candidate edits the accepted map
- **THEN** the source Context Map SHALL retain its prior accepted revision and bytes
- **AND** replay from the original active or archived landing SHALL either apply once, recognize the exact desired result as already applied, or fail stale without partial publication
- **AND** accepted material SHALL be reconstructed only from accepted base facts plus the validated landing

### Requirement: Context governance preserves existing authority boundaries

Wave 5 SHALL NOT alter Wave 4 schema/model pin ownership, OpenSpec's schema and Change artifact ownership, current Project/Change lifecycle ownership or Current Spec authority. Existing v1 Changes SHALL retain their pins and remain valid without a Context Map. The v2 Context Map path SHALL be contained Project material and must not become a runtime configuration, Agent transcript, evidence ledger or second database.

#### Scenario: Existing v1 Change is read or used

- **WHEN** a Change is pinned to Wave 4 v1 governance
- **THEN** it SHALL retain its existing behavior and identity
- **AND** Wave 5 SHALL NOT require a Context Map base, landing or new governance binding anchor for it

#### Scenario: Context Map path escapes or is a link

- **WHEN** `openspec/sdable`, `context-map.yaml` or a Context governance write target is a symlink, non-regular object or path outside the owning Project/worktree
- **THEN** the governance operation SHALL fail closed
- **AND** no external or partial map write SHALL occur
