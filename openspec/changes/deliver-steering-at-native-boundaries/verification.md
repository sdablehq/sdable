# Verification — 2026-11-13

## Status and boundaries

Implementation and the agreed feature checks are complete; this Change is not promoted to Current and is not Human Accept. Full Catalog acceptance is not complete. The final Catalog run passed all 1,241 executed Core tests and eight doc tests, then exhausted its default 30-minute Run budget during Host compilation. The full Host suite therefore did not execute in that run. Directly affected Host checks, real Agent cold replay, frontend Catalog and ordinary Host build passed separately. The user explicitly chose to retain the 30 reproduced Host baseline failures and close this task after the current Catalog run; they also scoped out CC tool-result presentation normalization.

The source was isolated at `e59372d7f05532af2ef8274d0d671114ffb73685`, with this Change’s explicit file list copied into the managed `safe-steering-validation` worktree. The concurrent `1cce7ae30` blocker-history change is excluded from that material and from this Change’s ownership. Runtime caches and test evidence are not release artifacts.

The user authorized real Agent/app tests and specifically authorized removal of the dangling `node_modules/.pnpm/node_modules/@sdable/codex-acp` cache link. Only that cache link was removed; the lockfile was not changed. The isolated worktree’s dependency links were replaced with local copy-on-write copies because Catalog material must not escape its root.

## Actual executions

| Execution | Result and evidence |
| --- | --- |
| OpenSpec strict | Passed: `node apps/desktop/.runtime/openspec/package/bin/openspec.js validate deliver-steering-at-native-boundaries --strict`; `openspec-strict-scoped.log` |
| Delta coverage | 22 unique Requirement/Scenario pairs, exactly 22 matching rows in coverage.md; does not imply execution success |
| Adapter + queue | 25 passed before the additional capability/separator cases; `adapter-queue-final2.log` |
| Final adapter contracts | 10 passed, including process-level capability refusal and preservation of genuine reasoning whitespace; `adapter-contract-final3.log` |
| Browser transcript | 15 passed; `transcript-browser.log`; browser DOM evidence, not a native app window run |
| Project migration family | 16 passed after real v50 upgrades were added to the six historical fixtures; `migration-v4-verified.log` |
| v49→v50 and duration producer | Two targeted tests passed; `core-duration-final.log`; rollback, retry, reopened business values and no invented native Turn |
| Host cold input projection | New shared Codex/CC SQLite cold-read test passed; `host-replay-test.log` |
| Host Steering | 14 passed, one explicitly ignored live case; `host-steering-unit.log` |
| Final directly affected Host tests | 89 executed, 89 passed; `host-affected-final.log`. Covers queue settlement, FIFO barrier, input replay, item completion, duration observations and the corrected completion fixture; other cases are filter-excluded, not claimed run. |
| Original-source Host comparison | Original commit `e59372d7f05532af2ef8274d0d671114ffb73685`, 31 previously failing non-live cases: 30 fail on baseline, one passes (the subsequently corrected item-completion fixture). `host-baseline-31.log`, `host-baseline-comparison.json`; same dependency/runtime caches, separate source and Cargo output directory. |
| Host agent_runtime regression | 629 executed: 598 passed, 31 failed. `host-runtime-isolated2.log`. Not a full Host Catalog pass. One failure is the subsequently corrected completion fixture; other failures remain recorded below. |
| Current ordinary Host build | Passed `CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 node tooling/build/src/application-build-context.ts run cargo build --manifest-path apps/desktop/host/Cargo.toml --no-default-features`; `host-current-build.log`; build only, not a native GUI run. |
| Frontend full Catalog | Passed `frontend-build`, 1/1 Definition; run `2026-11-13T05-23-23-132Z-84773b38`, including strict repository typecheck and production frontend build |
| Authorized v19→v20 verification repair | Two passed; `core-v20-authorized.log`; adjacent raw JSON equality, later explicit v38 shape transformation, rollback/retry and business recovery |
| Authorized query measurement repair | Eight passed; `core-range-authorized.log`; original cost limits retained, with a positive check for one actual Rail payload read |
| Initial Core Catalog | Failed: 1,241 executed, 1,233 passed, eight failed, 54 skipped; run `2026-11-13T04-49-14-603Z-06766f98`. It stopped before Host/build steps. Original failure evidence remains. |
| Final Core→Host Catalog attempt | Run `2026-11-13T05-44-02-737Z-1ddc3628`: Core 1,241/1,241 passed, 54 skipped; doc tests 8/8 passed. Run outcome failed (time budget exhausted). Host compilation was cancelled after 139 seconds when the overall 30-minute budget ended; full Host tests and later steps did not execute. `catalog-core-authorized-rerun.log` and the run’s events/summary preserve this distinction. |

Named logs above are retained under the task’s local `/tmp/sdable-steering-review/` evidence directory. Catalog runs retain their summary, frozen material identity and stdout/stderr in the validation worktree’s `.test-results/runs/`.

## Real native execution

The live script is `quality/checks/verify-safe-steering-live.ts`. It uses explicit official package/executable paths, synthetic prompts, a temporary directory and, for Codex, a temporary authentication copy removed on exit. Production Host verification is the ignored `real_safe_steering_survives_cold_host_replay` test, explicitly invoked with `SDABLE_STEERING_AGENT`, `SDABLE_STEERING_MODE`, `SDABLE_STEERING_CONNECTOR`, `SDABLE_STEERING_EXECUTABLE` and `SDABLE_STEERING_HISTORY_PROOF_PATH`.

Official tested artifacts: Codex ACP 2.6.0 / native Codex 0.167.2; Claude ACP 0.106.0 / its SDK 0.3.322. The CC run uses the configured compatible model backend; it is not evidence of an Anthropic-hosted model run. Earlier latest/preview comparisons remain in the related history investigation, not inferred as a universal compatibility matrix.

| Path | Observed evidence |
| --- | --- |
| Bridge Codex text/tool | Both passed exact assistant-body cold replay, one native Turn and one framed follow-up; `final-codex-text.log`, `final-codex-tool.log` |
| Bridge CC text/tool | Both passed exact assistant-body cold replay and one SDK result cycle; `final-claude-text.log`, `final-claude-tool.log` |
| Production Host CC text | Passed after final capability probing, 8.71 seconds; `host-claude-text-final.log` and `.json` |
| Production Host Codex tool | Passed after final capability probing, 23.69 seconds; `host-codex-tool-verified.log` and `.json` |
| Production Host Codex text | Earlier full Part equality passed. A later run exposed an extra live leading reasoning delimiter; `host-codex-text-verified.log`. The adapter now suppresses only native summaryPartAdded with summaryIndex=0. The actual binary’s exported schema confirms this field; final real rerun passed all original assertions in 26.44 seconds (`host-codex-text-exact.log` and `.json`). |
| Production Host CC tool | Passed the user-confirmed body/lifecycle/identity/boundary scope in 15.46 seconds; `host-claude-tool-scoped.log` and `.json`. Raw live/cold Parts are preserved. The earlier full-Part display mismatch remains in `host-claude-tool.log`; no tool-result presentation parity is claimed. |

> Historical note: the Bridge CC rows record the earlier Hook-additionalContext delivery. `claude-steering-6717b97782b6` replaced that entry with native `_session/steering` plus a UserPromptSubmit supplement; the native path can produce two result cycles for one `session/prompt` and one user input. The old rows remain historical evidence, not the current Claude delivery contract.

The production test uses the actual Core queue/claim, input frame, Host FIFO drain, durable settlement, boundary commit, completion, child close, new controller/process and reopened SQLite. It compares exact body and reasoning, item identity, tool arguments and lifecycle facts, duration, input identity and cuts, and checks that only one Core Turn exists. The same test scope is used for both Providers: tool result presentation fields (`result` and `tool_data.content`) are excluded from equality by the user’s explicit scope decision, while raw values remain in the proof file. It does not substitute a mock adapter for native evidence.

## Failure ledger

1. Core Catalog six migration failures: old fixtures stopped at v49 before opening current v50. Fixed by executing the real next adjacent migration; 16 related tests now pass with original payload/recovery assertions retained.
2. Warm Session read initially repeated PRAGMA user_version. Fixed at the existing current-reader boundary; historical offline reading alone selects old columns. v46 production read-cost contract now passes, without changing the assertion.
3. Native facts initially used an unknown custom notification. Producer now uses the existing session_info_update/native-facts contract; no parallel Host notification consumer remains.
4. Startup adaptation initially affected catalog-only discovery and fake ACP tests. Model discovery has no execution/Steering lifecycle and now retains its direct official connector path. Host fixtures explicitly supply a fake managed entry or fake command arguments; real adapter coverage remains separate.
5. The original full Core reported `authority::repository::range_query::tests::volume::turn_activity_reads_one_running_change_summary` (expected `(3,0)`, observed `(3,1)`) and v20 `source19_conversion_is_atomic_retryable_and_preserves_unknowns_and_approved_recovery` (historicalDecision:null versus omitted). Both were explicitly authorized for bounded repair. v20 now asserts raw preservation at the adjacent target and the existing v38 field transition at the current target; two tests pass. The read measurement mistook scalar JSON extraction for full-row hydration; the corrected classifier and existing null blocker output expectation pass all eight read-volume tests. Production converters and queries are unchanged; original failure evidence remains.
6. The broader Host run records failures in catalog cleanup diagnostics, existing permission/config fixtures, MCP error projections, process/idle resource release, blocker/user-input paths and one completion fixture. It is not legitimate to treat the broad run as passed. Failures and individual diagnostics remain in the log. A bounded comparison against the original commit reproduced the other 30 failures; their owners were not repaired. This is evidence of baseline failures, not a full Host pass or an automatic acceptance waiver.
7. The user explicitly left CC tool detail representation outside this task. Its separate known difference is live rawOutput versus replay Markdown content for the same Bash result. The final Host test now proves the agreed body/lifecycle/input-position contract, while full tool-detail equality is not claimed.
8. Catalog preparation failures (stale dependency link, external symlink, resource host setup) and a disk-full compiler failure preceded actual assertions. Disk-full output was retained; only this task’s derived Cargo outputs were removed. Subsequent compilation uses debug-info level zero and disables incremental output, without disabling assertions.
9. The final Catalog attempt used the existing default Run timeout, which is shorter than the full Definition’s 70-minute per-step limit. It completed Core/doc checks but cancelled Host compilation at 30 minutes overall. The current CLI and Run API do not expose step-level continuation. This is an execution-budget limitation, not a Host assertion result; no timeout, definition or runner source was changed to manufacture success.
10. The first frontend runs failed on newly introduced strict optional types and a maintained JavaScript file. These were fixed in the owning sources; the final frontend Catalog passes without skips or relaxed compiler settings.

## Delivery state

The CC scope decision and both authorized Core verification repairs are complete. The user explicitly chose to retain the 30 reproduced Host baseline failures and finish this task after the current Catalog run, without expanding into their repair. That run is finished with the separate timeout recorded above. Full-suite failures remain failures; scoped closure is not a full Catalog pass or Human Accept. The 96 task-owned files are isolated from concurrent changes, reviewed as a staged diff, and delivered in the scoped Git commit containing this record. No merge, release or Current promotion is implied. The current worktree is retained for review.

## Limits

No second renderer or persisted transcript is introduced. Historical text that was already absent from native storage cannot be reconstructed. The safe-boundary adapter owns connection-local waiting only; Core retains the durable input and unknown-delivery authority. The Claude delivery entry was later replaced by native `_session/steering` plus a UserPromptSubmit supplement in claude-steering-6717b97782b6; the safe-boundary receipt and Host commit still precede native persistence, so a crash in that window is not an exactly-once guarantee. No native GUI end-to-end run, all-platform hook-shell compatibility, arbitrary old native runtime compatibility, public pagination, release or Human acceptance is claimed.
