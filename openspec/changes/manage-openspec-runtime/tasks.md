## 1. Runtime contract

- [x] 1.1 Define the explicit managed runtime descriptor, typed command operations, isolated environment and transport/error contract; verify against current staged OpenSpec identity.
- [x] 1.2 Implement the single Core command gateway over the existing `CommandExecutor`; verify explicit executable construction, timeout, isolation and no PATH fallback.
- [x] 1.3 Migrate root inspection, Change creation/instructions, `show`, strict validation and archive to the gateway; verify all existing callers use the shared entry.
- [x] 1.4 Remove first-party feature-local process construction while retaining the Current Agent-facing project tool snapshot; verify no reachable first-party direct `openspec` execution remains outside packaging/test tooling.
- [x] 1.5 Bind manifest identity and reported command roots to the exact selected runtime/worktree.

## 2. Verification

- [x] 2.1 Verify a user global OpenSpec binary outside the explicit runtime, custom profile, malformed config and PATH shim cannot influence gateway selection; verify unavailable managed runtime fails closed.
- [x] 2.2 Run targeted Core/Host tests, OpenSpec strict for this Change and source-size/diff checks; record manifest-bound runtime identity and leave external download unverified.
