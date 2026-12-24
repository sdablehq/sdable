---
type: Integration Policy
title: 能力发现与接入
description: 以真实准入目录和统一生命周期覆盖共享工具及原生 ACP 入口。
tags: [sdable, agent-capabilities]
status: stable
generated:
  by: codex/gpt-6
  at: "2026-12-24T03:23:50Z"
sources:
  - id: sdable-baseline
    resource: "SDable repository at revision 729e4d2c8; apps/desktop/host/src/agent_runtime and openspec/specs/agent-collaboration"
    title: SDable Host capability implementation baseline
  - id: turn-surface
    resource: "../../../openspec/specs/agent-collaboration/turn-surface/spec.md"
    title: Host 能力目录由当前执行入口派生的 Current 行为
  - id: session-interactions
    resource: "../../../openspec/specs/agent-collaboration/session-interactions/spec.md"
    title: 原生临时交互复用原请求响应边界的 Current 行为
---

[English](../en-US/agent-capabilities/integration.md) · [文档首页](../index.md)

> 下文的协议映射和实测范围以 0.1.0 源码预览为基线。0.2 系列的 Codex、Claude Code、OpenCode 使用 ACP，Cursor 使用实验性本地 SDK。当前连接方式见 [Agent 列表](../../../README.zh-CN.md#接入-agent)。

# 能力发现

`sdable_list_capabilities` 从当前 Turn 实际 DynamicTools 派生身份、说明、schema、影响元数据和 ACP/MCP 映射。目录不维护第二份授权名单，不列自身，也不是 Codex 内置工具全集；重复工具身份被拒绝。[^turn-surface]

# Agent 映射

| Sdable 能力 | Codex | Claude Code | Cursor | OpenCode |
| --- | --- | --- | --- | --- |
| 工具目录 | `sdable_list_capabilities` 经 ACP/MCP | 相同工具入口 | 相同工具入口 | 相同工具入口 |
| 原生能力发现 | ACP 协商与 Provider 配置 | ACP 协商与 Provider 配置 | ACP 协商与 Provider 配置 | ACP 协商与 Provider 配置 |
| 工具交互生命周期 | MCP handler → Host broker | 相同通路 | 相同通路 | 相同通路 |
| 原生输入生命周期 | ACP elicitation → Host broker 已接通；真实交互未逐一验证 | ACP elicitation → Host broker 已接通；真实交互未逐一验证 | ACP elicitation → Host broker 已接通；真实交互未逐一验证 | ACP elicitation → Host broker 已接通；真实交互未逐一验证 |

# 交互生命周期

Host 对每个 Session 维护一个绑定活动 Turn 的待处理交互，依据原载荷校验回答，先保存讨论记录再交付结果。保存失败保留请求供重试。ACP elicitation 的 form 与 url 请求经同一 Host 交互边界登记、校验和取消，并按原 RPC 身份返回；迟到的回答不会结算另一个请求。[^session-interactions]

交互在底部暂时替换 Composer，原草稿与附件保持挂载，结束后恢复。界面重新挂载读取同一请求；停止或连接丢失结束等待，重复、跨 Session 和迟到回答被拒绝。Host 重启不自动重放或制造接受。原生接入还须保留 RPC、工具调用和完成通知的关联。

# 接入原则

1. 按 Sdable 能力检索 ACP 和目标 Bridge 的同类入口，优先覆盖既有协议交互。
2. 原生入口与 `sdable_*` 工具适配后复用同一 Host 实现和界面。
3. 完整承接并验证后再声明支持；未展示请求不能静默解释为用户没有回答。
4. 保留选项说明、自定义答案、约束和身份；未知结构明确失败，取消、超时和不支持可区分。
5. 保留领域和权限边界；审批、秘密输入和外部完成状态按各自语义处理。
6. 原生协商成功、语义等价且真实验证后，才能评估隐藏重复共享工具。

# 接入完成标准

分别验证共享工具和原生协议的请求、展示、回应与继续执行；覆盖拒绝、取消、无效 schema、保存失败、停止、断连、超时、迟到结果和界面恢复。协议有完成通知时验证其关联。

源码支持、协议夹具、浏览器测试和真实 Agent 执行分别记录；未执行的验证明确标注。共享实现通过不代表所有 Provider 获得认证。

# 实现边界

`apps/desktop/host/src/agent_runtime/capabilities/catalog.rs` 派生目录，
`capabilities/interaction.rs` 与 `capabilities/interaction_native.rs` 管理交互；
`apps/desktop/host/src/agent_runtime/acp_elicitation/` 处理 ACP elicitation；
`providers/mod.rs` 声明 client capabilities，`acp_transport/` 处理 RPC。
原生 elicitation 已进入 Host 与分发路径；真实 Provider 的 elicitation 兼容仍需逐项验证，不能仅凭能力声明推断支持。

上述原则用于接入评审。新增运行行为仍须先更新对应 OpenSpec delta 和 coverage；文档不直接建立产品行为。

[^turn-surface]: Current 规定目录从当前 Turn 的实际 DynamicTools 派生，不维护第二份授权名单。
[^session-interactions]: Current 规定原生临时交互复用原请求响应边界，并保留真实来源会话。
