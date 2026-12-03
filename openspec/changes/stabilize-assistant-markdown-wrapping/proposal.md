# 稳定助手回复流式换行

## Why

助手正文应用了全局优化换行样式。段落在流式追加时，浏览器会重新选择已有文字的断行位置，造成可见跳动。

## What Changes

- 助手 Markdown 标题和段落在流式与结算状态中使用普通自动换行。
- 保留 Markdown 结构变化触发的正常重排。

## Capabilities

### Modified Capabilities

- `agent-conversation-presentation`：定义助手正文在追加和结算时的换行行为。

## Impact

变更由现有助手 Markdown 共享样式承载，覆盖使用该样式的助手正文入口。沿用 Current 的增量渲染要求和 active Change 的更新与过程展示边界。
