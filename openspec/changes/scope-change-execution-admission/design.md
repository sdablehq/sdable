## Context

The first Context Map context is `execution-workspace`. The current execution
registry already distinguishes:

- Project-wide stopping/removal/close;
- Change-scoped stop and start counters;
- a Change-keyed cleanup registry.

Change Stop uses `begin_change_stop`, but Delete/Remove cleanup calls
`begin_project_execution_stop`. The latter inserts the Project into
`stopping_projects`, causing `begin_scoped_start` to reject every Change in that
Project.

## Goals / Non-Goals

**Goals:**

- one shared admission decision for Change-scoped stop and cleanup;
- unrelated Changes remain executable while one Change is cleaning;
- Project-wide operations retain project-wide admission;
- both guard and start drain are Change-scoped;
- conflicts preserve exact Project/Change identity;
- no second execution registry or persisted lifecycle state.

**Non-Goals:**

- change cleanup step order or persistence;
- Change cleanup error identity or UI copy;
- Session/Turn convergence;
- Runtime resource stop or Accept sequencing;
- Project close/removal semantics;
- model-v2 activation.

## Decisions

### One execution admission owner

The existing `ExecutionRegistry` remains the only admission owner. It gains or
reuses one Change-scoped stop guard used by:

- Change Stop;
- Delete cleanup;
- Remove cleanup.

The guard records `(projectId, changeId)` in `stopping_changes` and does not
modify `stopping_projects`.

Delete/Remove admission and its start drain SHALL wait only for starts belonging
to the same Change. It SHALL NOT call the Project-wide start wait.

### Project-wide guard remains

`ProjectExecutionStopGuard` remains for operations that own the whole Project:

- Project close;
- Project removal;
- storage maintenance/restore;
- other explicitly Project-wide stop effects.

### Change cleanup integration

`delete_change_result` uses the Change-scoped guard before durably beginning
cleanup. The guard lifetime covers admission and external cleanup effects. The
existing `cleaning_changes` set continues to expose the Change-specific
projection and does not become a Project blocker.

### Errors

Admission conflicts are typed by the shared execution owner and retain the exact
Project/Change identity. This Change does not redefine cleanup persistence or
Project diagnostic presentation; it only ensures admission conflict identity is
not Project-wide.

## Risks / Trade-offs

- Some cleanup steps may need Project-wide quiescence to safely remove shared
  materials. Those steps remain owned by the external effect boundary; the
  Change admission fence itself remains Change-scoped.
- A Project close concurrent with Change cleanup still takes the Project-wide
  fence and follows existing conflict/recovery semantics.

## Migration Plan

No persisted data or schema migration is expected. The registry is process
state and existing Change cleanup records retain their identity.
