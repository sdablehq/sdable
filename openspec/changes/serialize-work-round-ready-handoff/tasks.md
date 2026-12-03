## 1. Ready admission and handoff

- [x] 1.1 Preserve pre-admission preparation; admit one immutable Ready per worker Session.
- [x] 1.2 Connect actual Turn settlement and release to WorkRound; start one reviewer and handle its late failure.
- [x] 1.3 Project role activity from the actual bound Turn.

## 2. Verification

- [x] 2.1 Verify single admission, retries, different keys and preflight continue.
- [x] 2.2 Verify release ordering, failure, duplicate notification, pause and resume.
- [x] 2.3 Run affected tests, OpenSpec validation and Scenario coverage; record the real Agent boundary.
- [ ] 2.4 Observe the complete handoff through a real worker and reviewer Provider.

## 3. Current-fact reconciliation refinement

- [x] 3.1 Consolidate scoped Ready qualification and current/predecessor round reads.
- [x] 3.2 Route Play, release and recovery observation through one Coordinator decision.
- [x] 3.3 Verify normal handoff, duplicate wakeups, pause, failure and restart; record live Agent limits.
- [x] 3.4 Validate OpenSpec, coverage, changed sources and commit the isolated change.

Current verification boundary: the current-fact refinement is implemented and scoped verification is recorded in coverage.md: Core 79 passed; Host selection 36 passed with two unchanged reader-fixture failures; normal rotation (8 route/material cases), controlled Ready handoff, worker failure and pause/restart recovery passed. The Human-authorized SQL/writer fixture repairs are included. The supplementary whole startup/tool probe remains blocked by unrelated fixture preparation, and the real Codex initialization contract remains incompatible; task 2.4 stays open. The isolated engineering commit does not promote Current or constitute Human Definition confirmation or Accept.
