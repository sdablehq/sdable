# Scenario coverage

| Scenario | Executable evidence |
| --- | --- |
| 链式前序 | Host test `commands::predecessor_sync::tests::chain_predecessors_compose_the_complete_requirement` builds a fixed workspace whose draft contains A、B and a pending C, calls the production baseline entry with C's direct predecessor B, and observes A's domain declaration plus B's complete modified Requirement. The source `openspec/specs` and `refs/heads/main` stay unchanged. |
| 分支与重复祖先 | Host test `commands::predecessor_sync::tests::branches_merge_their_own_ancestors_once` calls the same entry with B and C as direct predecessors. B and C both depend on A; both branch additions and A's original Requirement appear exactly once. Re-applying A would fail its ADDED delta, so success proves the common ancestor is applied once. |
| 并行顺序影响结果 | Host test `commands::predecessor_sync::tests::parallel_requirement_writes_report_the_conflicting_branches` makes B and C modify the same Requirement differently. The entry returns the structured `initiative-predecessor-spec-conflict` diagnostic with both member versions, capability, Requirement and `merge` stage, and writes neither a successful baseline nor the target branch. Repeating the same input returns the same diagnostic data. |
| 依据放回原工作区重放 | Host test `commands::predecessor_sync::tests::identical_inputs_replay_the_same_complete_baseline` calls the entry twice on the same draft and predecessors and observes identical complete Specs, Contexts and fingerprint. The conflict test repeats its input and observes equivalent structured diagnostics. Both record the unchanged target commit. |

## Executed checks

- OpenSpec strict validation for this Change: `node apps/desktop/.runtime/openspec/package/bin/openspec.js validate 2-spec-84f75aea390d --strict` reported the Change is valid.
- Host targeted run: `commands::predecessor_sync::tests::` with `--ignored` executed 4 tests, all passed. The run used the packaged OpenSpec runtime and explicit Node.
- Core targeted run: `cargo test -p sdable-core --lib initiative_plan` executed 15 tests, all passed, including the existing draft, ancestor and storage tests.
- Scenario coverage projection: `node quality/run-test-plan.ts coverage` completed. The matrix projects Current Spec Scenarios; this Change's capability is still a proposed delta, so the matrix does not list its Scenarios.

The repository-wide strict run (`openspec validate --all --strict`) reported 23 failures in unrelated pre-existing items, including `workround-blocker-coordinator-73cbc5969214` and several deltas whose target Specs do not exist. They are outside this Change and were not modified. No blocked or skipped assertion in this Change produced a passing result.
