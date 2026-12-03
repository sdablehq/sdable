## Why

Wave 4 and Wave 5 provide versioned Project schema selection, accepted Context
Map authority and model-v2 Change landing. Wave 6 established a reviewed
Context Map baseline and a first context refactor, but Sdable's own Project
still uses the pure OpenSpec default. As a result, Program Exit items 3 and 5
cannot be proven: Sdable has not activated model-v2 governance and no subsequent
Change consumes the landing path.

## What Changes

- Explicitly activate the existing `sdable-schema-v2` Project selection for
  Sdable's own Project.
- Treat the reviewed `openspec/sdable/context-map.yaml` revision as accepted
  Project architecture when it is committed together with the activation.
- Keep this Change itself on its original pure `spec-driven` schema. It is the
  last pure Change and carries a normal exact pure schema pin, but no model,
  Context base or landing.
- Preserve all existing pure/v1 Changes and their native schema metadata
  unchanged. No Change migration, backfill or reinterpretation is permitted.
- Use the existing map-first Project schema selection owner. Do not add a second
  config writer, schema resolver, map store or activation state.
- Make subsequent Changes responsible for carrying exact model-v2 schema/model
  pins, a Context Map base and an explicit landing.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- None. The activation uses behavior already defined by
  `sdable-governance-package` and `sdable-context-governance`. This Change
  records a Project activation effect, not a new product behavior surface.

## Impact

Changes only Sdable's Project OpenSpec config and activation construction
evidence. Existing Changes, product runtime behavior, context code organization,
and Current Specs remain unchanged. A later real model-v2 Change is still
required to exercise complete landing, validation and controlled closeout,
proving Program Exit 3 and Program Exit 5 together.

Reused behavior:

- `sdable-governance-package`: `Versioned governance package has exact identity`
  and `Change fixes exact governance identity`.
- `project-management`: `Project OpenSpec governance selection is explicit` and
  `Project schema default uses one config writer`.
- `sdable-context-governance`: `Context Map identity is canonical and
  revisioned`, `v2 Project selection initializes architecture governance
  mechanically`, and `Context governance preserves existing authority
  boundaries`.
