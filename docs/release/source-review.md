# Public source review

The initial public repository should receive a reviewed source snapshot, not this
working repository's full history. No history rewrite or public push is authorized
by this checklist.

Current-tree cleanup removes the unreferenced `docs/clean-baseline/` disposal records
and `docs/research/orchestrator-probe-2026-09-04/` machine/customer experiment reports.
They contained internal local-environment and external-project details. Their old
history is outside the proposed initial public snapshot. Current Specs, active
behavior deltas, product principles and necessary build/contribution material remain.

Remaining review targets before exporting the source:

- Agent brand mark source/brand-use conditions in `THIRD_PARTY_NOTICES.md`, the
  vendor terms review in `docs/release/agent-brand-use-review.md`, and the scope of
  Sdable's own name and logo in `TRADEMARK.md`.
- Generated runtime caches, private keys, transcripts, captures and application data
  are never inputs to the public source export, even if ignored by Git.

Before publication, inspect the exact exported tree and its archives for credential
patterns, personal paths, customer identifiers and symlink targets. Report only type
and file location; do not copy matched secrets into an audit log. Review commit
metadata separately if any existing commits are intentionally published.

This review does not certify the historical repository or every generated artifact.

The earlier release-line tracked-file scan checked private-key headers, common provider-token
prefixes and personal-home paths (files up to 3 MB). It found no credential-pattern
matches. The original two internal documents now have public replacements:
`docs/trials/fullscreen-trial-summary.md` retains historical observations and proof limits;
`docs/refactor/managed-change-loop-boundaries.md` retains responsibility and acceptance
boundaries. Their active verification/design references point to these replacements.
Personal paths, runtime identities, raw prompts and chronological output were removed
from the replacements. The old records remain private history, outside the proposed
public snapshot. `apps/desktop/host/src/agents/tests.rs` retains a synthetic home-path fixture.
This bounded pattern scan is not a full secret audit or historical scan.

This replacement review covers those two documents and their references only. New
material introduced by later integration commits requires a fresh exact-export review;
the earlier bounded scan is not a current whole-tree certification.
