# ADR-0001: Prohibit code comments and ratchet the existing baseline

- Status: Amended 2026-12-11 (local scanner retired)
- Date: 2026-11-23
- Supersedes: residual source comments in hand-maintained first-party source

## Context

Code comments in this repository mixed five different responsibilities: restating nearby code, explaining temporary shortcuts, preserving stale implementation history, carrying tool directives, and recording non-obvious engineering decisions. The same textual form made those responsibilities indistinguishable to reviewers and Agents.

A comment has no executable owner. It can remain accepted after the code, tests and OpenSpec change. That allowed narration and shortcuts to outlive the facts they described.

## Decision

Hand-maintained first-party source files omit explanatory comments. License notices and directives interpreted by compilers or tools are preserved.

For first-party generated files, make any change at the generator. Upstream owners control the text of vendored files.

Non-obvious engineering rationale belongs in an ADR. Product behavior belongs in OpenSpec. Rejected conditions, failures and recovery semantics belong in tests and structured errors.

ADR applies to authored, durable architecture decisions. The comment migration did not promote every local comment into a permanent ADR archive. Deleted comments remain recoverable from their introducing commit and Git history, while a later change that establishes a genuinely durable architectural decision records that decision in a new, focused ADR.

The original migration used a local scanner with a shrinking fingerprint baseline.
On 2026-12-11 the final scan reported zero remaining comments in its scope.
The project retired the scanner, baseline and local invocation paths. Code review
now checks new changes for explanatory comments.

## Consequences

- Names, types, tests, OpenSpec and ADRs must state intent without relying on local narration.
- Reviewers compare behavior against OpenSpec and verify failures through executable evidence.
- A comment cannot be used to make an unsafe, fallback or exception path acceptable.
- Comment history is archived by Git, not duplicated into a second documentation authority.
