## 1. Bounded diagnosis and specification

- [x] 1.1 Trace the global request to registered-versus-active Project ownership and verify that the global list and navigation have no UI consumer.
- [x] 1.2 Record the proposed read-scope delta and preserve existing opening, cache, and navigation requirements.

## 2. Remove the obsolete path

- [x] 2.1 Remove the global Session frontend request, state, selection path, IPC, view types, and obsolete fixture entries.
- [x] 2.2 Keep the real project Session projection, first-page loading, cache sharing, and error-source verification.

## 3. Validation and delivery

- [x] 3.1 Add a regression covering unopened Projects and the selected Project's Session display; demonstrate the previous path fails it.
- [x] 3.2 Run OpenSpec strict validation, Scenario coverage checks, relevant browser/contracts, typecheck, native compilation, and frontend build.
- [x] 3.3 Inspect the removed path for residual reachable entries, review the scoped diff, and make one task-only commit.
- [x] 3.4 Record evidence and any native or real Provider acceptance limits without promoting unverified scope to Current.

Validation results and retained failures are recorded in `verification.md`. Checking a run task records execution, not an all-green suite or Human acceptance.
