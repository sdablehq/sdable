# Verification

Date: 2026-11-23

## Contract stage

The first independent contract CR found blockers in base-anchor durability,
landing completion ownership, Change materialization coverage, Accept path
unification, external model-v2 behavior, Project activation ordering, decision
evidence and canonical identity. Implementation remained suspended.

The contract was revised around shared owners rather than individual patches:

- `GovernanceBindingAnchor` is owned by the approved Definition
  materialization Action and stored in its reserved durable result;
- one Change material owner covers creation, fixed projection and recovery;
- one archive-first Accept seam applies Context Map transitions for ordinary and
  prepared integration paths;
- governance-model version 2, not schema namespace, activates Context Map rules;
- map preparation precedes Project config activation;
- Current Spec inventory, decision references, behavior Specs and completeness
  rationale have explicit inputs and failure behavior.

The second review also found receipt persistence and archive-order ambiguity.
Later review rejected a generic result-summary anchor because ordinary Action
updates could erase it. The current revision moves the anchor to one reserved
subobject and requires one Core ActionStore guard to enforce dedicated
introduction, exact preservation and strict decoding across normal writes,
completion, failure, pending commits, restart and recovery.

Final independent contract CR: PASS. The accepted delta has 20 Scenarios and
one coverage row per Scenario. Implementation remains pending.

Verification:

- `openspec validate add-sdable-context-map --strict --json --no-interactive`:
  valid, no issues;
- `git diff --check`: clean.

## Implementation stage

Implemented the Wave 5 governance boundary:

- Core Context Map/landing model, strict parsing, canonical digest, revision
  transition, coverage gaps and path containment;
- Wave 4 v2 sidecar context base and immutable Action-owned governance binding;
- versioned `sdable-schema-v2` assets, map-first Project setup and Host read
  projections;
- Change materialization, fixed projection/recovery sidecar preservation and
  archive-first Accept map transition with exact replay;
- ordinary, prepared and recovery Accept paths share the same validation gate;
- v1/pure/external-without-v2 behavior remains readable without migration.

Focused verification:

- `cargo test -p sdable-core openspec::context::tests --lib`: 6 passed;
- `cargo test -p sdable-core openspec::governance_tests --lib --features test-support`: 4 passed;
- `cargo test -p sdable-core governance_binding_has_one_dedicated_immutable_lifecycle --lib`: 1 passed;
- `cargo test -p sdable-desktop governance_sidecars --lib`: 2 passed;
- `cargo check -p sdable-core`: passed;
- Host `cargo check` through the application build context: passed;
- app and node TypeScript checks: passed;
- `node tooling/build/src/application-build-context.ts run node apps/desktop/scripts/build-app-runtime.ts`: passed;
- `quality/cases/contracts/openspec-bundle.vitest.test.ts`: 8 passed;
- frontend production build: passed;
- OpenSpec strict validation and `git diff --check`: passed.

Final independent implementation CR: PASS after the fixed-projection recovery
sidecar policy was included in the same owner boundary.

Global `cargo fmt --all -- --check` is not treated as a Wave 5 gate: the
checkout has baseline-wide formatting drift outside this Change. The touched
new behavior files were formatted directly and compile/test checks pass.

Untested scope: real packaged-resource loading, macOS Tauri/native IPC
Accept/Recovery, real Provider/Agent long flows, external Node/OpenSpec runtime
combinations, cross-platform path/permission behavior, and long-history replay
performance.
