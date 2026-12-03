## Why

Sdable currently discovers Node and invokes the bundled OpenSpec package through several adapters, while the project-visible tool snapshot and direct process construction are separate concerns. Global PATH, user OpenSpec configuration, profile and caches can still influence execution, and a future runtime upgrade would otherwise require changing every caller.

## What Changes

- Define one Sdable-managed OpenSpec runtime identity selected explicitly by the application, never by a global `openspec` executable.
- Isolate OpenSpec global configuration, data, caches and profile state from the user's machine while project `openspec/` remains the semantic authority.
- Introduce one typed command gateway for root inspection, Change creation, validation, JSON reads and archive.
- Migrate Sdable first-party Core command call sites through that gateway; Host readiness and the managed tool snapshot consume the same manifest identity. The Agent project-local snapshot remains a separate Agent-facing execution path and is not claimed as gateway-migrated in this prerequisite slice.
- Preserve the currently staged OpenSpec version until the runtime upgrade is separately accepted; the interface and manifest identify the exact executable, Node basis and isolation policy.
- Do not add a system-runtime fallback or a second semantic authority.

## Capabilities

### New Capabilities

- `managed-openspec-runtime`: explicit runtime selection, environment isolation, command ownership and failure semantics for Sdable's OpenSpec integration.

### Modified Capabilities

- None.

## Impact

Affected code spans `crates/sdable-core/src/openspec`, Host readiness and the managed tool snapshot, plus staging/quality consumers of the same manifest identity. Native Host/Agent adverse-state verification remains separate. The Agent project-local snapshot keeps its existing execution entry but uses the verified nested runtime identity. Existing OpenSpec project artifacts, project data schemas and the current CLI version remain unchanged.
