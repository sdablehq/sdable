# Scenario coverage

| Proposed Scenario | 验证 |
| --- | --- |
| Read prose beside expanded activity | 共享组件浏览器测量：保留字段行及宽窄窗口无水平溢出；现有 `tool-details.spec.ts` 的 long output 用例验证长值与键盘展开，`internal-activity-history.spec.ts` 验证正文与活动顺序 |
| Activity headings share the prose left edge | 共享组件浏览器测量：普通/SDable、独立/分组、Plan 及 generic 工具，静态/可展开标题与正文的左边缘和水平 padding |
| Expanding activity does not accumulate indentation | 共享组件浏览器测量：组、单项、generic 详情及原始数据入口的左边缘；键盘重新展开、明暗主题与宽窄窗口；现有 `internal-activity-history.spec.ts` 验证失败诊断与历史恢复 |
| 分隔线与正文紧凑相邻 | `AssistantThreadWindow.browser.vitest.test.tsx` 的时间行回归检查分隔线后留白。 |
| 同一轮多次 Steering 后只显示一个终态操作栏 | `AssistantThreadWindow.browser.vitest.test.tsx` 覆盖流式、结算、多次 Steering、新 Turn 及原始事件全文读取；`steering-position.spec.ts` 覆盖快照与结算后的最终位置。 |

Current Scenario Catalog 保持原状，使用 `quality/cases/contracts/test-catalog.test.ts` 验证覆盖登记。实际执行结果记录如下；登记和测试发现不等于通过。

## 2026-09-30 执行结果

- 临时浏览器探针使用真实 `AssistantActivity`、`ActivityItem`、`AssistantTool`、`AssistantPlanActivity`、`AssistantCommentary`、`ToolDetails` 与生产样式，未新增产品组件或永久测试。
- 明暗主题 × 420/1000px 窗口 × 12/20px 基线字号，共 8 组；分别测量收起、完整展开与键盘重新展开，共 24 份快照。修改前存在 6px 标题 padding、13px margin 加 13px padding 的组容器、19px margin 加 7px padding 的单项容器，以及原始数据入口缩进。修改后全部被测容器偏移为 0、左 padding 为 0，无页面水平溢出或页面脚本错误；明暗主题的正文/辅助文字色值均保持原样且彼此不同。
- 几何记录：`/tmp/sdable-activity-alignment-before.json`、`/tmp/sdable-activity-alignment-after.json`；临时探针：`/tmp/sdable-activity-alignment-20260930.mjs`。这些是本次浏览器检查的本机临时产物，不属于持久 Catalog 或正式验证产物。
- `node node_modules/@playwright/test/cli.js test quality/cases/preview/internal-activity-history.spec.ts quality/cases/preview/chat-turn-presentation.spec.ts --workers=2 --reporter=line`：26 passed、1 skipped。跳过项需要显式 `SDABLE_ACTIVITY_HISTORY_EVIDENCE`；其余用例覆盖 Plan、失败诊断、重新加载、分组合并/拆分、过程折叠及键盘交互。
- `node node_modules/@playwright/test/cli.js test quality/cases/preview/tool-details.spec.ts --grep 'long output remains compact' --workers=1 --reporter=line`：1/1 passed，覆盖窄屏长值与键盘展开。
- `node --test quality/cases/contracts/chat-activity.test.ts quality/cases/contracts/acp-plan-activity.test.ts quality/cases/contracts/test-catalog.test.ts`：23/23 passed，包含 Current Scenario coverage 登记检查。
- `node quality/checks/check-style-contract.mjs`、`node quality/checks/check-source-size.mjs`、`node .runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate align-activity-with-prose --strict`、`git diff --check`：全部通过。

此次只调整展示容器的横向留白，保留字段/值布局、代码块内部格式和图标。已查看明暗主题截图；未重新打包或执行原生 App、真实 Provider 验证，不据此推广 Current、确认 Ready 或 Human Accept。
