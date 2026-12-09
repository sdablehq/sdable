## Why

绑定 Change 的普通 Session 已可创建 Project 方案，但项目创建指引只在 Changes 总览装入。单方案的拆分建议还分散在不同工作流的工具描述中。用户说「给我出个计划」时，是否发现另一条可行路径取决于 Agent 先读到哪个工具。

## What Changes

在 `agent-collaboration/turn-surface` 增加本轮能力与提示的集合匹配，以及明确计划请求的选路行为。首批登记 Plan、Initiative 和两者组合三段指引。使用现有 Project 方案、专项草稿、送审和 Human 确认入口。

关联基线为本能力的「受管工具和视图按声明成员确定适用性」「会话装配使用权威环境并保持调用准入」「专项工具以草稿和直接前序决定本次 Plan 创建依据」。衔接 replace-session-groups-with-features 的工具与视图声明，以及 route-change-discussion-by-spec-impact 的总览实施分流。方案材料仍按 change-definition/fixed-material 与 change-definition/project-plans 编写、校验和登记。