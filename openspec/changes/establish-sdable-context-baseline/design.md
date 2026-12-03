## Context

Wave 5 introduced a Project-owned Context Map and a strict Change landing. Wave
6 requires Sdable itself to become the first reference workload, but activating
v2 governance is a separate product operation and cannot be inferred from an
engineering commit.

The domain-analysis tool identified five high-level domains:

- Project Lifecycle;
- Change Delivery;
- Agent Collaboration;
- Service and Preview Runtime;
- Governance and Verification.

Those domains are evidence, not bounded-context boundaries. The baseline splits
where aggregate ownership, lifecycle and failure recovery differ.

## Decisions

### Baseline contexts

The Context Map contains sixteen bounded contexts:

1. `project-lifecycle`
2. `change-lifecycle`
3. `definition-delivery`
4. `execution-workspace`
5. `agent-collaboration`
6. `service-preview-runtime`
7. `evidence-acceptance`
8. `governance-context`
9. `release-verification`
10. `application-platform`
11. `guide-management`
12. `diagnostics`
13. `product-presentation`
14. `managed-runtime-delivery`
15. `persistence-platform`
16. `semantic-catalog`

`product-presentation`, `diagnostics`, `managed-runtime-delivery`,
`persistence-platform` and `semantic-catalog` own no aggregate. They are
read-only, delivery or infrastructure boundaries over committed domain facts.

### First context

`execution-workspace` is selected first because:

- Change Stop already has a Change-scoped execution fence;
- Delete/Remove cleanup currently acquires `ProjectExecutionStopGuard`, which
  sets the entire Project's stopping state;
- this turns one Change cleanup into a Project-wide admission blocker before any
  error projection is involved;
- the earliest controllable wrong boundary is therefore execution admission,
  not cleanup display or Project projection;
- the context can be corrected without redesigning Session/Turn, cleanup steps,
  Accept or storage.

The first context Change is `scope-change-execution-admission`. It adds product
behavior through its own delta. The current baseline Change does not implement
that behavior. Cleanup error identity remains a later `change-lifecycle`
follow-up.

### Repository activation

The baseline file is reviewed architecture material. The repository remains on
the pure `spec-driven` Project default until a later explicit self-governance
operation selects model-v2 governance. No code, test or engineering commit
implies that operation or Human Accept.

### Baseline ownership

- Current Specs remain product behavior authority.
- C1/C2 remain frozen implementation/framework contracts.
- Domain-analysis output is supporting evidence and is not committed as an
  authority.
- `openspec/sdable/context-map.yaml` is the only proposed architecture baseline;
  it does not replace any Current Spec.

## Risks / Trade-offs

- The initial Context Map remains higher-level than each selected context
  contract. A context is refined when it is refactored.
- Wave 4/5 capabilities are active deltas, not Current, so their `specKeys`
  remain explicit coverage gaps until those Changes are promoted.
- `product-presentation` spans many capabilities but owns no persisted state.
  Configuration, application lifecycle, release verification, guides and
  diagnostics have separate owners.

## Migration Plan

1. Commit the reviewed baseline and first context contract.
2. Run independent contract CR.
3. After PASS, keep the first context Change separate and implement only that
   context in a new work-review cycle.
4. Do not activate model-v2 governance for Sdable in this Change.
