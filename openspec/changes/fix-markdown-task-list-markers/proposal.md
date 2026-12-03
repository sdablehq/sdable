# 修复 Markdown 任务列表的重复标记

## Why

Tasks 审阅、Change 详情和普通聊天正文把 GFM 任务项同时显示为圆点与方框。实际解析只生成一个带 disabled checkbox 的 li；共享展示缺少任务项样式，浏览器仍绘制普通列表标记。部分详情容器的通用 li/input 样式还会影响任务项布局和方框尺寸。

## What Changes

- 文档与聊天入口共用任务列表样式，每个任务项只显示原文对应的只读方框。
- 为方框保留独立空间，使长正文、松散列表中的段落和嵌套内容正确对齐。
- 保留普通列表标记、原文编号、层级、代码与勾选状态；内容更新或重新打开时继续按来源文档投影。
- 用真实共享组件和生产样式的浏览器回归验证，而非只断言 CSS 源码。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `application-visual-system`：新增共享 Markdown 任务列表的只读展示要求。

## Impact

责任边界为 components/ui 的 Markdown 任务项样式，以及 MarkdownView、AssistantMarkdown 的样式接入。解析、Provider 历史、权威 Markdown、Core 生命周期和 Human Accept 保持既有语义。

Current 的 change-definition「Description 与 OpenSpec 分区展示」、agent-conversation-presentation「Markdown 外链保留应用界面」继续适用。active `unify-domain-content-rendering` 的共同文档正文与 `unify-application-visual-system` 的主题规则继续复用，本差量不修改它们的 Requirement。

本次使用外部开发工具施工；浏览器 fixture 不等于原生 App、真实 Provider 或 Human Accept，不据此推广 Current。
