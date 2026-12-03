## Why

同一 Turn 中，Change 的目标分支可以在两次 Definition 准备之间推进。Host 为新的工具调用绑定新提交后，Core 将前一次调用的提交当成完成门禁，导致正常分支变化被报告为 Agent 工具故障，并使这次准备无法完成。

## What Changes

- 新调用在目标分支提交变化后完成隔离准备，并向 Agent 明示新旧提交，要求重新读取材料并重拟方案。
- 原请求继续绑定原材料。真正的 Git、隔离准备、持久化和并发冲突继续沿现有边界处理。

## Capabilities

### Added Capabilities

None.

### Modified Capabilities

- `change-definition`：补充统一修订在同一 Turn 内重新准备时的 Agent 可见结果和恢复语义。
