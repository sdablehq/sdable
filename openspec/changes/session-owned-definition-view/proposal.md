# 按会话持久记录展示方案入口

## Why

执行会话可以登记 Definition 修订，但现有方案按钮依赖阶段或旧候选记录，导致已登记提案在来源会话中缺少固定入口，跨阶段历史读取也会中断。

## What Changes

- 方案入口与历史读取统一采用当前 Project 和 Session 的持久记录。首次登记后显示入口，阶段转换和重启继续读取同一历史。
- 删除总体讨论和 Draft 的预挂空入口以及主聊天的修订读取阶段限制。复用 group 装配、持久交互和既有发布。
- 保留阶段相关的工具准入、Human 确认及恢复契约。

## Capabilities

### Modified Capabilities

- `agent-conversation-presentation`：方案入口、精确版本与来源会话。
- `agent-tool-access`：视图业务事实与工具装配分别解析。
