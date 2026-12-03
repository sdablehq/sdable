# P1 — Candidate Projection and Seal

Status: active authority contract; exact-basis seal slice implemented

## Purpose

Fold exact Git material, Requirements and applicable Evidence into one immutable
Candidate without introducing a parallel completion layer.

## Owns

- Candidate identity and exact material/contract basis;
- Requirement applicability and Evidence completeness fold;
- immutable seal and successor Candidate lineage;
- typed seal failure while the Change remains Running.

## Does not own

- generation of Git material (`M1`) or Evidence (`E1`);
- Ready Stage (`R1`) or Human Accept (`A1`);
- a persistent candidate-mismatch UI state.

## Inputs and outputs

Seal consumes an approved contract basis, exact Git material and the Evidence
fold. Success emits an immutable Candidate. Any material/basis change requires a
successor Candidate; the sealed object is never edited in place.

The first implementation persists `CandidateRecord` in a private application
ledger and admits a seal only when every supplied Requirement key has applicable
Evidence for the exact Attempt and candidate basis. It also records a
deterministic fingerprint of the current managed worktree's Git material; Ready
formation requires the same fingerprint, so a later material change cannot
silently reuse the Candidate. Successor lineage remains later P1 work.

## Invariants and recovery

- Every Evidence-bearing Requirement has applicable Evidence on the Candidate
  basis; partial satisfaction is failure, not partial Ready.
- Candidate identity is deterministic for its complete frozen inputs.
- A failed action or mismatched provisional observation remains a Running
  failure and does not become a separate domain object.
- Duplicate sealing of identical inputs returns the same authoritative result.

## Projection obligations

Expose exact diff/material, Requirement fold, limitations and a useful seal
failure reason. Candidate sealing is not presented as a separate product phase.

## Required failure tests

Missing Evidence, inapplicable Evidence, moving Git ref, changed Requirement,
duplicate seal, crash during seal, successor material and attempted mutation of
an existing Candidate.
