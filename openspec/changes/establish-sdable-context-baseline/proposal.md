## Why

Sdable now provides versioned schema selection, Context Map and Change landing,
but its own repository still uses the pure OpenSpec default and has no reviewed
architecture baseline. Starting context refactors directly from modules or
observed defects would recreate the feature-shaped authority problem Wave 6 is
intended to remove.

## What Changes

- Establish a reviewed Sdable-owned Context Map baseline at
  `openspec/sdable/context-map.yaml`.
- Record the bounded contexts, aggregate/invariant ownership and relationships
  supported by Current Specs, C1/C2 and the actual production boundaries.
- Use domain-analysis output only as evidence, not as accepted architecture.
- Select `execution-workspace` as the first context for an independent refactor
  Change because Delete currently acquires Project-wide execution admission
  while Change Stop already has a Change-scoped fence.
- Create `scope-change-execution-admission` as the first context Change and
  freeze its boundary before implementation.
- Keep the repository on its current pure OpenSpec default. This Change does not
  activate `sdable-schema-v2`, claim Human Accept, rewrite existing Changes or
  refactor production code.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- None. This is a construction architecture baseline and context-selection
  prerequisite; product behavior remains owned by Current Specs and the first
  context Change.

## Impact

Adds Sdable's own Context Map baseline and the contract for the first bounded
context. No runtime, Project configuration, product UI, storage or Change
lifecycle behavior changes in this Change.
