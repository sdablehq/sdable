## Why

已有 Rust 驱动委托覆盖正常路径。准备与写入之间的连接更换、旧轮追加和未确认释放仍需可验证的原始归属。现有第三驱动通过专用分支接入，不能证明另一已登记驱动可复用同一条路径。

## What Changes

在 [Agent 协作](../../specs/agent-collaboration/context.yaml) 的 agent-collaboration/provider-protocol 中细化「本地 Agent 按执行绑定选择正式接入路径」。依据[冻结审计](../../../docs/plans/agent-contexts/provider-driver-parity.md)，只补本次驱动选择、操作身份、原生回执和释放结果。对已等价实现补反例验证。使用既有 08 获取及释放责任、10 的原生身份、12 的单一队列。

## Impact

涉及桌面 Rust Host 的驱动边界、紧邻的调用方与验证。保留 Codex、Claude Code 上游连接器、OpenCode、自定义 ACP 与 Cursor SDK。保留 05 客户端、07 选项事实、原权限、工作区、通知、历史及存储。Orca 仅作行为参考，不增加产品 TypeScript 或线上对照流量。
