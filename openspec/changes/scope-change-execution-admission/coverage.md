# Coverage

Status: Implemented. Focused verification and independent implementation CR
passed.

| Scenario | Owner / path | Minimum proof |
| --- | --- | --- |
| One Change cleanup leaves another Change executable | shared `ExecutionRegistry` and `wait_for_change_starts` | `another_change_start_does_not_hold_this_change_drain`; `change_stop_fence_is_scoped_and_tracks_only_change_starts` |
| Same-Change admission conflict remains fenced | shared `ExecutionRegistry` | `change_admission_conflict_retains_exact_project_and_change_identity`; `cleaning_change_stays_scoped_after_stop_guard_release` |
| Project-wide close or removal retains broad admission | `ProjectExecutionStopGuard` | `stop_fence_rejects_new_execution_starts_until_released` rejects an unrelated Change admission |

## Evidence Boundary

- This Change does not verify cleanup error identity, cleanup step effects,
  Session/Turn or Project close/removal implementation changes.
- Real packaged/native acceptance remains separate evidence.
- Operation-owned task lifetime is covered by
  `dropping_waiter_keeps_change_fence_until_owned_operation_completes`; it is
  engineering proof rather than a new product Scenario.
- Failed or restarted cleanup remains recoverable through the cleanup-owner
  admission covered by
  `cleanup_owner_resumes_without_reopening_other_change_operations`.
