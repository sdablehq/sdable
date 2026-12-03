# Scenario coverage

| Scenario | 验证入口 | 范围 |
| --- | --- | --- |
| 方案 Tab 读取与提示 | `apps/desktop/src/features/projects/ChangeDefinitionCurrent.browser.vitest.test.tsx` | 用真实详情组件验证描述标题和准备标记同行右对齐、窄布局、失败反馈以及键盘和悬停提示。 |
| Board 与准备标记的既有交互 | `apps/desktop/src/features/orchestration/OrchestrationControls.browser.vitest.test.tsx` | 复用 Board 同行、双入口同步、标记状态和交互覆盖。 |

## 验证记录

- 修复前，用更新后的详情浏览器用例复现：两者垂直中心相差约 31px。
- 修复后，Chromium 下 `ChangeDefinitionCurrent` 和 `OrchestrationControls` 共 20 项通过。240px 详情布局中保持同行；保存失败时错误另起一行，重试成功后清除反馈；键盘和悬停提示仍可用。
- 严格校验本 Change 与现行 `workspace-navigation-presentation` 均通过。Scenario coverage 报表列出该 Requirement 的五个现行 Scenario，均未显示 Definition 映射；本次覆盖由上表所列的实际浏览器执行提供。
- 桌面前端类型检查、受改浏览器测试的独立类型检查及 Git diff 空白检查通过。全量测试类型检查仍报告未修改的 `quality/cases/preview/blocker-presentation.spec.ts:86`（TS2352，Window 类型缺少 requests），该文件与 HEAD 一致。
- 未执行原生 App 或真实 Agent；本次为现有用户控件排版，不新增 Agent 路径。Current 未推广。
