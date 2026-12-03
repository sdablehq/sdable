# ADR-0001: Prohibit code comments and ratchet the existing baseline

- Status: Accepted
- Date: 2026-11-23
- Supersedes: residual source comments in hand-maintained first-party source

## Context

Code comments in this repository mixed five different responsibilities: restating nearby code, explaining temporary shortcuts, preserving stale implementation history, carrying tool directives, and recording non-obvious engineering decisions. The same textual form made those responsibilities indistinguishable to reviewers and Agents.

A comment has no executable owner. It can remain accepted after the code, tests and OpenSpec change. That allowed narration and shortcuts to outlive the facts they described.

## Decision

Hand-maintained first-party source files do not carry comments. The policy covers tracked Rust, TypeScript, JavaScript, SCSS, CSS, SQL, Python and shell source under application, Core, package, preview, quality, script and build-tool directories.

Generated files are included. Their generators must emit comment-free output, and a generated comment is fixed at the generator rather than by hand-editing the product. `third-party/tilt/dist/` remains excluded because an upstream owner controls its text.

Non-obvious engineering rationale belongs in an ADR. Product behavior belongs in OpenSpec. Rejected conditions, failures and recovery semantics belong in tests and structured errors.

ADR applies to authored, durable architecture decisions. The comment migration did not promote every local comment into a permanent ADR archive. Deleted comments remain recoverable from their introducing commit and Git history, while a later change that establishes a genuinely durable architectural decision records that decision in a new, focused ADR.

`quality/comment-policy.ts` is the only scanner and baseline owner. `quality/comment-baseline.json` stores exact normalized-comment fingerprints. `pnpm lint:comments` rejects unseen fingerprints, while `node quality/comment-policy.ts --update-baseline` accepts only fingerprints already present in the previous baseline. The baseline therefore can shrink but cannot grow. `--init-baseline` exists only for an intentional first migration and is not part of the normal update path.

The initial migration left one allowance because a comment was introduced by a pre-existing uncommitted file change. That allowance may disappear when its owner updates the baseline; it must not be used for a new comment.

## Consequences

- Names, types, tests, OpenSpec and ADRs must state intent without relying on local narration.
- Reviewers compare behavior against OpenSpec and verify failures through executable evidence.
- A comment cannot be used to make an unsafe, fallback or exception path acceptable.
- Removing the final baseline allowance changes the lint from a ratchet to a strict no-comment rule without another configuration switch.
- Comment history is archived by Git, not duplicated into a second documentation authority.
