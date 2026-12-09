# 验证记录

本记录是本次 Change 的工程验证，不代表 Current 推广、Human Accept 或发布。按用户要求未运行全量测试和完整构建。

## 实现边界

- 运行页 `needHumanInput` 的修订事项改用与普通阻塞项相同的 `work-round-blocker` 事项行，复用标题、来源时间、状态、操作区与历史折叠样式。
- 待决策时事项行展开并显示适用操作；「查看修订详情」只打开共享阅读器，不提交决定。`projectionPending` 显示「准备中」并保留「完成文档投影」重试；决定保存后原位折叠，展开仍可阅读原版本。
- 事项标题使用已有 `proposalRevision` 区分同名记录；聊天只保留方案 pill，并把 Change 修订短标签改为「方案修订 #N」。
- 同步调整 `compact-definition-revision-review` 中两处仍然引用运行页 pill 的条款，使其与新呈现一致；该 Change 的 OpenSpec 严格校验仍通过。
- 修复 Plan 来源修订决定后从 `get_change_human_decisions` 投影消失的问题：`registered_definition_revisions` 的 Plan 查询不再排除已决定的版本，最新 Plan 版本无论是否已决定都作为事项返回；`pending` 仍由 `waiting` 派生，等待与准入语义未改。

## 已执行

- `openspec validate needhumaninput-pill-2397fa956ea0 --strict`：通过。
- `openspec validate compact-definition-revision-review --strict`：通过。
- `openspec validate unify-human-decision-projection --strict`：通过。
- `node quality/run-test-plan.ts coverage`：正常生成 Current Scenario coverage；本次两个修改 Scenario 的 Catalog 测试定义映射仍为空，未刷新既有基线。
- `node quality/run-test-plan.ts` 未运行；定向执行 `apps/desktop-browser` 的 `ChangeRuntimeRevision.browser.vitest.test.tsx`：7 passed，覆盖普通事项行与阻塞项并排、详情只读、决定失败重试与原位折叠、准备中重试、同名修订区分及已处理项回看。折叠与回看用例现使用带 `planId`/`versionId` 的 Plan 来源投影形状。
- `cargo test -p sdable-core --lib decided_plan_revision_stays_readable_in_human_decisions`：1 passed；决定后 `human_decisions` 仍返回该 Plan 版本且 `pending=false`。
- `cargo test -p sdable-core --lib human_decisions`：5 passed；`cargo test -p sdable-core --lib plan_revision`：9 passed。
- `apps/desktop` 的 `definitionRevisionNavigation.vitest.test.ts`：1 passed，验证聊天短标签为「方案修订 #2」。
- `apps/desktop-browser` 的 `definitionRevisionNavigation.browser.vitest.test.tsx` 与 `DefinitionPlanCollection.browser.vitest.test.tsx`：9 passed，验证聊天 pill 的历史锚点与方案入口未受影响。
- 详情/定义回归：`definitionEditors.browser.vitest.test.tsx` 3 passed；`ChangeDefinitionCurrent.browser.vitest.test.tsx` 13 passed、1 failed（prepared marker tooltip 用例在取消勾选后引用了已卸载的节点）。该失败在 HEAD~1 组件版本上同样复现，属既有失败；本 Change 未修改相关组件，不据此调整断言或删除用例，保留原始结果。
- `pnpm typecheck`：通过。
- `git diff --check`：通过。

## 未覆盖与已知边界

- 未运行原生 App、真实 Agent、完整 Core/Host 套件或完整构建。
- `unify-human-decision-projection` 仍是未完成的 active Change，其“重新进入后从持久事实恢复历史”的完整认同不由本次验证覆盖。
- 既有失败：`ChangeDefinitionCurrent.browser.vitest.test.tsx` 的 prepared marker tooltip 用例在 HEAD~1 已失败；本次未修复，详情需求的其他 13 项用例与 `definitionEditors` 通过。
