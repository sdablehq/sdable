## Context

Definition validation writes the requested documents in an owned temporary worktree at the exact prepared commit. OpenSpec permits a Change directory without per-Change metadata and resolves the project schema for such material. The Sdable document writer requires a metadata file to record whether the new documents have Spec deltas and to bind the bytes later projected after confirmation.

## Goals / Non-Goals

- Validate complete Definition documents even when the committed Change directory has no metadata file.
- Preserve the exact commit, existing metadata, strict validation and Human confirmation.
- Leave source and execution worktrees unchanged during validation.

## Decisions

OpenSpec's existing `new change` command scaffolds a missing directory but rejects a directory that already exists. For that existing-directory case, the isolated writer exclusively creates the minimum metadata for the same supported Definition schema if the file is absent. The writer then applies the existing `skip_specs` rules and invokes the same strict validator. It does not synthesize historical creation dates or goals.

Only the normal proposal registration records the resulting bytes. Confirmation continues to use the existing fixed projection; discarded or rejected proposals do not write source or execution files. A metadata I/O failure retains its error source and the existing temporary workspace cleanup still runs.

## Risks / Trade-offs

The native probe sends the saved request through the authenticated Host MCP bridge, reads the durable interaction and Authority receipt independently, and tests rejection and replay. Its Change and Session are isolated fixtures; it does not authorize Human confirmation or exercise a remote Provider or desktop window.
