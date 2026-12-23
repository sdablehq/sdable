# TraceCell Zones

This is the new construction index. Zone documents are written from the
authority owner and transaction boundary, not copied from the retired product
documentation. The active product and surface basis is indexed from
[`docs/refactor/`](../refactor/README.md).

Frozen cross-Zone rules:

- Mainline and Sidecars receive bounded awareness of peer Sessions on the same
  Change and coordinate shared-workspace edits cooperatively. Agent turns are
  not serialized by a cross-Session write lock or queue.
- Natural-language semantic recall is not part of TraceCell. Discovery uses
  exact identity and Beads-style `show` semantics.
- `openspec/specs` on the selected destination ref is the product Current
  semantic source. There is no separate `Establish Current` layer.
- OpenSpec archive/merge semantics are delegated to the version-locked
  official CLI. sdable owns only scheduling, receipts, and Git publication.
- Semantic/runtime Zones may be documented and tested before the product surface,
  but product-surface construction requires explicit confirmation of the Figma
  prototype described in the [construction plan](../refactor/construction-plan.md).

Authority Zones:

1. [`Z00`](z00-project-registry-bootstrap.md) — Project registry and bootstrap.
2. [`K0`](k0-root-authority.md) — Root authority, commands, CAS and fencing.
3. [`C1`](c1-definition-requirement.md) — Definition, OpenSpec and Requirement contract.
4. [`M1`](m1-git-material.md) — Git material identity and managed checkout.
5. [`S1`](s1-agent-session.md) — Agent connection, session and transcript authority.
6. [`X1`](x1-execution-recovery.md) — Agent collaboration, execution condition and effect recovery.
7. [`E1`](e1-evidence-ledger.md) — Evidence ledger and garbage collection.
8. [`P1`](p1-candidate-seal.md) — Candidate projection and immutable seal.
9. [`R1`](r1-ready-formation.md) — Ready formation.
10. [`W1`](w1-withdrawal-rework.md) — Ready withdrawal and Rework.
11. [`A1`](a1-accept-integration.md) — Human Accept, OpenSpec archive, integration and closeout.

These are authority and transaction boundaries, not UI modules. Query models,
native-host integration, product surfaces and packaging are non-authoritative
construction packages documented in the internal `docs/construction/` records,
which are not part of the public source tree.

## Cross-Zone command rule

- A command has exactly one owning Zone even when its transaction calls other
  Zones or schedules external effects.
- Cross-Zone work uses identity-bound inputs and durable receipts; it does not
  infer success from a process exit, a UI transition or an Agent statement.
- A projection may join facts from multiple Zones but cannot create, repair or
  advance authoritative state.
- External effects are prepared, fenced, settled and recovered by their owning
  Zone. Retry must be idempotent or explicitly produce a successor Attempt.
- Only `A1` consumes Human Accept. Opening Ready, reading Evidence or visually
  reviewing a diff is not an acceptance command.

The ordered segment contract, prerequisites and first coherent-version
reconciliation are defined in
[`construction-plan.md`](../refactor/construction-plan.md).
