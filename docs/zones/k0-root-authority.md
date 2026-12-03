# K0 — Root Authority, CAS and Fencing

Status: active authority contract

## Purpose

Provide the smallest authoritative kernel for identity, command admission,
stage transitions, concurrency control and durable effect receipts.

## Owns

- Change and Attempt identity within a Project;
- Stage and condition vocabulary;
- command identity, idempotency and optimistic concurrency;
- CapabilityEpoch, fence tokens and the project-scoped Host effect lease primitive;
- transaction/effect receipts and restart reconciliation entry points.

## Does not own

- OpenSpec meaning (`C1`), Git material (`M1`) or Agent transcripts (`S1`);
- execution policy (`X1`), Evidence (`E1`) or acceptance (`A1`);
- joined read models or UI transitions.

## Inputs and outputs

Every mutating command carries Project, aggregate, expected revision and command
identity. Admission either commits one authoritative result, returns the prior
idempotent result, or rejects with a typed conflict. External work is represented
by prepared and settled receipts rather than an optimistic stage update.

## Invariants and recovery

- A command is applied at most once for one identity and payload.
- Reusing an identity with a different payload is rejected.
- Stage changes can only be requested by their owning Zone transition.
- An expired epoch or fence can never settle a Host effect.
- Restart scans unresolved receipts and delegates reconciliation to the owning
  Zone; it never assumes a side effect succeeded.

## Projection obligations

Expose stable revisions, conflicts, recoverable operations and conditions. Do
not expose fence internals as ordinary user tasks unless recovery requires a
Human choice.

## Required failure tests

Duplicate command, payload mismatch, stale revision, racing stage transition,
stale Host effect lease holder, restart between prepare and settle, and repeated
recovery with identical final facts.
