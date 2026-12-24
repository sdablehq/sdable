---
type: Capability
title: 权限与治理能力
description: 在共享 Agent 接入中保留操作许可与领域治理的权威边界。
tags: [sdable, agent-capabilities]
status: stable
generated:
  by: codex/gpt-6
  at: "2026-12-24T03:23:50Z"
sources:
  - id: sdable-baseline
    resource: "SDable repository at revision 729e4d2c8; apps/desktop/host/src/agent_runtime and openspec/specs/agent-collaboration"
    title: SDable Host capability implementation baseline
  - id: provider-protocol
    resource: "../../../openspec/specs/agent-collaboration/provider-protocol/spec.md"
    title: Provider permission 与能力协商的 Current 行为
  - id: session-interactions
    resource: "../../../openspec/specs/agent-collaboration/session-interactions/spec.md"
    title: Host 统一承接有界交互请求的 Current 行为
---

[English](../en-US/agent-capabilities/authority.md) · [文档首页](../index.md)

> 下文的协议映射和实测范围以 0.1.0 源码预览为基线。0.2 系列的 Codex、Claude Code、OpenCode 使用 ACP，Cursor 使用实验性本地 SDK。当前连接方式见 [Agent 列表](../../../README.zh-CN.md#接入-agent)。

# 操作许可

Sdable 承接 ACP `session/request_permission`，按现有策略决定本次操作是否允许。需要 Human 回应时使用共享 Permission 交互。协议回复选择 `allow_once` 或 `reject_once`；缺少对应选项则取消，不创建永久许可。

普通问答或表单不能扩大沙箱、授予文件权限或确认 Definition。原生 elicitation 表达工具审批时，必须保留审批语义。

# 领域工具

上下文、Definition、Preview、Capture、Settings 等工具按当前 Session/Turn 的条件准入。能力层复用原 handler 并将其纳入目录，不将领域规则搬入 Provider。

工具可用不等于操作已授权。目录、Agent 回答和测试成功不能替代 Core 校验或专用 Human 确认。

# Agent 映射

| Sdable 能力 | Codex | Claude Code | Cursor | OpenCode |
| --- | --- | --- | --- | --- |
| 操作许可 | ACP permission → Host 策略与 Permission | 相同 ACP 入口和策略 | 相同 ACP 入口和策略 | 相同 ACP 入口和策略 |
| 领域工具 | 准入工具 → ACP/MCP → 原 handler | 相同工具通路 | 相同工具通路 | 相同工具通路 |
| Definition / Accept 权威 | Sdable Core 与 Human | Sdable Core 与 Human | Sdable Core 与 Human | Sdable Core 与 Human |

共有协议实现不保证各 Agent 的每种审批样式均已适配。永久批准和 Provider 自有产品生命周期不能作为兼容回退。

# 实现与验证

`apps/desktop/host/src/agent_runtime/acp_transport/` 处理 permission 和协议回复，
`apps/desktop/host/src/agent_runtime/permission.rs` 保留策略，
`capabilities/interaction.rs` 与 `capabilities/interaction_permission.rs` 承接需要 Human 的交互。领域工具沿用
`apps/desktop/host/src/commands/session/agent_turn_tools/` 等装配点。

既有 permission 和生命周期测试覆盖一次性回复与隔离。Provider 特有的表单或 URL 降级路径按实际连接能力记录；未逐一验证的路径不能计为成功覆盖，缺口见[用户交互](human-interaction.md)。[^provider-protocol] [^session-interactions]

[^provider-protocol]: Current 规定 Provider permission 映射在提示前协商，未声明的能力明确失败。
[^session-interactions]: Current 规定 Host 统一承接有界交互请求并保留原来源会话。
