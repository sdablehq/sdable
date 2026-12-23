# Scenario coverage

| Proposed Scenario | 验证入口 |
| --- | --- |
| 从概览定位到变更区域 | `definition-revision-action-order.browser.vitest.test.tsx` 中英文浏览器用例，验证两视图、键盘切换、目录定位、同页内容和精确采纳请求 |
| 用单栏和双栏审阅同一份变更 / 窄窗口审阅修订 | 同一浏览器文件中的宽窄对照用例，验证默认单栏、双栏对齐、上下文展开及保留、无横向溢出、空侧隐藏和增删标记 |
| 查看包含多个文档与 Spec 区域的修订 | 同一浏览器文件验证 Proposal、Design、Tasks 及独立 Spec capability 的标题、列表与任务格式 |
| 仅标题或部分字段修改 / 缺少比较基础的历史修订 | `DefinitionRevisionContent.vitest.test.ts` 验证字段组合与实际影响，浏览器用例验证历史已知正文、缺失提示及采纳禁用 |

## 上一版执行结果

- `openspec validate compact-definition-revision-review --strict`、`git diff --check` 和源码行数检查通过。
- 相关 Vitest 共 46 项，27 项通过、19 项失败。通过项包括 23 项单元测试和 4 项浏览器测试。浏览器通过项覆盖中英文页签、精确采纳请求、宽窄对比、单元格内边距、窄宽空侧隐藏和增删标记。
- 在同一工作区用临时 Vitest 配置加载改版前的组件、样式和浏览器用例，复现同样的 19 项失败。13 项依赖旧的操作组选择器，6 项等待旧的处理结果文案。原有失败保留。
- Current Scenario coverage 报告可生成。现有修订阅读的 5 个相关 Current Scenario 未绑定测试定义，本次 Proposed Scenario 与执行用例的映射见上表。Catalog 合约测试 7 项通过，包命令转发用例因 `pnpm` 子进程超时失败。
- 工作区类型检查在并发修改的 `PreviewRuntimePanel.tsx` 报告未定义的 `locale`。浏览器验证使用生产界面组件和模拟 Host IPC，未运行原生 App 或真实 Agent。工作区尚未提交。

## 本版执行结果

- OpenSpec strict 校验、源码行数和 `git diff --check` 通过。已生成 Current Scenario coverage 报告，五项相关 Current Scenario 的 Catalog 映射仍为空。本次 Proposed Scenario 的执行入口见上表。
- 修订单元测试通过 23 项。共享修订浏览器回归通过 5 项，其中 4 项覆盖本版的中英文视图、目录、单栏与双栏、上下文、历史基础及精确采纳。另有 19 项重复上一版已复现的失败，仍来自旧操作组选择器与旧结果文案。
- 扩大到并行会话方案入口时，`definition-revision-reading.browser.vitest.test.tsx` 因测试 mock 缺少 `interactionBelongsToSession` 导出而未能收集。工作区类型检查早期通过，后续在并行修改的 `sessionNavigation.browser.vitest.test.tsx` 发现两处 fixture 缺少 `adapter` 和 `status`。
- 浏览器使用生产界面组件和模拟 Host IPC。未运行原生 App 或真实 Agent，工作区尚未提交。

## 运行页修订入口

「处理当前待确认修订」由 `ChangeRuntimeRevision.browser.vitest.test.tsx` 验证。方案正文仅在共享 Dialog 中读取，打开及关闭保持零提交，内外操作提交同一持久提案身份，关闭后焦点回到事项行的详情按钮。聊天方案的精确版本和历史锚点由 `DefinitionPlanAnchorReading.browser.vitest.test.tsx` 与 `definitionRevisionNavigation.browser.vitest.test.tsx` 回归。

本版桌面 Chromium 定向回归 21 项通过，包括运行页待确认修订、排队编辑阅读、聊天方案精确版本及历史导航。桌面应用 TypeScript 和 OpenSpec strict 通过。原生验收在工作区 TypeScript 检查处中断，未进入 App。

## 共享阻塞区

「处理当前待确认修订」继续由 `ChangeRuntimeRevision.browser.vitest.test.tsx` 验证；该用例同时读取 WorkRound 和普通交互，验证修订事项行属于同一阻塞外框且仍打开精确审阅。
