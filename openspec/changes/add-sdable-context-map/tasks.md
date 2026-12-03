## 1. Contract

- [x] 1.1 Freeze the Context Map/landing model, v2 versioning, exact base anchor, lifecycle and atomic Accept ownership; pass independent contract CR.
- [x] 1.2 Record Scenario coverage and defer any need beyond the frozen Wave 5 contract.

## 2. Shared Governance Model

- [x] 2.1 Implement one Core Context Map model/validator, canonical digest and revision transition.
- [x] 2.2 Extend the Wave 4 Change governance sidecar with a strict v2-only map base; preserve v1/pure/external parsing.
- [x] 2.3 Implement draft/complete landing parsing, behaviorSpecs containment, context evidence, spec-key gaps, decision refs and transition validation without map mutation.

## 3. Versioned Asset And Project Setup

- [x] 3.1 Add immutable `sdable-schema-v2` and governance-model v2 assets while preserving v1.
- [x] 3.2 Integrate v2 Project initialization/upgrade with map preparation before config activation, retry repair and existing Project-config authority.
- [x] 3.3 Expose minimum Host read/validation projections without a second parser or graph.

## 4. Change Governance

- [x] 4.1 Use one Change material owner across managed creation and fixed projection; introduce the governance binding anchor only through its dedicated ActionStore transition in `ActionExecution.result_summary.governanceBinding`, enforce exact preservation across every persisted Action transition including completion/failure/commit/retry/recovery, write the map base/draft landing, and preserve sidecars through recovery.
- [x] 4.2 Validate landing syntax, identity, base freshness, existing-context evidence and prospective result before schema-consuming execution/accept; apply the same rule when an external schema pins governance-model v2.
- [x] 4.3 Preserve v1/pure/external behavior and ordinary Project/Change reading without forced migration.

## 5. Accept Integration

- [x] 5.1 After the existing archive step, use one shared Accept helper to reject Candidate map edits and apply the validated landing from the accepted map plus landing in isolated CommitWorktree material.
- [x] 5.2 Include the accepted map and archived Change in the same Git commit; no source map write before target publication.
- [x] 5.3 Make replay recognize exact applied result or fail stale/conflict; Stop/failure leaves prior map unchanged.

## 6. Verification And Closeout

- [x] 6.1 Prove map/landing parsing and digest, revision changes, stale/conflict/idempotent replay, atomic Git closeout, path containment and v1/pure isolation with the minimum focused evidence.
- [x] 6.2 Run OpenSpec strict, affected Core/Host/quality checks, source-size and diff checks; record untested packaged/native scope.
- [x] 6.3 Pass final independent implementation CR and commit the coherent Wave 5 delivery.
