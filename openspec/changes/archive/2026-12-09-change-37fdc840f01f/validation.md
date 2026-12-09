# 验证记录

日期：2026-12-09。以下均为本次实际执行的命令与结果；未执行完整 `test:full`，也未重复运行与本 Change 无关的全量测试。

## 通过项

| 检查 | 命令 | 结果 |
| --- | --- | --- |
| OpenSpec 严格校验 | `node .runtime/sdable-tools/openspec/package/bin/openspec.js validate change-37fdc840f01f --strict --no-interactive` | `Change 'change-37fdc840f01f' is valid` |
| Current Scenario coverage 渲染 | `pnpm check -- coverage` | 成功渲染 1866 行矩阵 |
| Core 编排测试 | `cargo test -p sdable-core --lib orchestration:: -- --test-threads=1` | 65 passed, 0 failed |
| Host 编排测试 | `cargo test -p sdable-desktop --lib orchestration` | 37 passed, 0 failed（含 `queue_command_failures_use_declared_scopes`） |
| Host Clippy 门禁 | `cargo clippy --locked -p sdable-desktop --lib --no-deps -- -D clippy::disallowed_methods -D unused_must_use -D unfulfilled_lint_expectations` | 0 error |
| 桌面应用类型检查 | `pnpm exec tsc -p apps/desktop/tsconfig.app.json --noEmit` | 通过 |
| 测试材料类型检查 | `pnpm exec tsc -p quality/tsconfig.tests.json --noEmit` | 与本 Change 相关文件无错误 |
| 编排浏览器用例 | `pnpm --filter @sdable/quality test:vitest --project apps/desktop-browser src/features/orchestration/OrchestrationAdoption.browser src/features/orchestration/OrchestrationControls.browser src/features/orchestration/OrchestrationSidebarLayout.browser` | 35 passed, 2 failed（见下） |

## 本轮审查返工

针对正式审查的三项确认问题做了责任边界修复，并补充回归用例：

1. **新命令失败 panic**：在 `crates/sdable-core/src/error/catalog.json` 登记 `move_orchestration_queue_object`（40609）与 `advance_orchestration_object`（40610），删除旧 `remove_orchestration_queue_object`（40607）条目及其测试断言。`error::tests` 与 Host `queue_command_failures_use_declared_scopes` 证明两个失败路径都映射到结构化错误码。
2. **接管后临时名额归零**：`temporary_count()` 由 `current()` 改为 `!settled()`，summary 的临时名额 CTE 去掉 `handedOver=0` 过滤；新增 `handover_keeps_the_temporary_slot_until_the_original_execution_settles`，并在既有 HumanStart 接管断言上补充 `temporary_count` 与投影计数。
3. **显式加入等待被撤销**：`queue::reconcile` 改为只增补新候选并清理失效顶层引用，不再删除非候选的等待条目；`adopt_existing` 成功纳入后消费等待意图。新增 `reconcile_keeps_an_explicitly_moved_object_waiting_until_it_is_consumed` 与 `adopting_a_running_object_consumes_its_waiting_intent`。
4. 次要提示：移动回执新增 `anchorMissing`，失效锚点不再误报“已纳入等待”；浏览器用例覆盖该提示。

## 既有失败（未修复、未跳过、未改断言）

1. `OrchestrationAdoption.browser.vitest.test.tsx > 整卡托付回读真实任务…`：`useChangeQueryStream` 的测试替身只返回 `page`，而 `ChangeBoard.tsx:365` 自 `2749a0efe` 起使用 `query.itemPages.flatMap`，触发 `Cannot read properties of undefined (reading 'flatMap')`。该用例与 `ChangeBoard` 均未被本次改动修改，属于先前提交遗留的测试替身不一致。
2. `OrchestrationControls.browser.vitest.test.tsx > Board 只暴露可访问勾选框…`：断言 `.tooltip-icon` 存在，实际为 `null`；该用例与 `PreparedCheckbox` 的 Tooltip 标记均未在本次改动范围内。

## 覆盖边界与未验证范围

- 未执行真实桌面 App 或真实 Agent 的端到端手工路径，也未构建 DMG；这些不构成本次 Core/Host/交互语义的准入依据。
- 未修改 SQLite 结构、JSON payload 或数据版本；`temporary` 与 `advancing` 仅为运行时投影，`orchestration_queue_entries` 与 subscription 持久结构保持原样，因此未新增迁移。
- 未对 `OrchestrationAdoption` 的既有失败做根因修复或迁移；其覆盖缺口保留原样并在交付中报告。
