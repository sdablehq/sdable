---
type: Architecture
title: Agent 能力模型
description: 以 Sdable 能力为中心通过 ACP 适配不同 Agent 并提供一致交互。
tags: [sdable, agent-capabilities]
status: stable
generated:
  by: codex/gpt-6
  at: "2026-12-24T03:23:50Z"
sources:
  - id: sdable-baseline
    resource: "SDable repository at revision 72b8a8d90; apps/desktop/host/src/agent_runtime and openspec/specs/agent-collaboration"
    title: SDable Host capability implementation and live verification baseline
  - id: session-interactions
    resource: "../../../openspec/specs/agent-collaboration/session-interactions/spec.md"
    title: Host 统一承接有界交互请求的 Current 行为
  - id: turn-surface
    resource: "../../../openspec/specs/agent-collaboration/turn-surface/spec.md"
    title: Host 能力目录由当前执行入口派生的 Current 行为
  - id: provider-protocol
    resource: "../../../openspec/specs/agent-collaboration/provider-protocol/spec.md"
    title: ACP 协议与能力协商的 Current 行为
---

[English](../en-US/agent-capabilities/overview.md) · [文档首页](../index.md)

> 下文的协议映射和实测范围以 0.1.0 源码预览为基线。0.2 系列的 Codex、Claude Code、OpenCode 使用 ACP，Cursor 使用实验性本地 SDK。当前连接方式见 [Agent 列表](../../../README.zh-CN.md#接入-agent)。

# 定义

Sdable 能力由 Host 或 Core 提供，经 Agent 入口调用并由产品界面呈现。Agent 决定何时提出请求；Sdable 决定准入范围、验证结果并维护生命周期。

原生请求与 Sdable 工具是同一能力的不同入口。二者经适配后复用 Host 实现和界面，回答沿原调用返回。这是接入方向；真实 Provider 是否完成逐项验证仍以实际执行证据为准。

# 职责

| 层级 | 职责 |
| --- | --- |
| Core | Project、Change、Definition、Evidence、Ready 和 Human Accept 等领域规则。 |
| Host | Turn 工具准入、交互身份、校验、持久化、取消与恢复。 |
| ACP / Provider | 连接、能力协商及请求与结果映射，不创建第二份产品状态。 |
| Agent | 消费可用工具，提交问题、参数和工作结果。 |
| 共享界面 | 展示 Host 请求并提交 Human 回答，不自行创建授权或完成状态。 |

# 能力分类

| 分类 | Sdable 能力 | 入口或实现 | 说明 |
| --- | --- | --- | --- |
| 用户交互 | 选择题 | `sdable_request_user_input` | [契约与映射](human-interaction.md) |
| 用户交互 | 结构化表单 | `sdable_request_form` | [契约与映射](human-interaction.md) |
| 用户交互 | 外部 URL | `sdable_request_url` | [契约与映射](human-interaction.md) |
| 用户交互 | 原生 elicitation | ACP elicitation → Host broker | [契约与映射](human-interaction.md) |
| 权限与治理 | 操作许可 | ACP permission、内部 Permission | [权限边界](authority.md) |
| 权限与治理 | 领域工具 | 当前准入的领域 handler | [领域边界](authority.md) |
| 发现与接入 | 能力发现 | `sdable_list_capabilities` | [发现契约](integration.md) |
| 发现与接入 | 交互生命周期 | SessionController、共享 broker | [生命周期](integration.md) |

# 支持与版本

Codex、Claude Code、Cursor、OpenCode 共用 ACP/MCP 工具通路。共享代码存在不等于每个 Agent 完成真实交互认证；未完成适配的 Agent 不因目录存在而自动获得支持。

能力事实基线为 Sdable 0.1.0 源码预览快照 `72b8a8d90`，于 2026-12-02 核对并复跑部分真实对端检查。共享工具和 Host 原生 elicitation 入口已经接通；真实 Provider 的逐项交互、历史读取和工具执行仍分别由 Catalog 中的 provider-live 定义和实际执行结果证明。[^sdable-baseline] [^session-interactions] [^turn-surface] [^provider-protocol]

# 真实对端复核

2026-12-02 在源码提交 `72b8a8d90` 上实际执行：

| 路径 | 真实对端 | 结果 |
| --- | --- | --- |
| Agent Turn | Codex：`@agentclientprotocol/codex-acp` 2.6.0、Codex CLI 0.155.0 | 通过；Turn 按 Provider 终态结算 |
| Agent Turn | Claude Code：`@agentclientprotocol/claude-agent-acp` 0.106.0、Claude Code 2.1.329 | 通过；同 owner 正常关闭 |
| Host 重启后续接 | Codex 2.6.0 | 通过；同一 Provider Session 继续对话并回忆首轮 token |
| Host 重启后续接 | Claude 0.106.0 | 通过；同一 Provider Session 继续对话并回忆首轮 token |

当前两端产物都未向 Host 声明可读取的 `session/load` 历史回放能力，`history-read` 保持 unknown。因此本次真实证据只证明 resume-only 续接，不证明历史消息正文回放；“历史恢复”在未声明该能力的对端上不得写成已支持。Cursor 与 OpenCode 未在本轮复跑。

仓外维护版 `@sdable/codex-acp 1.12.0-sdable.1` 仍只声明旧键 `sdable.dev/codex-context-observation`；Host 保留旧键读取，官方 Codex 2.6.0 未声明该键。切换到新键需要该 Connector 的发布者同时发布声明。真实执行结果不等于 Ready、Human Accept 或发布完成。

[^sdable-baseline]: 基线提交 `72b8a8d90`；真实对端版本、命令和未提供能力的边界以本次复验记录为准。
[^session-interactions]: Current 规定 Host 统一承接有界交互请求，并区分原生临时交互与原请求响应边界。
[^turn-surface]: Current 规定 Host 能力目录由当前执行入口派生，工具目标和授权依据来自当前 Host 绑定。
[^provider-protocol]: Current 规定连接层以 ACP 为唯一协议，并按协商结果启用能力。
