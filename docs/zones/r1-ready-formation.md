# R1 — Ready Formation

Status: active authority contract; Candidate-gated transition slice implemented

## Purpose

Derive Ready from an eligible sealed Candidate. Neither Agent nor Human review
sets Ready directly.

## Owns

- deterministic Ready eligibility and transition receipt;
- Ready binding to one Candidate and Attempt;
- Ready invalidation signal handed to `W1`.

## Does not own

- Candidate sealing (`P1`), visual Human review or Human Accept (`A1`);
- a separate Human Review stage;
- partially satisfied Ready.

## Inputs and outputs

Formation consumes a sealed Candidate, current Attempt and absence of blocking
Core conditions. Success moves the Change to Ready and publishes the bound
Candidate. Failure leaves it Running with an actionable reason.

The native `form_ready` command now verifies an exact sealed Candidate before
calling the R1-owned Running-to-Ready transition and persists that exact
Candidate basis on the Ready Change for A1. It does not create or expose a
Human Review status.

## Invariants and recovery

- Ready implies every Evidence-bearing Requirement is satisfied by applicable
  Evidence on the exact Candidate basis.
- Entering/viewing Ready says Agent-side preparation is complete; it never says
  `Review passed` or records a Human decision.
- Opening Evidence or diff changes no state.
- Repeated formation is idempotent and cannot bind a different Candidate.

## Projection obligations

Ready Detail shows Candidate diff, Requirements, Evidence and limitations, plus
independent `Accept` and `Rework` actions. Human visual review needs no status.

## Required failure tests

Unsealed Candidate, partial Evidence, active blocker, racing successor Candidate,
duplicate formation, restart around transition and attempt to form Ready from a
non-Running Change.
