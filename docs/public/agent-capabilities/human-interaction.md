---
type: Capability
title: 用户交互能力
description: 提供选择题、结构化表单和外部 URL 交互并保留入口结果语义。
tags: [sdable, agent-capabilities]
status: stable
generated:
  by: codex/gpt-6
  at: "2026-12-24T03:23:50Z"
sources:
  - id: sdable-baseline
    resource: "SDable repository at revision 729e4d2c8; apps/desktop/host/src/agent_runtime and apps/desktop/src/features/chat"
    title: SDable Host and UI interaction implementation baseline
  - id: session-interactions
    resource: "../../../openspec/specs/agent-collaboration/session-interactions/spec.md"
    title: Host 统一承接有界交互请求的 Current 行为
  - id: spec-impact-routing
    resource: "../../../openspec/changes/route-change-discussion-by-spec-impact/specs/change-definition/spec.md"
    title: Changes Project Session 按 Spec 影响分流拟议契约
  - id: codex-bottom-pane
    resource: https://github.com/openai/codex/blob/1715e55076737158ba61d43158ede504de6d4ce1/codex-rs/tui/src/bottom_pane/mod.rs
    title: Codex TUI BottomPane
---

[English](../en-US/agent-capabilities/human-interaction.md) · [文档首页](../index.md)

> 下文的协议映射和实测范围以 0.1.0 源码预览为基线。0.2 系列的 Codex、Claude Code、OpenCode 使用 ACP，Cursor 使用实验性本地 SDK。当前连接方式见 [Agent 列表](../../../README.zh-CN.md#接入-agent)。

# 选择题

Agent 需要澄清目标或选择方案时，通过 `sdable_request_user_input` 提交 1–3 个带身份、选项和说明的问题。Human 在底部输入区的选择面板中选择选项或填写自定义答案，工具返回 `answers` 或取消结果。

未绑定 Subject 的 Changes Project Session 中，Human 明确要求落实具体工作后，Agent 检查相关 Current Spec、active Change 与实现。涉及 Requirement 或 Scenario 的变动直接准备完整 Definition Review。行为契约不变时，在当前 Project Workspace 直接修改、验证并提交本任务，保留无关的暂存和工作区内容。影响未明时只澄清缺少的事实。该分流属于拟议 Change。[^spec-impact-routing]

简单方案使用展示的标题和 Description 进行确认，完整 Review 使用专用确认。直接修改使用现有原生权限；发现 Spec 影响时停止提交并转入完整 Review。提交失败时保留现场，明确继续后先读取真实 Git 状态。[^spec-impact-routing]

# 结构化表单

`sdable_request_form` 接收有界平面 `requestedSchema`，支持 string、number、integer、boolean、字符串枚举、必填和有限边界。当前支持 1–12 个字段，不支持嵌套、秘密输入或任意 schema 扩展。

有效提交返回 `action=accept` 与结构化 `content`；拒绝和取消使用对应 action。校验失败保留请求供修改重试，未知字段不会被静默丢弃。

# 外部 URL

`sdable_request_url` 提交消息与 HTTPS URL。Human 显式打开外部浏览器并选择接受、拒绝或取消；打开动作绑定有效 Host 请求身份。`accept` 仅表示 Human 回应，不能证明远端登录、授权或业务成功。

选择题、表单、URL 和操作许可共用非模态底部面板，待回答时临时替换普通输入框。草稿和附件保持挂载，完成或取消后恢复；聊天记录与导航仍可使用。面板内 Escape 取消请求，不捕获其他区域按键。该布局借鉴 Codex 公开 TUI 的 Composer 替换方式，不宣称复刻私有桌面 UI。[^codex-bottom-pane]

# 原生 elicitation

ACP `elicitation/create` 的 form 与 url 模式经 Host 的 `acp_elicitation` 边界登记到同一交互生命周期：请求绑定当前 Session 与活动 Turn，回答按原 RPC 身份返回，超时、断连和迟到回答不会结算另一请求。[^session-interactions]

原生 elicitation 与共享工具复用同一展示和回答边界，但各 Provider 是否声明并正确实现对应模式仍需按实际连接验证。协议夹具和 Host 测试通过不等于真实 Provider 交互已认证。

# Agent 映射

“工具可接入”指已实现的共享通路；真实验证范围单独说明。

| Sdable 能力 | Codex | Claude Code | Cursor | OpenCode |
| --- | --- | --- | --- | --- |
| 选择题 | 同名工具可接入；ACP elicitation 通路已接通，真实交互未逐一验证 | 同名工具可接入；ACP elicitation 通路已接通，真实交互未逐一验证 | 同名工具可接入；ACP elicitation 通路已接通，真实交互未逐一验证 | 同名工具可接入；ACP elicitation 通路已接通，真实交互未逐一验证 |
| 表单 | 同名工具可接入；ACP elicitation form 通路已接通，真实交互未逐一验证 | 同名工具可接入；ACP elicitation form 通路已接通，真实交互未逐一验证 | 同名工具可接入；ACP elicitation form 通路已接通，真实交互未逐一验证 | 同名工具可接入；ACP elicitation form 通路已接通，真实交互未逐一验证 |
| URL | 同名工具可接入；ACP elicitation url 通路已接通，真实交互未逐一验证 | 同名工具可接入；ACP elicitation url 通路已接通，真实交互未逐一验证 | 同名工具可接入；ACP elicitation url 通路已接通，真实交互未逐一验证 | 同名工具可接入；ACP elicitation url 通路已接通，真实交互未逐一验证 |

# 原生兼容边界

不同 Provider 对 elicitation 的模式、schema 和完成通知支持并不相同。Host 按实际连接声明和原载荷校验请求；未声明或不支持的结构明确失败，不静默改写为普通问题，也不把审批或秘密输入降为普通表单。

Provider 特有的选择题、表单或 URL 降级路径按实际连接能力记录。未逐一验证的路径不能计为成功覆盖。

# 实现与验证

共享工具位于 `apps/desktop/host/src/commands/session/agent_user_input.rs` 与
`apps/desktop/host/src/commands/session/agent_interaction/`；Host 实现位于
`apps/desktop/host/src/agent_runtime/capabilities/`，ACP elicitation 位于
`apps/desktop/host/src/agent_runtime/acp_elicitation/`；界面为
`apps/desktop/src/features/chat/AgentInteraction.tsx`、`UserInputPanel.tsx` 和
`ElicitationPanel.tsx`。

既有测试覆盖共享工具生命周期、ACP elicitation 的 schema 校验、超时、断连、URL 完成和迟到回答，以及浏览器交互。历史记录中，真实 Codex 曾通过 ACP/MCP 完成合成表单回答、URL 拒绝与继续执行；该结果属于较早基线，本次 0.1.0 源码预览没有复跑真实 Provider 交互。其他三个 Agent 的真实表单/URL 交互、原生桌面外部浏览器启动仍未逐一验证。

[^codex-bottom-pane]: 固定版本的 BottomPane view_stack、push_user_input_request 与 push_mcp_server_elicitation_request。
[^spec-impact-routing]: 拟议 Requirement「新增 Change 讨论按 Spec 影响直接处理」与「Project Session 直接修改并提交」；验证映射见该 Change 的 coverage，旧分流验证保存在 verification。
[^session-interactions]: Current 规定原生临时交互复用原请求响应边界，并保留真实来源会话。
