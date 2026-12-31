## Why

Agent 取消一条审批时，读帧器只查找原生提问。未协商提问能力的连接甚至会跳过取消分支，用户仍可能批准已撤回的操作。另一个问题出现在轮首通知去重。两个来源恰好使用同一版本号时，已随轮首交付的材料可能挡住工具结束时另一来源的有效通知。

## What Changes

- 同一连接的审批与提问共享对端未决请求编号的约束。收到取消时只撤销原交互，保留同号的本地请求和替换连接的交互。
- 以来源字段和版本共同识别已交付的通知，保留每轮的查询令牌与时机检查。
- 通过本机管道、TCP、临时文件和隔离会话库验证审批、回执、通知和委派归属。保持现有 MCP 业务准入与工具调用身份。

## Proven

沿用 [Rust 读帧器](../../../apps/desktop/host/src/agent_runtime/acp_transport/readers.rs) 的消息方向判定，以及[权限注册表](../../../apps/desktop/host/src/agent_runtime/acp_permission.rs)原有的单次结算。参照[双向协作的五项验收](../../../docs/plans/agent-contexts/collaboration.md)检查旧连接、回复丢失和跨轮迟到。

## Impact

修改 agent-collaboration/session-interactions 的临时请求场景。工具结果与委派沿用现行规格，通知去重遵循 add-agent-notifications 中按来源交付的约定。不增加运行依赖、持久化结构、权限选项或业务重试。
