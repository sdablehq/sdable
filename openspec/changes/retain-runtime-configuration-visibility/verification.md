# Verification: runtime configuration visibility

Date: 2026-10-07. Engineering evidence only; Proposed remains separate from Current.

## Implemented boundary

- ChangeDefinitionSection always renders its existing runtime configuration disclosure.
- ChangeServiceSelector receives the existing editDraft-derived editable capability.
- ServiceSelectionField uses the existing optional-callback pattern: no callback disables every checkbox and leaves no selection mutation callback.
- Existing catalog, readiness, selection reads, error projection and Draft saving remain in their owners. NewChangeServiceSelector retains its editable callback.
- No Host, Core, persisted data, runtime-freeze or Agent behavior was changed.

## Initial checks

| Check | Result |
| --- | --- |
| Bundled OpenSpec: `node apps/desktop/.runtime/openspec/package/bin/openspec.js validate retain-runtime-configuration-visibility --strict` | Passed |
| Catalog `validateDefinitions(loadCatalog().catalog)` and Current `buildCoverageMatrix` | No diagnostics; the three inherited “详情按职责紧凑组织且保留全部信息” Scenarios retain executable Catalog bindings |
| Before implementation: focused browser case “Draft saves then becomes read-only on Running projection” | Failed at the visibility assertion after a successful Draft save and stage update: runtime configuration element absent |
| `quality/node_modules/.bin/playwright test --config .test-results/playwright/chrome.config.ts quality/cases/preview/runtime-configuration.spec.ts --workers 1` | 9 passed; Draft save and live prop transition, read-only stages and blocked Draft, explicit empty selection, read failure/reopening, existing new-Change selection |
| `node quality/checks/check-source-size.ts` | Passed |
| `git diff --check` | Passed |
| `node quality/run-test-plan.ts frontend-build --workers 1 --no-report` | Failed in the typecheck portion; Vite build and later artifact checks did not execute |

The focused browser suite bundles the production Definition section, service selectors and capability helper, using an IPC fixture and no product stylesheet. It proves rendering and interaction behavior at this boundary; it does not execute ProjectEntry, a native Host transition or a real Agent. The bundle's construction is not a production frontend build.

## Initial bounded blockers

1. `quality/cases/preview/fixtures/builtAppServer.ts:19` builds at the repository root, where index.html does not exist after the workspace layout move; the actual entry is apps/desktop/index.html. The first attempted full-app fixture failed before test assertions with UNRESOLVED_ENTRY. The shared fixture was not changed. The focused component test avoids relying on this unrelated fixture.
2. Catalog run `.test-results/runs/2026-10-07T05-58-43-637Z-58defb81` failed on 9 implicit-any diagnostics in three untouched owners:
   - apps/desktop/src/components/assistant-ui/ModelSelector.tsx:180
   - apps/desktop/src/components/ui/Pagination.tsx:14–18
   - apps/desktop/src/features/chat/AssistantComposer.tsx:110

The initial Git diff is empty for all three owners. Direct app typecheck reproduces these diagnostics; a direct unprepared local typecheck additionally reports missing shared declaration outputs (TS6305), while the Catalog run prepares them and reports only the nine diagnostics above. These failed commands are not claimed as passed checks.

The initial typecheck failure blocked the engineering commit under AGENTS.md scope and commit rules. Those unrelated files were left unchanged by this task. The user subsequently requested a recheck; the newer baseline resolves the blocker as recorded below.

## Recheck on the updated baseline

On 2026-10-07, reran against HEAD 4cedbd9c38456d7d5fc428dee3aba10c659b2320 plus this task's changes. The intervening baseline includes React type-dependency repair in 5836cc38d and frontend chunk-boundary repair in 4cedbd9c3. This task did not modify those repairs or their owners.

- `node quality/run-test-plan.ts frontend-build --workers 1 --no-report`: **passed**, run `.test-results/runs/2026-10-07T08-20-49-739Z-b5b5e32f`. All three Catalog steps executed and passed: `pnpm build` (including full TypeScript checks and the production frontend build), production artifact isolation, and bundle chunk checks. No build blocker remains in this tested scope.
- Repeated the focused browser command on the updated baseline: **9 passed**, no skipped cases.
- Repeated strict OpenSpec delta validation and Catalog/Scenario coverage: **passed**, no Catalog diagnostics and all inherited Scenarios remain bound.
- `git diff --check`: **passed**.

The initial failed results above remain part of the record. The unrelated full-app browser fixture's old entry path has not been changed or declared fixed; the successful focused tests and Catalog production build use their stated boundaries. Native packaging, installation and real-Agent acceptance were not part of this recheck.

## Acceptance boundary

No installed App replacement, native App acceptance, real-Agent run, Human Definition confirmation, Ready, Accept or Current promotion is claimed. The current session exposes no SDable Agent connector.
