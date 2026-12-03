# Scenario coverage and executed evidence

The table lists the owning change-board-query Requirement for each Scenario. This change preserves the existing Scenario evidence.

| Requirement / Scenario | Executable evidence |
| --- | --- |
| 看板查询按游标身份恢复更新与失败 / 筛选切换时旧请求迟到 | `quality/cases/board-query-browser.mjs`: range race; `board-relative-time-browser.mjs`: late response fence after a projection update |
| 看板查询按游标身份恢复更新与失败 / 阶段迁移或数据删除 | Existing cursor-expiry recovery and lifecycle/deletion contract tests; dynamic projection refresh returns history to the first page; new Cancelled membership is queried |
| 看板查询按游标身份恢复更新与失败 / 查询失败后重试 | Fixed and relative retries; failed current-filter apply; stale history retained with its old cursor disabled |
| 看板筛选不改变其他读取范围 / 隐藏运行中的 Change | Existing hidden Running / Stop All browser check |
| 看板时间筛选入口及搜索范围明确区分 / 横向浏览看板时筛选固定 | Existing horizontal-scroll filter bounding-box checks |
| 看板时间筛选入口及搜索范围明确区分 / 筛选图标不占独立内容行 | Existing content/canvas/header positioning and bounding-box checks |
| 看板时间筛选入口及搜索范围明确区分 / 图标打开独立时间筛选区域 | Existing pointer, Enter, Escape, focus return and unapplied-draft checks |
| 看板时间筛选入口及搜索范围明确区分 / 紧凑筛选区分动态与固定时间 | Relative now label and selected shortcut checks; calendar conversion to fixed values |
| 相对时间按查询触发求值并固定连续分页范围 / 紧凑筛选保持固定起止值 | Fixed start/end retained across clock changes, notifications, navigation and failure/retry |
| 相对时间按查询触发求值并固定连续分页范围 / 进入视图重新求值动态范围 | Initial bounds, detail return, Board navigation, Cancelled switch and reapply-same-shortcut checks |
| 相对时间按查询触发求值并固定连续分页范围 / 新 Draft 在动态范围内可见 | Timestamped Draft inserted after initial read; notification re-queries with an upper bound that includes the exact current millisecond |
| 相对时间按查询触发求值并固定连续分页范围 / 动态范围连续分页与失败恢复 | Clock moves while page bounds stay pinned; latest/retry/update resample; failed history refresh retains cards and disables stale cursor; delayed old response cannot undo new membership |
| 看板时间筛选入口及搜索范围明确区分 / 固定日期与 now 可单独选择 | Real calendar controls select fixed start/end; now action restores dynamic end; invalid equal bounds retain the applied filter; shortcuts restore relative start/end |

Adjacent `src/features/projects/boardTimeRange.test.mjs` additionally covers millisecond precision, exclusion of future facts, local midnight including exactly midnight, seven-day DST transitions of 167/169 hours, fixed 23/25-hour calendar days, invalid dates and unsupported expressions. It is registered in the existing `change-lifecycle` Catalog step; discovery alone is not claimed as execution.

## Executed on 2026-09-29

| Actual command / entry | Result and boundary |
| --- | --- |
| Bundled OpenSpec CLI: `validate keep-board-time-relative --strict` | Passed; all inherited Scenario identities retained |
| `quality/catalog/repository.mjs` `validateDefinitions(loadCatalog().catalog)` and `quality/coverage-report.mjs` `buildCoverageMatrix` | No Catalog diagnostics; all 20 Current Board Scenarios have bindings. This is binding validation, not proof that every bound suite ran |
| `change-lifecycle` Catalog step: execute its registered `node --test` argv via `spawnSync(process.execPath, step.args)` | 63 tests executed, 63 passed, 0 skipped; includes six adjacent time-model tests. Direct step execution, not a formal Test Run or native acceptance |
| `node quality/cases/board-query-browser.mjs` | Passed: 18 relative-time check groups plus 20 inherited browser check groups; initial Board sends four bounded requests. Uses actual components with simulated IPC and Playwright's fixed clock |
| `node node_modules/typescript/bin/tsc -p tsconfig.app.json --incremental false` | Passed, no type errors |
| `node scripts/build-frontend.mjs` | Passed production Vite build, 3,132 modules; output isolated in this checkout's `dist` |
| `node quality/checks/check-source-size.mjs` | Passed; changed behavior owners remain far below the 900-line restructuring threshold |
| `node quality/checks/check-product-copy.mjs` | Passed |
| `node quality/checks/check-style-contract.mjs` | Passed |
| `node quality/checks/check-quality-boundary.mjs --dist dist` | Passed; test engineering is isolated from production output |
| `git diff --check` | Passed |

Regression evidence: before the final shared-query fix, the browser failed `same-filter apply must retain stale results`; the history-page variant then failed `failed latest refresh must retain the previously visible history page`. Both now pass, with the old cursor disabled until a current-window read succeeds. Tests also confirm the original frozen-upper-bound condition is removed by reading a new Draft committed after entry, including the current millisecond.

## Acceptance boundaries

The browser inserts timestamped fixtures and sends a simulated projection notification. It does not execute the native `create_change` command or a real Provider. Source tracing confirms Human save refreshes the shared ProjectProjectionCollection and Core owns timestamps; source tracing is not a real Agent result.

Native desktop and real-Agent creation → project notification → Board visibility have not been executed in this task. The current session exposes no callable SDable Agent tools; no installed App behavior, Definition confirmation, Ready or Human Accept is claimed. The change remains Proposed pending the applicable acceptance and Current promotion.
