# Sdable Context Governance Activation Contract

Status: proposed; independent contract CR required before implementation.

This Change applies existing Wave 4/5 behavior to Sdable's own Project. It does
not introduce a second governance resolver, activation state or config writer.

## Ownership

| Boundary | Owns | Must not own |
| --- | --- | --- |
| Project config writer | selecting `sdable-schema-v2` in the active config file | map content, Change landing or existing Change rewrites |
| Context governance | accepted map revision/digest and v2 validation | Project config selection |
| Change authority | future Changes' exact pins, base and landing | activation side effects |
| Construction activation | invoking the Core exact-target seam for this one-time Project effect | a new user-facing activation command or generic Settings behavior |
| Repository Change | the one-time Project activation effect and proof | new product semantics or migrations |

## Bootstrap Sequence

1. This Change is created while the Project default is `spec-driven`.
2. The Change is the final pure/v1 Change and has a normal
   `.sdable-governance.yaml` pin for `spec-driven` source/version/digest. It has
   no governance model, Context base or `.sdable-context.yaml`.
3. Activation validates the existing `openspec/sdable/context-map.yaml`.
4. Activation writes `schema: sdable-schema-v2` to the active Project config
   through `select_project_schema_at_target`. The generic
   `select_project_schema` remains the new-Project bootstrap seam and is not
   used for this existing Project activation.
5. The activation commit contains the config change and does not alter existing
   Change metadata.

The map-first/config-last order is mandatory. A failure before the config write
leaves the current schema selected. A failure after a map creation leaves that
map inert until an explicit retry. No hidden default or fallback is allowed.

## Subsequent Changes

The reviewed activation target is:

```text
schema: package / sdable-schema-v2 / version 2 /
  sha256:186966c7b13774c2606604a43b23fb9577a1ae980a02994dccf2df0636787854
model: sdable-governance-model / version 2 /
  sha256:25fd77dccc1ec97b196b431f9b2f32b3131a30e749751f16ea4a639262aa50b5
context: revision 1 /
  sha256:f4270bf611b6efdce41cbc8e7022258c6b70de202bb3ef4c12d6d303bde5cd65
```

The exact Context base is an activation precondition. It is not a new pin and
is not copied into Project config or the activation Change.

`ProjectGovernanceActivationTarget` is the shared typed precondition. The
existing Project config writer resolves the schema/model, compares the full
identity and Context base before writing, then performs a joint readback of the
schema/model and Context base after the atomic config write. The generic
new-Project bootstrap may still create a mechanical empty map. This
construction-only exact-target activation may not; ordinary Wave5 generic
schema selection retains its existing behavior.

This Change does not add a generic Host or Settings activation command. The
one-time repository transition invokes the Core exact-target seam with the
reviewed target above. `configure_project_openspec_schema` remains the generic
schema selection surface for ordinary Project configuration and is not evidence
for this activation Change.

The controlled construction runner is the ignored Core test
`openspec::governance_tests::activate_sdable_repository_context_governance`. It
uses the same typed target helper as the focused target-path test, so the
reviewed target is not duplicated between runner and test.

After activation, every real Sdable Change must use the normal model-v2 path:

- exact schema/model pin;
- exact accepted Context Map base;
- complete landing at Change admission/Definition as applicable;
- no stale-base auto-merge;
- accepted map advancement only through the existing Accept/closeout seam.

The activation itself does not prove Program Exit 3 or 5. The first subsequent
real model-v2 Change must carry a complete landing, pass validation and close
through the controlled Accept path. That Change is the proof for both Exit 3
and Exit 5. It is not created by this Change.

Existing pure/v1 Changes remain readable with their original native metadata
and no landing requirement. No migration/backfill is authorized.

## Failure and Recovery

| Failure | Required result |
| --- | --- |
| existing map invalid | activation fails; config remains previous selection |
| map missing | activation fails; no empty baseline is created for this existing Project |
| map revision/digest differs from the reviewed baseline | activation fails before config write |
| schema or model missing, malformed or digest-mismatched | activation fails before map/config write |
| map created but config write fails | map is inert; retry revalidates and converges |
| config already v2 with valid map | idempotent success |
| config already v2 with invalid map | activation fails closed; ordinary Project read remains available |
| config bytes committed but readback/revalidation fails | report activation failure; restart classifies by joint config/map/model validation and retries without a second selection |
| old v1/pure Change after activation | readable; no sidecar or landing added |
| future v2 Change missing landing | fails at the existing v2 governance boundary |
| future v2 Change stale base | rejects; no automatic rebase |

Project Registry, Project entry and ordinary read remain available for every
activation failure above. Only schema-consuming governance operations fail
closed.

## Non-Goals

- mutating v1 or context-map bytes except an existing valid v2 map selection;
- adding model/context pin or landing material to this Change;
- changing Current Specs;
- refactoring a bounded context;
- creating the synthetic Program Exit 5 Change;
- changing the runtime/schema asset contents.

## Verification

- repository config selects `sdable-schema-v2`;
- repository Context Map parses, validates and retains its accepted revision and
  digest;
- `select_project_schema_at_target` validates exact schema/model and Context
  base before config and jointly reads both back after config;
- repeated activation is idempotent;
- existing pure/v1 Change metadata is readable and unchanged;
- a temp model-v2 Change receives exact pin/base and a draft landing;
- missing/invalid map and config failure preserve ordinary read availability and
  do not report activation success;
- OpenSpec strict, focused Core tests, Host check and diff check pass.

## CR Stop Rule

Block only a frozen-contract violation, including a hidden config writer,
existing-Change migration, activation without a valid map, or a claim that
Program Exit 5 is complete without a subsequent real model-v2 Change.
