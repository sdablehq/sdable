# TraceCell Construction Plan

Status: active segmented plan

## Operating rule

The reconstruction does not reinstate the retired self-governance daemon,
managed binding or typed governance gate. The active documentation and scoped
tests are the construction basis. Each segment produces an inspectable commit
and verifies its own boundary; small cross-segment drift is reconciled after the
first coherent version.

No segment may claim a downstream capability merely because its document,
schema or placeholder exists.

## Phase 0 — freeze the implementation basis

Outputs:

- active product contract;
- active surface contract;
- traceable Figma register;
- completed Figma confirmation record;
- Zone documents with explicit inputs, outputs, invariants and failure tests;
- non-authoritative construction-package contracts;
- complete user-story coverage and omission audit.

Gate: product-surface implementation waits for Figma confirmation. Runtime Zone
documentation and isolated contract tests may proceed in parallel when they do
not guess an unresolved UI decision.

The Light interaction direction was confirmed on 2026-08-06 for U1 construction.
The [surface contract](surface-contract.md) records the interaction decisions.
Dark, exhaustive narrow-window/keyboard coverage and final motion acceptance
remain later U1/T1 obligations.

Construction status: the first Z00 bootstrap slice is now implemented. It
covers the registry, consent boundary, native folder-picker adapter, safe
management removal, source availability/reveal, Draft creation and the
Projects empty/list/detail surface. See the internal Z00 construction record
(not part of the public source tree) for delivered versus remaining work; the
full Z00 output list below is not yet complete.

K0 status: the serializable Core authority slice is now implemented with
command idempotency, revision conflicts, transition ownership, Host-effect
WriterLease fencing and prepared receipts. Tauri now loads it and exposes the initial
Change lifecycle, persisted Workspace/Attempt binding and joined Q1 project
projection; durable append/replay envelopes and remaining cross-view joins
remain later; see the internal K0 construction record (not part of the public
source tree).

C1 status: the read-only OpenSpec catalog, revision-checked Draft editor, Node
Runtime Resolver, version-locked OpenSpec resource staging and controlled
init/uninstall command boundaries are implemented. Init is reachable from the Project flow when capability is
available; OpenSpec semantic mutation remains gated; see the internal C1
construction record (not part of the public source tree).

## Z00 — project registry and clean bootstrap

Purpose: start the new product without importing retired runtime composition.

Outputs:

- minimal workspace manifests;
- deterministic local bootstrap;
- persistent SourceTree-like Projects/Changes workspace and project switching;
- native operating-system folder picker integration for `Add project…` and
  validated single-folder drag/drop;
- disclosed removable management consent and project binding/data-root
  selection after the picker returns;
- project-level Change creation/opening, system-file-manager, settings and
  unregister-without-source-deletion actions;
- Git initialization when the confirmed project has no repository;
- visible project `.sdable` adoption manifest with a nested ignore for its
  Sdable-owned worktree;
- no dependency on retired self-governance state, the old daemon or historical
  worktrees;
- smoke tests proving a clean checkout can start.

Authority contract: [`Z00`](../zones/z00-project-registry-bootstrap.md).

## K0 — root authority, identity and CAS/fence

Purpose: define the smallest trustworthy control kernel.

Outputs:

- Project, Change and Attempt identity;
- Stage and condition vocabulary;
- command idempotency and optimistic concurrency;
- CapabilityEpoch/fence and Host-effect WriterLease primitives;
- append-only receipts for recoverable effects;
- restart and stale-writer failure tests.

Authority contract: [`K0`](../zones/k0-root-authority.md).

## C1 — Definition and Requirement contract

Purpose: load and edit the semantic basis without creating a second authority.

Outputs:

- version-locked OpenSpec adapter;
- exact Spec addressing and multi-Spec Change creation input;
- controlled OpenSpec delta creation for proposed Spec additions and edits;
- prospective Draft, story/proposal, Requirement and Principle selection;
- explicit destination branch selection and freeze at approval;
- Draft revision and stale-review semantics;
- Human creation, deletion, review and approval boundaries.

Authority contract: [`C1`](../zones/c1-definition-requirement.md).

## M1 — Git material identity

Purpose: bind approved work to exact physical material.

Outputs:

- repository/ref observation;
- managed branch and worktree allocation;
- one isolated `.sdable/worktree/<workspace-id>/` per Change;
- commit/tree/diff identity;
- worktree open/reveal operation;
- cleanup and restart-safe reconciliation from persisted bindings and Git reality;
- path traversal, dirty/untracked source rejection, unexpected managed-worktree
  changes and stale binding failure tests.

Authority contract: [`M1`](../zones/m1-git-material.md).

## S1 — Agent session foundation

Purpose: establish Chat before writable execution.

Outputs:

- Agent connection adapters and credential/configuration surface;
- connection-scoped routing for Draft Review, Mainline Run and New Session;
- Mainline and Sidecar origin;
- one Chat Workspace projection for every Change conversation; Detail exposes
  status and an explicit route but no transcript/message snapshot;
- global Running/unread work queue;
- session connectivity retry, conversation archive, terminal error and transcript privacy boundaries;
- Agent-disconnected projection with project facts still available;
- explicit Human resume after restart; no automatic session resume.

This segment depends on K0 identity. It does not authorize workspace mutation.

S1 status: provider-neutral session identity, explicit connection/archive CAS,
restart disconnect-without-resume, append-only transcript events with
deduplication/ordering checks, native history-count projection, and an
explicit provider-neutral New Session entry with origin/scope selection are
implemented. Provider transport, credentials, and adapter-owned transcript
mapping remain intentionally unresolved.

Authority contract: [`S1`](../zones/s1-agent-session.md).

## X1 — Agent collaboration and recovery

Purpose: give Change Sessions bounded peer awareness for cooperative Workspace
edits, own execution condition, and settle Host external effects across restart.

Outputs:

- bounded transcript-free peer Session context on a new Session's first turn;
- Run, Stop and Stop All commands plus `Await Run`;
- concurrent Mainline/Sidecar admission without a cross-Session write lock;
- prepared and settled construction-effect receipts;
- stale Host-effect fencing, restart reconciliation and explicit Human resume;
- concurrency, crash-at-boundary and duplicate-settlement tests.

The first concrete Preview provider is Apple Containerization, fixed by
[`apple-containerization-preview-runtime-v1.md`](apple-containerization-preview-runtime-v1.md).
It binds the exact Attempt worktree to one Attempt-namespaced runtime instance,
allocates a loopback-only host port, exposes an HTTP-ready endpoint, and owns
logs and bounded temporary captures. Peer Session guidance remains a prompt-level
Agent coordination contract; the runtime isolates the Preview workload and does not
claim to isolate a user-owned Agent.

This segment depends on K0, M1 and S1.

Authority contract: [`X1`](../zones/x1-execution-recovery.md).

## E1 — Evidence ledger and garbage collection

Purpose: preserve observations without letting Evidence payloads or Agent claims
become acceptance.

Outputs:

- typed text, code/terminal and image Evidence;
- content-addressed Evidence blob storage;
- exact Requirement, Candidate basis, actor/session and construction binding;
- inline and dialog projection contract;
- basis applicability projected as Evidence presence or absence;
- retention and garbage-collection rules;
- atomic batch, duplicate submission and missing payload failure tests.

Authority contract: [`E1`](../zones/e1-evidence-ledger.md).

## P1 — Candidate projection and seal

Purpose: turn observed workspace material into an immutable candidate.

Outputs:

- Candidate identity from exact Git material;
- Requirement/Evidence completeness fold;
- applicable Evidence selection;
- Candidate sealing failure projection while the Change remains Running;
- immutable seal and successor Candidate behavior;
- incomplete or stale submission remains Running.

Authority contract: [`P1`](../zones/p1-candidate-seal.md).

## R1 — Ready formation

Purpose: derive Ready without an Agent setting Stage.

Outputs:

- deterministic Ready eligibility;
- no separate Human Review state or projection;
- per-Requirement Evidence access;
- Candidate diff and limitations;
- Ready Detail and Rework entry.

Authority contract: [`R1`](../zones/r1-ready-formation.md).

## W1 — withdrawal, recheck and Rework

Purpose: safely leave or invalidate Ready.

Outputs:

- basis change invalidation;
- Rework Agent Chat;
- successor Draft creation;
- lineage and preserved receipts;
- repeated or racing withdrawal failure tests.

Authority contract: [`W1`](../zones/w1-withdrawal-rework.md).

## A1 — Accept, integrate and close

Purpose: make Human Accept the final authority boundary.

Outputs:

- basis-bound Human Accept;
- version-locked OpenSpec archive/promotion;
- controlled Git integration;
- dirty-destination preflight against the frozen destination head without
  automatic stash or discard;
- failed-Accept progress with `Rework` back to Running;
- workspace cleanup;
- Done and Cancelled terminal receipts;
- Return to Draft successor creation;
- partial integration and restart recovery tests.

Authority contract: [`A1`](../zones/a1-accept-integration.md).

## Non-authoritative composition packages

Authority Zones are composed through four independently testable packages:

- `Q1` — rebuildable query/projection
  models shared by Board, Detail, Chat and dialogs;
- `H1` — least-privilege native folder,
  filesystem, process, credential and lifecycle capabilities;
- `U1` — confirmed product surface,
  i18n, Guide, accessibility and theme composition;
- `T1` — packaging and honest
  end-to-end acceptance evidence.

The stack family and authority split are frozen in the internal
construction-package index (not part of the public source tree). Exact library and OpenSpec versions are pinned in clean manifests and
lockfiles after current compatibility verification; version guesses in prose
are not implementation authority.

## U1 product surface composition

After Figma confirmation, build the surface in independently reviewable slices:

1. project entry, management consent, shell, Navigation,
   canvas and fixed Chat rail;
2. Board columns, Card anatomy, Terminal fold and tag-color cycle;
3. Detail primary workspace, lifecycle progress, Current/History Stage deck and tabs;
4. Chat primary workspace and assistant-ui session projections;
5. Create Change and Draft read/edit flows;
6. Running, Ready, Done and Cancelled details;
7. dialogs, peer Session activity, Agent disconnect and Evidence viewers;
8. Specs, Principles, their empty states, Guide and Settings;
9. destination branch, safe integration recovery, i18n, ellipsis, scrolling and
   reduced-motion/reduced-transparency states;
10. after Light confirmation, a separate Dark token/theme pass, followed by
    narrow-layout and keyboard-focus acceptance coverage.

Each slice must use real projection contracts or explicit fixtures matching
those contracts. Demo-only nesting must not silently define Domain storage.

The complete path and required recovery proof are tracked in
[`user-story-coverage.md`](user-story-coverage.md). A segment is not closed when
its happy path exists but its corresponding matrix failure path does not.

## First coherent-version reconciliation

After the first complete vertical product path exists:

1. compare implementation with the confirmed Figma frames;
2. compare persisted fields with the active product contract;
3. delete unused speculative fields and compatibility paths;
4. reconcile naming and small visual drift;
5. rerun lifecycle, recovery, accessibility and clean-bootstrap tests;
6. record remaining deliberate gaps rather than hiding them behind fallbacks.
