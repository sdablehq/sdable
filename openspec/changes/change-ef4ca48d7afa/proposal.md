## Why

init 的 e59372d7f 将 Codex 原生待答 RPC 的 Turn 生命周期错误应用到了立即返回的持久异步问题。真实 Codex 会话证明，已结束 Turn 的 request_user_input_async 问题仍能回答，并通过后续用户输入继续。

## What Changes

- 根据生产入口及 owner 区分生命周期：原生同步问题、审批及 elicitation 随原执行失效；立即返回的持久异步问题跨完成、中断、重载保持可答。
- 普通会话不因 Turn 结束生成 blocker，问题继续以同一 Modal 身份提供入口。
- 普通异步回答只有发送动作，自动使用来源 Session 的消息队列：运行中 steering，空闲时后续 Turn，稳定去重和失败恢复。
- 异步问题关闭、跳过和 Escape 仅收起，可再次打开；原生取消继续遵守原 callback。
- 保留专用 Definition、Human Accept、WorkRound blocker 的治理 owner。Codex plan implementation 的后续执行意图不能代替 Sdable 的专用确认。
- 同步此前受影响的 active delta；本 Change 未经收口不推广 Current。

## Impact

agent-tool-access、agent-conversation-presentation；SessionController、消息队列及 Composer。无新增持久字段、格式、数据库版本或平行交互机制。旧记录的原 Turn 仍为来源事实，恢复可答性不复活任何原生等待。
