# Finish project preparation independently of workspace reads

## Why

The previous active delta avoided a deadlock by making the restored Change or Session route wait for Board reads. That still couples project opening to projections without consumers.

## What Changes

Gate project opening on Host preparation and required setup; then mount the desired workspace route. Board, Rail, and direct targets own their respective data loading and failures. This supersedes the proposed wait-for-Board workaround while retaining preparation, retry, and project identity rules.

## Capabilities

### Modified Capabilities

- `project-management`: project preparation and workspace route restoration.

## Impact

Aligned with [scope-domain-projections](../scope-domain-projections/proposal.md). Current is unchanged.
