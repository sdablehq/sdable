# W1 — Ready Withdrawal and Rework

Status: active authority contract; Ready Rework and terminal successor slice implemented

## Purpose

Safely leave Ready when its basis is invalidated or the Human requests Rework,
while preserving lineage and recoverable facts.

## Owns

- Ready invalidation and withdrawal receipts;
- Human Rework command from Ready or failed Accept progress;
- successor Attempt/Draft lineage as required by the active product flow;
- transition back to Running for failed-Accept Rework.

## Does not own

- original Draft approval (`C1`), Candidate sealing (`P1`) or integration (`A1`);
- deletion of historical Candidate, Evidence or receipts.

## Inputs and outputs

Automatic withdrawal consumes a typed basis invalidation. Human Rework consumes
the bound Ready/Accept context and intent. Output is an explicit successor or
Running recovery path; no Candidate is silently rewritten.

## Invariants and recovery

- A withdrawn Candidate remains historical and immutable.
- Still-applicable Evidence may be referenced by a successor; applicability is
  recalculated, never assumed.
- Racing Accept and Rework resolve through CAS so only one path commits.
- Failed-Accept `Rework` returns the Change to Running as decided by the product
  contract; ordinary terminal `Return to Draft` is a separate successor action.

The authority `return_terminal_to_draft` command now creates a fresh Draft with
the predecessor identity and copied semantic basis, while leaving the Done or
Cancelled record unchanged. The native command and Project Detail action use
revision-checked, idempotent admission.

## Projection obligations

Explain why Ready was left, what is preserved and which action resumes work.
Do not invent a Human Review state or require a review-complete acknowledgement.

## Required failure tests

Concurrent Accept/Rework, duplicate Rework, basis invalidation during dialog,
restart during withdrawal, missing predecessor and Evidence applicability across
the successor boundary.
