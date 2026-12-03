## 1. Contract

- [x] 1.1 Record the Change-scoped admission boundary and Project-wide exception.
- [x] 1.2 Record reuse of the existing ExecutionRegistry and non-goals.
- [x] 1.3 Pass independent contract CR.

## 2. Execution Admission Implementation

- [x] 2.1 Add or reuse one Change-scoped stop guard for Stop, Delete and Remove.
- [x] 2.2 Keep ProjectExecutionStopGuard limited to Project-wide operations.
- [x] 2.3 Preserve exact Project/Change conflict identity and projection.
- [x] 2.4 Replace Project-wide start drain with the exact Change's in-flight start drain.
- [x] 2.5 Ensure Change cleanup no longer writes `stopping_projects`.

## 3. Verification

- [x] 3.1 Prove cleanup of one Change leaves another Change executable.
- [x] 3.2 Prove same-Change conflicts still fence that Change.
- [x] 3.3 Prove Project close/removal still uses Project-wide admission.
- [x] 3.4 Run affected Host/Core checks, OpenSpec strict and final independent CR.
