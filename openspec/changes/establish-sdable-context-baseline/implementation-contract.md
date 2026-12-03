# Wave 6 Baseline Implementation Contract

Status: frozen after independent contract CR on 2026-11-23.

This contract implements only the Wave 6 program baseline. Product behavior is
owned by Current Specs and `scope-change-execution-admission`.

## Context Map

| Boundary | Owns | Must not own |
| --- | --- | --- |
| Sdable Context baseline | accepted architecture map candidate, context identities, aggregate/invariant ownership and relationships | product behavior, runtime state, source inventory |
| Current Specs | observable product behavior | code organization or inferred context ownership |
| C1/C2 | frozen runtime/governance implementation constraints | per-context product behavior |
| Domain-analysis output | investigation evidence | accepted architecture facts |
| First context Change | proposed product delta and implementation boundary for `execution-workspace` | other contexts or Wave 6-wide completion |

The map is a single Git-versioned file at
`openspec/sdable/context-map.yaml`. It uses governance-model v2 but is inert
until an explicit Project schema activation selects model-v2 governance.

## Baseline Model

The baseline contains the sixteen contexts and relationships recorded in the map.
Each context has one owner, one lifecycle boundary and aggregate/invariant facts
only where state ownership exists. Presentation, diagnostics, managed runtime,
persistence and semantic catalog are explicitly zero-aggregate boundaries.

`specKeys` associate Current capabilities where known. Wave 4/5 active
capabilities remain unresolved coverage gaps until promoted. Decision references
are limited to the frozen C1/C2 construction contracts.

## First Context

Selected context:

```text
execution-workspace
```

Evidence:

- Change Stop already owns a Change-scoped execution fence;
- Delete/Remove cleanup currently acquires a Project-wide stop guard;
- Project-wide stopping blocks all execution starts in the Project;
- the earliest wrong boundary is execution admission and can be corrected
  without changing cleanup data, errors or other contexts.

The first context Change is `scope-change-execution-admission`. Its contract
defines the only production implementation scope allowed next.

## Program Relationship

This baseline Change:

- creates the Context Map candidate;
- creates the first context Change and freezes its boundary;
- does not implement the first context refactor;
- does not activate v2 for Sdable;
- does not claim Wave 6 complete.

Every later context must have its own OpenSpec Change and frozen contract.

## Definition Of Done

- the Context Map passes the existing Core parser/validator;
- every baseline context has a responsibility, owner, lifecycle and explicit
  aggregate policy;
- relationships have valid endpoints and contracts;
- the first context and evidence are explicit;
- the first context Change is separate and has its own product delta;
- repository schema activation and production refactoring remain untouched;
- OpenSpec strict validation and independent contract CR pass;
- verification records unresolved coverage gaps and untested scope.

## Work/Review Protocol

The work context records symptom/trigger, earliest wrong boundary, root cause,
shared owner and proof before implementation. The independent CR classifies
findings as frozen-contract violation, new architecture requirement or
implementation smell. Only the first class blocks this baseline.

Tests and checks must prove the map is parseable and the two Changes are valid.
They must not assert source-tree shape or product behavior not owned here.
