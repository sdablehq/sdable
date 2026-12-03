# Change-Scoped Execution Admission Contract

Status: frozen after independent contract CR on 2026-11-23.

## Context Boundary

| Boundary | Owns | Must not own |
| --- | --- | --- |
| Execution workspace | execution admission, Change/Project scopes, start counters and admission conflicts | Change cleanup plan, Session/Turn, Runtime resources |
| Change lifecycle | cleanup request/progress and its Change identity | project-wide stopping state |
| Project lifecycle | Project close/removal/maintenance admission | per-Change cleanup state |
| Host Change adapter | invokes Change-scoped admission and projects result | a second registry or Project blocker |

## Freeze-Time Evidence

The observations in this section describe the pre-change state at contract
freeze. Implementation and verification evidence supersedes them after the
guard migration.

- `ExecutionRegistry` already has `stopping_projects`, `stopping_changes`,
  `starting_changes` and `cleaning_changes`.
- `begin_change_stop` fences one Change.
- Change Stop uses the Change-scoped guard.
- `delete_change_result` currently calls `begin_project_execution_stop`.
- `ProjectExecutionStopGuard` inserts into `stopping_projects`, and
  `begin_scoped_start` rejects all starts for that Project.
- `delete_change_result` also waits on Project-wide execution starts.

## Target Model

One Change-scoped stop guard owns admission for:

- Change Stop;
- Delete cleanup;
- Remove cleanup.

Its identity is `(ProjectId, ChangeId)`. It records the exact Change in
`stopping_changes`, rejects overlapping stop/start for that Change, and leaves
other Change admissions untouched.

Delete/Remove start drain uses the same identity and waits only for starts of
that Change. It never waits on the Project-wide start count.

An accepted Change cleanup remains a same-Change start blocker until cleanup
settles. This registry fact must never be consulted as a Project start blocker.
The cleanup-owner admission may resume an already accepted cleanup while the
ordinary Change Stop/Accept admission continues to reject that same Change.
Concurrent cleanup owners remain mutually exclusive.

`ProjectExecutionStopGuard` remains the owner for:

- Project close;
- Project removal;
- storage maintenance/restore;
- any operation whose supported behavior requires Project-wide quiescence.

The existing `cleaning_changes` registry remains a Change projection. It must
not be consulted as a Project start blocker.

Admission conflict errors are produced by the shared execution owner and retain
the exact Project and Change identity in their structured context. Host callers
may add their operation scope but cannot replace the Change identity with a
generic Project error.

## Lifecycle

1. Change Stop/Delete/Remove validates the exact Project and Change.
2. It acquires the Change-scoped stop guard.
3. The guard fences new starts for that Change only.
4. The operation-owned worker retains the guard while existing Change work is
   stopped/reconciled by its owners.
5. Cleanup or stop settles and drops the guard.
6. Other Change starts remain admitted throughout unless a separate
   Project-wide operation owns the Project.

## Failure Semantics

| Failure | Required result |
| --- | --- |
| same Change already stopping | reject with Change-scoped conflict |
| another Change starts during cleanup | admit normally |
| another Change is starting when cleanup begins | cleanup waits only for its own Change and does not drain the other start |
| Project close/removal starts | use Project-wide guard and reject all starts |
| Change cleanup starts during Project close | reject Change-scoped admission; preserve Project operation |
| guard release after failure | release only the exact Change fence |

## Legal Seams

- shared Host `ExecutionRegistry` for admission;
- Change-scoped guard for Stop/Delete/Remove;
- Project-wide guard for Project close/removal/maintenance;
- Change lifecycle command adapter for selecting the correct guard.

## Prohibited Tracks

- Change cleanup inserting `stopping_projects`;
- Change cleanup waiting on Project-wide `starting_projects`;
- a second execution registry;
- UI-only error suppression;
- Project projection masking a still-active Project-wide stop;
- changing cleanup steps or persistence in this Change;
- Session/Turn, Runtime or Accept refactors.

## Verification Shape

Minimum proof:

- one Change cleaning while another Change starts;
- same-Change admission conflict with exact Project/Change identity;
- Project-wide close/removal still blocks unrelated starts.

Do not assert private collection shape beyond the public admission behavior.

## Work/Review Protocol

The implementation work context records symptom/trigger, earliest wrong
boundary, root cause, shared owner and proof before each change. Independent CR
classifies findings as frozen-contract violation, new architecture requirement
or implementation smell. Only the first blocks this Change.

## Definition Of Done

- Stop/Delete/Remove use one Change-scoped admission owner;
- Change cleanup no longer blocks unrelated Changes;
- Project-wide operations retain Project-wide admission;
- exact Change conflicts remain recoverable;
- no second registry or persisted state is introduced;
- focused tests and independent CR pass;
- no other Wave 6 context is refactored.
