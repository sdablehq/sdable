## Why

切换连接或关闭 Agent 后，项目只剩提交锚点，用户无法继续阅读对话。第一阶段让已保存的经历可以独立查阅。

## What Changes

- 随项目持久化可见消息、图片和已保存的流式进度。
- 原绑定仅补齐实际可读的缺口，已保存内容可离线读取。
- 交付、授权和审核仍取自独立事实。保留现有队列、引导和配置。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- agent-collaboration/session-history
- agent-collaboration/provider-sessions
- agent-collaboration/turn-admission
- agent-collaboration/turn-settlement
- agent-collaboration/delegated-sessions

## Impact

涉及项目存储升级、会话准入、流式投影、重开和恢复提示。普通讨论不增加可见空间或工作树。
