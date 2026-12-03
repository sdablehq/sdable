# 副作用活动与正文左对齐

## Why

活动标题使用 6px 横向 padding，活动组内容与单项详情分别叠加 margin 和 padding，原始数据入口还有独立左边距，导致展开越深越偏离正文左边缘。

## What Changes

- 普通工具、SDable 工具、单项、分组及 Plan 内活动的标题和展开容器与正文共享左边缘；Plan 外层同样移除 6px 横向 padding。
- 移除共享详情中原始数据入口的额外缩进；正文与辅助活动继续使用既有主题文字颜色区分。
- 保留类别图标、字段标签、代码与列表的内容格式、键盘折叠、诊断及原始数据。

## Capabilities

### Modified Capabilities

- `agent-conversation-presentation`：细化 Conversation emphasizes prose over auxiliary activity 的共同左边缘规则。

## Impact

修改现有 `src/styles/app.scss`、`src/features/chat/toolDetails.scss` 和 `src/features/chat/assistantPlanActivity.scss`。复用 Current `agent-activity-presentation` 的 Tool details prioritize readable values 及 Shared detail presentation；不改变活动事实、Provider 投影、持久数据或 Core 生命周期。

active `delegate-conversation-history-to-agents` 的过程折叠与恢复、`refine-conversation-feedback` 的问答展示、`unify-application-visual-system` 的主题规则继续适用。本差量只定义辅助活动容器对齐，不另设展示或状态来源，不推广 Current。

本次通过外部开发工具施工。浏览器与源码验证不代表原生 App、真实 Provider、Ready 或 Human Accept。
