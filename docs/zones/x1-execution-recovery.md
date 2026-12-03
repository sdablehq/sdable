# X1 — Agent Collaboration and Effect Recovery

Status: active authority contract; execution condition slice implemented

## Purpose

Expose lightweight peer awareness for Change Sessions, own execution condition,
and recover Host-owned external effects without inventing an Agent write lock.

## Owns

- bounded peer Session context for the first Human turn of a new Change Session;
- Run, Stop and Stop All execution commands;
- persisted `Active` / `Await Run` condition with CAS-checked Stop and Resume;
- idempotent project-scoped Stop All batch that leaves non-Running Changes
  untouched;
- execution effect preparation, settlement and restart reconciliation;
- Running conditions including `Await Run`;
- cooperative Mainline/Sidecar write guidance;
- Host effect preparation, fencing, settlement and construction receipts.

## Does not own

- conversation/transcript authority (`S1`);
- Git identity/allocation (`M1`), Evidence meaning (`E1`) or Candidate sealing
  (`P1`);
- exclusive Agent write ownership, a cross-Session wait queue, or conflict-free
  execution guarantees derived from prompt text.

## Inputs and outputs

Run consumes an approved Attempt, a clean managed checkout verified from its
persisted binding and Git reality, and an explicit Human Run intent. One operation-scoped,
non-persisted `ChangeContext<RunAction>` carries the immutable request, loaded
authority facts, live environment observations, typed action state, effect
journal and outcome through the Run pipeline. It resolves an established
Mainline for reuse or creates one before starting its turn; the context never
becomes authority and never holds store locks across an external await.
The first Human turn of a new Change Session receives at most eight peer
snapshots containing only Session identity, title, origin, connection/activity
state, latest turn state, event count and last activity time. Transcript,
reasoning and tool payloads are not copied. The prompt asks the Agent to inspect
the shared Workspace, avoid overlapping edits, and wait and re-check when
overlap is likely. This guidance is not authority and does not hard-block an
otherwise eligible peer. Stop All invokes one host-owned execution operation
across the authority Change batch, active Agent turns and Preview Runtimes and
leaves affected Changes
Running in `Await Run`. S1 conversation status, transcript and Change binding
are not rewritten; Archive remains an independent Human action.
Recovered effects settle as success, failure or indeterminate-with-safe-retry.

## Invariants and recovery

- Different Sessions on one Change may run concurrently; Sdable does not claim
  their edits are conflict-free.
- Peer context is bounded, transcript-free and explicitly non-authoritative.
- A stale Host effect holder cannot settle after its epoch/fence expires.
- No session resumes automatically after restart.
- A previously `Active` Running Change is durably converted to `Await Run`
  through an idempotent restart transition, so the Human gets an explicit
  Resume action instead of a stale active-looking execution surface.
- A failed action is not a Candidate mismatch and does not create a lifecycle
  state by itself.
- Stop does not erase receipts or applicable Evidence.
- Non-Sdable edits outside the managed worktree are not blocked or governed.
  Edits inside the managed worktree are Change-owned execution material
  and require explicit Human handling; they are never silently absorbed.

## Projection obligations

Expose peer Session activity, action progress, `Await Run`, terminal errors and
safe retry/resume choices. Show recovery UI only when a Human choice is
genuinely required.

## Required failure tests

Bounded peer context without transcript leakage, concurrent Mainline/Sidecar
admission, stale Host-effect settlement, process crash during effect, duplicate
settlement, Stop/effect race, Stop All with active work, restart with unresolved
effects and explicit resume after restart.
