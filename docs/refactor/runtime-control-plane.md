# Runtime Control Plane

> Historical architecture note. Its shared `CommandContext`, `Domain operation`,
> `InteractionJournal`, migration order, and `src/control` layout were replaced
> before launch by [Typed Action Dispatcher](./typed-action-dispatcher.md).
> Domain ownership sections remain useful background, but this document is not
> an implementation or compatibility contract.

## Decision

SDable has four domain controllers: Session, Change, Preview, and Behavior. A
thin Project Registry locates their project scope. The controllers share one
interaction contract and one diagnostic journal, but retain typed domain
commands, authoritative stores, lifecycles, and projections.

The control plane is not a fifth business authority. It routes a typed command
to one owner, records its execution boundary, and invalidates projections after
the owner has durably settled its state.

## Invariants

1. Every mutable runtime fact has exactly one controller that may write it.
2. Commands are unicast to that owner. Events notify observers; they never
   perform required business side effects.
3. Cross-domain work is explicitly orchestrated by the controller that owns the
   user intent. Every required step returns a receipt or a typed failure.
4. UI state is a disposable projection. A missed notification is repaired by
   querying the latest projection revision.
5. Long-running work always reaches completed, failed, or cancelled within its
   declared deadline. Process loss is reconciled to a recoverable failure or a
   resumed operation on startup.
6. The Host derives command identity, project/change/attempt/session scope,
   material basis, deadline, and actor whenever it already knows them. Agents
   supply only irreducible business input.
7. Interaction logs explain execution but do not replace domain authority.

## Owners

### SessionController

Owns durable Session identity, provider binding, connection and reconnection,
per-Session Turn admission, cancellation, transcript, Agent runtime processes,
adapter capability discovery, bounded same-Change peer context, tool transport,
MCP server lifecycle, and the Session projection. It does not assign exclusive
cross-Session Agent write ownership.

`ToolGateway` is a Session submodule. It owns tool registration, input/output
schemas, provider-specific result normalization, and routing. It does not own
the business effect of a Change, Preview, or Behavior tool.

### ChangeController

Owns Contract and Requirement association, Change and Attempt lifecycle,
Evidence and EvidenceBinding, Candidate, Ready, Human Accept, Change Operations,
managed worktree binding, material basis, allowed actions, and the Change
projection.

Worktree remains a Change submodule because it has no product identity or
lifecycle independent of a Change or Attempt.

### PreviewController

Owns Preview profile and capability assessment, runtime reconciliation,
Apple Containerization process lifecycle, readiness, persistent Web and Tauri
computer sessions, observation/capture operations, exclusive automation leases,
deadlines, cancellation, cleanup,
artifacts, and the Preview projection.

Change may bind an Attempt to a Preview runtime and reserve a UI location for
its projection. Change does not write Preview runtime state.

### ReachabilityController

Owns Project-scoped Scenario Reachability identity, Draft and Accepted revisions,
semantic applicability, Change impact history, Human editing/deletion, and
SessionContext injection. It records how a scene becomes reachable; Preview owns
the live interaction that follows the record.

### BehaviorController

Owns effective Spec and Principle catalogs, revision and basis, applicability,
SessionContext injection documents, Principle mutation, OpenSpec validation and
accepted Behavior write-back, and the Behavior projection.

Unaccepted proposed OpenSpec deltas remain Change material. Applying an accepted
delta is an explicit Change-to-Behavior command with a receipt.

### ProjectRegistry

Owns only Project identity, source path, registration, and lookup of controller
scope. It may aggregate controller projections for a screen but cannot mutate
their domain state.

## Shared interaction contract

The contract standardizes semantics, not payload shape. Domain payloads remain
strongly typed.

### CommandContext

- `commandId`: Host-generated idempotency and correlation identity.
- `domain`: session, change, preview, or behavior.
- `action`: stable semantic action key.
- `projectId`: owning Project scope.
- `resourceId`: controller-owned target identity when applicable.
- `expectedRevision`: optional optimistic concurrency boundary.
- `receivedAtMs` and `deadlineAtMs`: Host-generated execution window.
- `actor`: human, agent Session, or host recovery.

### Command acceptance

A command returns immediately with either a typed rejection or an accepted
receipt containing `commandId`. Short commands may also contain their completed
result. Long commands expose their current domain operation identity.

### Domain operation

Only work that can outlive the initial command owns an operation. All domain
operations expose the common terminal semantics `completed`, `failed`, and
`cancelled`; a non-terminal operation is `running`. Domain-specific phases are
strings owned by that controller. `recoverable` describes whether the same
intent may resume after failure without inventing another lifecycle fact.

### Projection invalidation

After durable mutation, the controller increments its projection revision and
emits only `{ domain, projectId, resourceId?, revision }`. Consumers query the
authoritative projection and ignore revisions older than the one already
rendered.

### InteractionJournal

The Host appends one structured record at command receipt and every meaningful
phase or terminal transition:

- command id, domain, action, scope, actor, and causal command id;
- status, phase, timestamp, and deadline;
- projection revision after durable settlement;
- typed error code, message, failed phase, and recoverability;
- result receipt summary, never secrets or full conversation content.

The journal is diagnostic and append-only. Domain stores remain authoritative.

## Transport rules

1. Tauri commands carry requests and immediate acceptance/rejection.
2. A Tauri Channel carries ordered progress for one long operation.
3. Tauri events carry lightweight projection invalidations only.
4. Frontend startup and event-gap recovery query controller projections.
5. Agent tools call the same typed controller commands through ToolGateway.
6. MCP tools declare both input and output schema. Adapters normalize provider
   envelopes once at ToolGateway and return one canonical tool result.

## Cross-domain orchestration

Required cross-domain effects are explicit calls, not event choreography.

### Approve and Run

1. Change validates and freezes the confirmed Contract.
2. Change binds or creates its managed worktree and Attempt.
3. Change requests `Session.ensureMainline` with the exact Change scope.
4. Session returns the reused or created Session receipt.
5. Change records the receipt and enters Running/Active.
6. Any failure settles the Change operation with the failed phase and performs
   only already-declared compensation.

### Agent Preview capture

1. Session ToolGateway validates and normalizes the tool call.
2. ToolGateway sends `Preview.capture` with Host-derived Change/Attempt scope.
3. Preview owns the capture operation, progress, deadline, subprocesses,
   artifact persistence, and cleanup.
4. Preview returns one canonical CaptureReceipt containing the exact image path
   and provenance.
5. ToolGateway normalizes that receipt for the provider without changing its
   business meaning.

If Session disconnects, Preview still settles its operation. If Preview fails,
Session receives a typed terminal error instead of an indefinitely pending tool
call.

## Delete and preserve matrix

### Delete during migration

- frontend local state that duplicates a controller projection;
- polling whose only purpose is compensating for missing invalidations;
- command handlers that directly coordinate several controller stores;
- required side effects triggered only by broadcast listeners or callbacks;
- provider-specific tool result handling outside ToolGateway;
- in-memory-only long-operation state without deadline/recovery settlement;
- Preview lifecycle or capture state written from Change/UI code;
- Behavior facts independently reconstructed inside Session callers.

### Preserve and move behind controllers

- Core Change, Requirement, Attempt, Evidence, Candidate, Accept invariants;
- SessionStore identity, transcript, revision, and persistence;
- RuntimeStore Preview profiles, bindings, service observations, and captures;
- PrincipleStore and OpenSpec catalog/materialization rules;
- existing validated provider adapters and process hosts;
- ChangeContext planned-effect semantics;
- rebuildable projection builders and monotonic revision checks.

## Source layout

No production source file may exceed the repository's 1000-line limit.

```text
crates/sdable-core/src/control/
  contract.rs
  journal.rs
crates/sdable-core/src/session/
crates/sdable-core/src/change/
crates/sdable-core/src/preview/
crates/sdable-core/src/behavior/

src-tauri/src/control_plane/
  mod.rs
  session.rs
  change.rs
  preview.rs
  behavior.rs
  projection_events.rs

src/control/
  projections.ts
  subscriptions.ts
```

Files may stay in their current domain path when moving them would add no
ownership clarity. The source layout is a destination boundary, not a reason to
perform unrelated mechanical moves.

## Migration order

1. Add the shared typed contract, diagnostic journal, projection invalidation,
   and tests without routing production commands through them.
2. Delete Session/Preview parallel control paths and route their commands
   through SessionController and PreviewController.
3. Make Session Turns and Preview long operations deadline-bound, cancellable,
   and restart-reconciled. Replace capture polling with Preview projection
   invalidation and ordered progress.
4. Route Change commands through ChangeController while retaining Core
   authority and ChangeContext. Move worktree orchestration behind it.
5. Route catalogs, injection, Principle mutation, and accepted write-back
   through BehaviorController.
6. Replace ProjectEntry local domain copies with four controller projections and
   a thin aggregated screen model.
7. Remove compatibility entry points only after static call-site checks and real
   App paths prove no consumer remains.

## Acceptance matrix

Each controller must prove:

- successful command and authoritative projection update;
- typed rejection before mutation;
- execution failure with failed phase and retained cause;
- cancellation with owned resource cleanup;
- App restart with reconciliation and no duplicate owner;
- missed frontend notification repaired by projection query;
- concurrent authority commands resolved by controller ownership and CAS;
- interaction journal correlation from request through terminal result.

Product-path scenarios additionally include:

- Approve & Run creates or reuses exactly one Mainline Session;
- opening the provider Session externally cannot create a second SDable Session authority;
- a JSON tool result is consumed without provider-envelope guessing;
- Preview start/stop and Runtime Host failure project one consistent state;
- an Agent computer session observes and operates the same Preview, blocks Human
  takeover, returns every observation, and captures an exact inspectable PNG only
  after attaching Requirement keys and an Evidence rationale;
- Change lifecycle, Evidence admission, Ready, and Human Accept remain separate;
- Spec/Principle basis changes invalidate SessionContext deterministically.

No architecture phase is complete from unit tests alone. The native App must be
started and exercised for the affected end-to-end paths.
