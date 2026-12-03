# Scenario coverage

| Proposed Scenario | 可执行验证 |
| --- | --- |
| 追加文字和结算时保持前文断行 | `apps/desktop/src/features/chat/AssistantMarkdown.browser.vitest.test.tsx` 的 `readable streaming text keeps its line breaks and survives completion without a preparation notice`，使用真实聊天组件和生产样式检查追加及结算前后的文字位置和换行策略。 |

Current Scenario coverage 继续由 Catalog 校验。

## 验证结果

- OpenSpec strict 校验通过。Current Catalog 的「流式 Markdown 只重渲染活动尾块」四条 Scenario 均保留 `markdown-rendering` 关联。
- 修复前，Chromium 聊天组件回归在标题和段落读到 `pretty`。修复后，`AssistantMarkdown` 与 `AssistantMarkdownWindow` 浏览器测试 27/27 通过，新增断言覆盖追加、结算、文字位置和计算样式。TypeScript 检查覆盖 12 个项目，全部通过。
- 本机 WKWebView 的最小对照在 310px 处复现追加一个汉字使原有正文跨行。普通换行下同一前文的坐标保持一致。该对照未运行完整桌面应用或真实 Provider。
- 扩展表格回归 11/12 通过。唯一失败为 `MarkdownTable.browser.vitest.test.tsx:215` 的表头 `textContent` 比较，使用 HEAD 样式也出现相同的换行字符差异。
