# A1 — Human Accept, Integration and Closeout

Status: active authority contract; receipted Accept, progress and explicit recovery implemented

## Purpose

Own the only Human acceptance command and settle OpenSpec/Git publication into a
recoverable terminal result.

## Owns

- basis-bound Human Accept decision;
- acceptance preflight and serialized integration plan;
- version-locked OpenSpec archive/promotion invocation and receipts;
- controlled Git integration and cleanup;
- Done/Cancelled terminal receipts and terminal Return-to-Draft request.

## Does not own

- visual review state, Candidate creation (`P1`) or Ready eligibility (`R1`);
- automatic stash/discard of destination changes;
- OpenSpec semantic behavior beyond the official locked CLI.

## Inputs and outputs

Accept consumes the exact Ready revision/Candidate and explicit Human command.
The native `preflight_accept` projection checks the persisted Candidate basis,
bound Attempt/worktree, destination ref and frozen destination head, OpenSpec
capability, the official OpenSpec Change validation result and unresolved
effect receipts without mutating Stage. The native Accept command now persists
a step plan and receipts, archives through the
official JSON CLI, commits the managed branch, optionally commits only the
managed Workspace changes, fast-forwards the checked-out destination and
cleans up the managed worktree. A restart leaves the plan pending; only the
explicit `recover_accept` command may retry its idempotent steps. Running-app
provider and external end-to-end acceptance remain later boundaries.
The integration plan records prepared, applied and settled effects. Success
produces Done; failure remains inspectable in the progress dialog and offers
`Rework` through `W1`.

## Invariants and recovery

- Reading Ready, Evidence or diff never records Human Accept.
- Accept is rejected if its Ready/Candidate basis changed.
- OpenSpec and Git effects are not reported successful until verified against
  their postconditions.
- Dirty destination is disclosed with safe Human-directed recovery; no automatic
  stash, discard or destructive checkout occurs.
- Partial effects are recovered from receipts and never blindly replayed.
- Delete clears unfinished execution into Cancelled; Done rejects deletion.
- Cancelled retains only the plan and offers Remove for permanent removal.

## Projection obligations

Show a vertical progress dialog with completed, active, failed and recoverable
steps. Failure offers the documented recovery choices, including `Rework` to
Running. Terminal views expose `Open` and `Return to Draft` where applicable.

## Required failure tests

Double Accept, stale Ready, destination advanced, dirty/conflicted destination,
unsupported OpenSpec CLI, archive success/Git failure, Git success/settlement
crash, restart at every effect boundary, cleanup failure and repeated recovery.
