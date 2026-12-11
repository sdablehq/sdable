---
name: delete-comment
description: Audit repository code comments, preserve durable decisions in ADRs, delete unsupported narration, file implementation issues, and shrink the comment ratchet. Use when asked to remove comments or repeat the comment audit.
---

# Delete Comment

Use the repository's single comment scanner at `quality/comment-policy.ts`. Do not create a parallel parser or baseline.

## Workflow

1. Consult the applicable Sdable Principles and `CONTRIBUTING.md`, then inspect `git status` and record pre-existing modified files. Never fold another owner's changes into this task's commit.
2. Run `node quality/comment-policy.ts --write-audit`. Read `.runtime/comment-audit/comments.json` and classify every comment as `restatement`, `excuse`, `obsolete`, or `decision`.
3. Review high-risk matches manually. Words such as `legacy`, `temporary`, and `fallback` usually describe governed state in this repository and are not evidence of an excuse.
4. For each confirmed excuse, identify the concrete shortcut and root cause. File one grouped GitHub issue per root cause when the user has authorized external issue creation. Do not file an issue for a deliberate failure or recovery boundary.
5. Run `node quality/comment-policy.ts --write-decisions`, then review the generated `docs/adr/ADR-*-code-decisions.md` records. Product behavior remains owned by OpenSpec; ADRs preserve engineering rationale only.
6. Run `node quality/comment-policy.ts --remove`. The command removes comments present in `HEAD`, leaves comments introduced by pre-existing dirty changes untouched, and does not remove vendored files.
7. Run `node quality/comment-policy.ts --update-baseline`. This only accepts a subset of the previous fingerprints. Never hand-add an allowance.
8. Run the focused comment-policy tests, `pnpm lint:comments`, the affected typecheck/build check, and `git diff --check`.
9. Inspect staged changes and commit only this task's files. Existing dirty files must remain unstaged unless their change can be separated safely.

## Deletion Rules

- Delete restatement, obsolete and excuse comments.
- Preserve decision rationale in ADRs before deleting it from code.
- Never weaken tests, assertions, error handling or runtime checks to make comment removal pass.
- Generated files are inside this scanner; fix their producer rather than hand-editing output. `third-party/tilt/dist/` remains outside the scanner.
- If a comment cannot be classified without a wider product decision, stop that batch and report the exact source location instead of guessing.

## Validation

The completed state has no unexplained scanner output, no new baseline entries, and a passing `pnpm lint:comments`. Report the actual comment count, removed-line estimate, deferred dirty-file comments, ADR files, and issue links.
