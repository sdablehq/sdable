## Why

Change Stop already has a Change-scoped execution guard, but Delete/Remove
cleanup acquires a Project execution stop guard. That guard places the whole
Project in a stopping state and rejects every execution start, so cleanup of one
Change can block unrelated Changes before any cleanup error is projected.

## What Changes

- Use Change-scoped execution admission for Change Stop, Delete and Remove.
- Keep Project-wide execution admission only for Project close, removal and
  maintenance operations that genuinely own the whole Project.
- Preserve Change ID in the admission identity and reject conflicts only for the
  same Change.
- Reuse the existing `stopping_changes`, Change start guards and cleanup
  registry; do not add a second execution registry.

## Capabilities

### Modified Capabilities

- `managed-execution`: Change stop and cleanup admission is scoped to the exact
  Change and does not stop unrelated execution in the Project.

## Impact

Expected implementation is limited to the `execution-workspace` context: Host
execution registry/guards and Change cleanup admission. Cleanup record/error
identity, Session/Turn, Runtime resources, Definition and Accept remain owned by
their existing contexts and are not refactored here.
