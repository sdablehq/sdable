# Scenario coverage

| Scenario | 验证 |
| --- | --- |
| Human 在卡片和详情观察验收开始 | 定向桌面浏览器测试使用生产按钮和样式，检查两处布局、明暗主题、原生禁用、浮层不可达和 Change 隔离；owner 单测检查正在派发与活动执行。 |
| Human 等待验收决定或重新检查结果 | owner 单测覆盖复检和执行结束；保留原资格、卡片准备、恢复及进度详情测试。 |

## 本轮执行证据

- `pnpm test:vitest AcceptInteraction.vitest CardAcceptAction.browser AcceptRecoveryAction.browser ActionExecutionDialog.browser --maxWorkers=1`：4 个文件、24 个用例通过。浏览器测试使用生产 SCSS，覆盖中文亮色、英文暗色和相同尺寸、文字、禁用及其他 Change 可操作。owner 测试覆盖资格读、待人工确认、派发、活动执行与未决回读。
- `pnpm typecheck`：12 个项目、1507 个维护源文件通过。新 Change 与受影响的 `workspace-navigation-presentation`、`ready-acceptance` 均通过 OpenSpec 严格校验；`node quality/run-test-plan.ts coverage` 成功生成 Current Scenario 矩阵。此处记录尚未推广的新增 Scenario。
- 扩展浏览器运行的三处既有失败在隔离的提交前 HEAD 复现：`AcceptFlowLease.browser` 的夹具缺少 `retainChangeDemand`，`acceptRecovery.browser` 的 `canRelease` 断言不一致，`useCardPreparation.browser` 的启动恢复诊断 `pre` 不可见。这些失败与本次按钮改变分开记录，原测试及其断言保留。
- 本轮以 Chromium 验证桌面组件，没有执行原生桌面或真实 Agent 验收。
- 补充生产构建检查 `node quality/run-test-plan.ts frontend-build --no-report` 两次均在材料冻结时中止，未执行前端编译。首次检测到并发 Host 测试文件改动（运行 `2026-11-15T06-22-03-196Z-2739800d`），重试检测到 Git HEAD 并发变化（运行 `2026-11-15T06-25-33-462Z-6d7ef97e`）；没有生产构建通过证据。
