# E1 — Evidence Ledger and Garbage Collection

Status: active authority contract; exact-basis ledger slice implemented

## Purpose

Admit durable observations for exact Requirements and construction material
without turning Evidence into Human acceptance.

## Owns

- typed text, code/terminal and image Evidence records;
- content-addressed payload storage and integrity;
- binding to Requirement, Candidate basis, actor/session and construction;
- atomic batch admission, retention and garbage collection;
- applicability queries consumed by Candidate/Ready folds.

## Does not own

- Requirement definition (`C1`), Candidate identity (`P1`) or Human Accept (`A1`);
- a user-facing `stale Evidence` state;
- generic attachments unrelated to a Requirement observation.

## Inputs and outputs

The first implementation persists the typed payload and its SHA-256 content
hash in a private application ledger; external blob storage is not claimed yet.
Single and batch submission consume exact Requirements and bases plus typed
payload metadata. Batch admission is all-or-nothing and retries the same
command identity without duplicating records.
Admission returns immutable Evidence identities. Applicability returns presence
or absence for the queried basis; an old record remains historical Evidence but
does not satisfy a changed basis.

The native submission boundary also verifies an optional observer session belongs
to the registered Project and either the submitted Change or the Project scope;
an empty Candidate basis is rejected before persistence.

## Invariants and recovery

- Payload hash and metadata binding are verified before admission.
- A batch is all-or-nothing; duplicate identical submission is idempotent.
- Evidence-bearing Requirements require applicable Evidence before Ready.
- The Human Accept decision row is special UI, not Evidence.
- GC cannot remove payloads referenced by retained lineage or receipts.

## Projection obligations

Ready and terminal Change detail consumes the exact Candidate basis and renders
each selected Requirement as an inline row. The first product slice exposes
only the user-relevant result: applicable Evidence is present (with a bounded
summary) or absent. It does not expose a `stale Evidence` state, Human Review
state or a generic attachment surface; diagnostic detail remains in the ledger
and future detail dialogs.

## Required failure tests

Missing payload, hash mismatch, duplicate batch, mixed-validity batch, changed
basis, deleted blob, concurrent GC/read, retention across successor Candidate
and no Evidence requirement incorrectly treated as Evidence-bearing.
