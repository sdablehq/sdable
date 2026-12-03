# 修复批量上下文工具的分支输入声明

## Why

批量读取在 Host 中接收对象数组，但真实 Codex 代码模式把工具的材料分支投影为 `requests: Array<string>`。Agent 按该类型逐项序列化后，Host 报 `expected struct MaterialReadRequest`；同一调用改用对象数组后成功。根因位于工具 schema 的分支表达：顶层有完整 `items`，`oneOf` 分支只重复 `type: array`，让按分支生成类型的消费者看不到项结构。

## What Changes

- 批量工具的每个操作分支完整声明其字段类型、数组项和边界，顶层与分支复用同一属性定义。
- 保留对象数组请求、精确版本、只读 Session 范围、分页和非法参数拒绝语义。
- 用现有 MCP stdio 集成测试覆盖实际目录声明、字符串项拒绝和对象项重试，并运行真实 Codex ACP 批量读取验证。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `agent-collaboration/context-materials`：承接原 `agent-tool-access` 的完整同名条款，补充批量工具分支声明与真实输入契约的一致性。

## Impact

仅修改批量工具声明和相关契约测试，不改变 Core 材料模型或 Provider 协议。现有 `delegate-conversation-history-to-agents` 的工具发现与恢复 delta 保持有效。本次是外部工程修复，不建立 SDable Definition 确认、Ready、Human Accept 或发布事实。
