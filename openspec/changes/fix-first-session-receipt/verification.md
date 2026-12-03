# Verification — 2026-11-02

## Basis and scope

- Starting commit: `5d821f37a` (`init`), clean working tree.
- Repair branch: `codex/fix-first-session-receipt`.
- Host source `candidate_and_agent_turn.rs::first_message_receipt` produces only `session` and `eventCount`; the ordinary `start_and_send_agent_message` branch returns this after queue acceptance. Dedicated sends still produce a complete Turn result.
- The production error adapter previously cast both replies to `AgentTurnResult`. Its exception propagated through `desktop.ts::invoke` into Draft recovery. The fix distinguishes the first-message receipt at that adapter and shares the original complete-Turn observer.

## Executed checks

1. Before the implementation change:
   ```sh
   node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts --project=apps/desktop apps/desktop/src/features/projects/useProjectEntrySessionActions.vitest.test.ts -t '首条入队回执没有Turn'
   ```
   Both new cases failed (2 failed, 32 unselected). The real frontend call chain raised `TypeError: Cannot read properties of undefined (reading 'actionExecutionId')` at `ApplicationErrorResults.observeCommand`, then attempted `list_agent_sessions` recovery despite a successful admission receipt. This reproduces the reported error in controlled IPC, not in the native App.

2. After the fix:
   ```sh
   node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts --project=apps/desktop apps/desktop/src/lib/applicationErrorResults.vitest.test.ts apps/desktop/src/lib/lifecycleResult.vitest.test.ts apps/desktop/src/features/projects/useProjectEntrySessionActions.vitest.test.ts
   ```
   Result: **47 passed, 1 failed** across 3 files. The 2 directly affected files passed all **44 tests**. This includes ordinary first-message receipts for overall and Change-bound Sessions, settled Draft acceptance, clearing the local busy state, binding the actual Session, and no repeat send. Full Turn results retain Action tracking, actual Turn failures, and cancellation behavior. Existing Session submission rejection, unknown-outcome and recovery cases passed.

   The additional `lifecycleResult.vitest.test.ts:68` check failed because the current refusal result includes `error: { kind: notAdmitted, reason: applicationClosing }` while its assertion expects only kind/reason. `git diff --exit-code HEAD` confirmed that this test and `features/chat/composerSubmission.ts` were unchanged; `git show HEAD` confirms the baseline producer already returns the extra error field. This unrelated assertion mismatch remains unmodified. The combined command did not pass and is not represented as green.

3. Catalog build:
   ```sh
   node quality/run-test-plan.ts frontend-build --no-report
   ```
   **PASSED frontend-build: 1/1 checks**, including workspace TypeScript checks, frontend build, quality boundary and bundle-chunk checks. Frozen Run evidence: `.test-results/runs/2026-11-02T05-26-27-036Z-0282a13b/summary.json`. It reports `outcome: passed` and no limitations.

4. OpenSpec:
   ```sh
   node .runtime/openspec/package/bin/openspec.js validate fix-first-session-receipt --strict --json
   node .runtime/openspec/package/bin/openspec.js validate agent-conversation --strict --json
   ```
   Both passed. Current has only informational long-Requirement notices; the new delta has no issues.

5. Scenario coverage: executed the existing `buildCoverageMatrix(testDefinitions)` projection over **2797 Current Scenarios**, inspected the 12 affected queue/Draft rows, checked that the delta preserves the entire Current queue Requirement, and verified the new Scenario appears in this Change's coverage mapping. The existing Current rows `Turn 失败后继续队列` and `派发准入失败与重试` have no Catalog definition binding. This pre-existing coverage gap was recorded without changing the Current Catalog or claiming those behaviors were executed here.

6. `git diff --check` passed. Changed source/test files have 199, 133 and 795 physical lines, respectively. No file-splitting threshold was triggered.

## Evidence limits

- Controlled IPC exercises the production frontend invoke, error observation and Draft consumer; it does not execute native Host queue admission or a real Provider/Agent.
- No native App interaction, full Core/Host suite, installed-App replacement, Human Accept, Current promotion, merge or release was performed.
- Already accepted messages must continue to use existing Session/queue facts; this repair neither replays prior messages nor declares any existing stuck request resolved.
