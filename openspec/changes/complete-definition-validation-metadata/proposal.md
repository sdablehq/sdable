## Why

A Definition revision cannot register if its exact material commit contains the Change directory but omits the OpenSpec metadata file. The isolated writer skips directory creation and then fails before strict validation.

## What Changes

- Complete missing OpenSpec metadata in the isolated Definition validation worktree for an existing Change directory.
- Preserve existing metadata and real failures; retain the existing strict validation, registration and Human confirmation boundaries.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `change-definition`: Validate complete Definition documents from exact material that lacks per-Change metadata.

## Impact

Definition material validation in the Desktop Host and the tests for revision registration. Source and execution worktrees are not repaired during validation.
