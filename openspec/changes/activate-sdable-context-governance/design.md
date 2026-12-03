## Context

Wave 4 owns exact Project schema selection and immutable Change pins. Wave 5
owns the accepted Context Map and model-v2 landing. Wave 6 owns the reviewed
Sdable Context Map baseline and deferred context work. The current repository
has a valid baseline map at revision 1 but still selects `spec-driven`.

The activation is deliberately narrow: it changes which future Changes the
Project selects, not the accepted architecture content or existing Change
material.

## Goals / Non-Goals

**Goals:**

- select `sdable-schema-v2` through the existing Project config owner;
- preserve the accepted Context Map bytes and revision;
- prove that config activation happens after map validation;
- preserve v1 and pure Changes without migration;
- leave ordinary Project entry and reads available on failure.

**Non-Goals:**

- adding a Context landing to this Change;
- creating an example model-v2 Change;
- rewriting existing Changes or adding sidecars to them;
- refactoring another context;
- changing UI, runtime, storage or Current product behavior.

## Decisions

### Bootstrap boundary

This Change is created under `spec-driven` before activation and remains
governed by that native schema name. It is the final pinned pure/v1 Change. The
activation effect commit changes the Project default to `sdable-schema-v2` and
the accepted Context Map becomes active in the same Git commit.

No sample Change is created. A later real model-v2 Change must prove Program
Exit 3 and Program Exit 5 together through complete landing, validation and
controlled closeout.

### Activation order

Reuse `select_project_schema_at_target` for this existing Project:

1. resolve and validate `sdable-schema-v2` and its governance model through the
   managed OpenSpec gateway;
2. validate the existing Context Map, or create the mechanical revision-1
   baseline only for a new Project initialization. Sdable's existing Project
   activation requires the reviewed revision/digest and never creates an empty
   fallback;
3. atomically write the native Project default schema;
4. read back schema and map together.

If map preparation or validation fails, config remains unchanged. If config
write fails, the map remains inert. Retrying the same operation first validates
the existing map and then completes config activation. No partial selection is
reported as success.

### Existing Changes

Existing `.openspec.yaml` schema names and material are not edited. Pure/v1
Changes remain readable without a Context base or landing. The new Project
default applies only to future Changes.

## Risks

- The activation can be mistaken for migration of existing Changes. The contract
  and verification explicitly forbid that.
- A future Change can still omit landing if the existing v2 validation boundary
  regresses. A separate real model-v2 Change must prove that admission fails
  closed and then pass with a complete landing.
- The existing Context Map baseline is accepted as architecture material by this
  activation; its content is not re-inferred from source.

## Migration Plan

Activate this Project only. Do not migrate other Projects or any existing
Change. Keep v1 assets and sidecars available for replay.
