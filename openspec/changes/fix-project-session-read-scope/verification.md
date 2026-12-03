# Verification — project Session read scope

## Scope and material

- Baseline: `cf6e94e0d4451ee0548cff3f9ee82855408236c2`.
- Environment: macOS arm64, source checkout and browser fixtures.
- The obsolete global Session path is removed from the frontend effect/state/selection, desktop API, Host IPC registration/implementation, view types, error catalog and scenario response fixtures.
- Production search for `get_global_session_projection`, `getGlobalSessionProjection`, `GlobalSessionProjection`, `GlobalSessionView`, `globalWorkSessions`, `pendingGlobalSelection`, `setGlobalSessions` and `selectGlobalSession` has no matches. The browser regression intentionally retains the retired command name as a failing stub and zero-call assertion.

## Target regression

`node_modules/.bin/playwright test quality/cases/preview/project-opening.spec.ts --grep 'current registered Project' --workers=1 --reporter=line`

- Before production edits, the strengthened regression failed: the old effect made two global Session requests on the Projects page. Evidence: `.test-results/fix-project-session-read-scope/red/trace.zip` and `error-context.md`.
- After removal, the same case passed. It proves zero cross-project sweep, no Project business read from the Projects list, A-only opening reads with unavailable B, A's Session display, and refresh after A's Session invalidation.
- The existing first-page barrier remains observable: workspace and semantics can finish while the opening dialog waits for Board queries.

## Executed checks

| Check | Result |
| --- | --- |
| OpenSpec `validate fix-project-session-read-scope --strict` | Passed. |
| Node contracts: `entity-read-projection.test.ts`, `test-catalog.test.ts`, `native-command-signatures.test.ts`, `project-entry-errors.test.ts` | 26 passed, 1 failed; see bounded findings below. Catalog/Scenario coverage, command signatures and project-entry error contracts passed. |
| Browser: `project-opening.spec.ts`, `entity-read-projection.spec.ts`, `workspace-projection-lifecycle.spec.ts`, `agent-model-discovery.spec.ts`, 2 workers | 16 passed, 3 failed; see bounded findings below. The target regression also passed in this run. |
| `cargo check --locked --manifest-path src-tauri/Cargo.toml --no-default-features` | Passed, with existing compiler warnings. Compilation is not native execution. |
| `cargo test -p sdable-core --locked --lib malformed_persisted_json_keeps_serde_source_through_session_error -- --nocapture` | 1 actual test passed; 664 filtered out. An earlier incorrect exact filter selected zero tests and is not counted as execution evidence. |
| `node quality/run-test-plan.ts frontend-build --workers 1 --no-report` | Passed: 1 Catalog definition, 3 process steps (typecheck/production build, quality boundary and bundle chunks). Run: `.test-results/runs/2026-10-01T11-08-32-420Z-95334633/summary.json`. |
| `node quality/checks/check-native-command-parity.ts` | Passed: 166 registered commands, 170 frontend calls. |
| `node quality/checks/check-source-size.ts` | Passed. |
| `git diff --check` and scoped source/entry-point review | Passed. |

## Bounded findings retained without repair

1. `quality/cases/contracts/entity-read-projection.test.ts`, `the visible subscription recovers a dropped invalidation without rebuilding unchanged projections`: its mock Project projection omits `actionExecutions`; `applicationErrorResults.ts` throws `result.actionExecutions is not iterable`. The test and observer are unchanged by this fix.
2. `quality/cases/preview/project-opening.spec.ts`, `registration failure remains in the original management consent`: the existing assertion expects `Registration refused` inside the consent dialog; the dialog does not contain it. This case, the registration catch and the dialog error presentation were not changed.
3. `quality/cases/preview/entity-read-projection.spec.ts`, `repeated Change view navigation renders recorded facts without checks or extra project reads`, and `workspace-projection-lifecycle.spec.ts`, `workspace without Accept reconciles terminal changes and keeps cards navigable`: error toasts intercept the tab/card clicks and the cases time out. Artifacts include `Cannot read properties of undefined (reading 'execution')`; this is distinct from finding 1. Both browser specs are unchanged; the evidence fixture's Project projection includes `actionExecutions: []`. No further root-cause claim is made here.

Baseline comparison: all four failures were reproduced by executing their unchanged cases in a clean isolated checkout of `cf6e94e0d4451ee0548cff3f9ee82855408236c2`. The browser run ended with 3 failed cases at the same assertions/clicks and the same error-toasts; the contract run executed 1 case and failed with the same missing-field error. The baseline source status was clean. These findings predate this fix and do not block its target read-scope regression; they are retained for Human triage under the bounded-scope rule. The failed working-tree results remain failed; no assertion was weakened, skipped, or repaired to make them pass.

Baseline commands:

```sh
node_modules/.bin/playwright test quality/cases/preview/project-opening.spec.ts quality/cases/preview/entity-read-projection.spec.ts quality/cases/preview/workspace-projection-lifecycle.spec.ts --grep 'registration failure remains|repeated Change view navigation|workspace without Accept' --workers=2 --reporter=line
node --test --test-name-pattern='the visible subscription recovers' quality/cases/contracts/entity-read-projection.test.ts
```

Baseline logs and all three traces/error contexts are preserved in `.test-results/fix-project-session-read-scope/baseline/`. Working-tree browser artifacts remain under `.test-results/playwright/artifacts/`. Selecting the four failing cases for baseline comparison does not replace or relabel the broader failed runs above.

## Evidence limits

The browser tests execute the real frontend with test-owned Host responses. They do not prove installed Tauri behavior, a real Provider run, Human Definition confirmation, Human Accept, or release. No user project data, storage version or preparation receipt was modified. Full Core/Host suites were not run. Current is not promoted on the strength of this source/fixture evidence; the delta remains Proposed. This fix and its eventual Git commit are external engineering work, not an SDable lifecycle transition.
