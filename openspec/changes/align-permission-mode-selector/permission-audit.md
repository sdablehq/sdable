# 权限请求链路检查 — 2026-10-03

本记录对应用户随选择器修复提出的只读诊断，不授权修改权限策略。证据来自当前仓库与本地 staged `@agentclientprotocol/codex-acp` 1.12.0；未确认已安装、正在运行的 App 实际选择了哪个 connector，也未执行真实 Provider 越权操作。

## 已接通的普通主／子 Session 链路

1. 普通根 Session 与受管子 Session 共用 `src-tauri/src/commands/agent_turn_execution.rs` 中的 residual-permission handler。`RequestApproval` 与 `ApproveForMe` 将 Provider 剩余的人工请求交给 Human；`FullAccess` 直接允许。Evidence Review 是单独受限角色，其新权限请求直接拒绝，见 `agent_runtime/capabilities/session_profile.rs` 与 `agent_runtime/permission.rs`。
2. `commands/subagents.rs` 从已接纳的父源 Turn 复制权限模式。Composer 的后续选择只影响以后提交的 Turn，不能改变正在等待的子 Turn。父 Turn 正常结束后，活动子任务继续；停止父／子则清退对应待处理交互。
3. `SessionController::request_permission` 按原 Session／Turn 建立请求。`pending_interaction_for_family` 从根与其直接子会话中选取最早的有效请求；`respond_agent_interaction` 校验父子关系，再用原子 Session 身份回传回答。
4. `AgentInteraction` 每 750 ms 查询当前显示的父会话；`ProjectEntry` 把活动子任务计入父交互区的 active 判断。因此父自身结束、子任务仍运行时，审批区继续可用。`sdable_wait_subagents` 也会返回待处理子请求，并提前结束等待；父子普通消息不能授予权限。
5. 待处理请求在 Host 进程内存中保存。Host 每 250 ms 检查源 Turn 是否结束，没有累计等待期限。界面刷新／切换后可重新查询；Host 进程重启不会凭持久化记录重新构造活的审批。迟到回答会被拒绝。
6. SDable 在 `agent_runtime/providers/codex.rs` 显式关闭 Codex 原生 multi-agent 功能。通过 `sdable_create_subagent` 建立的受管子会话，与 Codex 自己的原生 subagents 是两条不同执行路径。

只有 Provider 实际发出 `session/request_permission` 才进入上述批准链路。普通工具返回的 Permission denied、系统权限错误或自动审核拒绝，不会仅凭错误文案自动变成可批准请求。这里的权限回答也不等于 Change 生命周期中的 Human Accept。

## 问题清单与责任边界

| 问题 | 触发条件与证据 | 影响及责任边界 |
| --- | --- | --- |
| staged codex-acp 1.12.0 下，“请求批准”可能实际使用自动审核 | `providers/codex.rs` 把 requestApproval、approveForMe 都映射为原生 `agent`。connector 的 `AgentMode.Agent` 指定 `approvalsReviewer: auto_review`，`sendPrompt` 在每次 Turn 显式传入该值。其人工审核模式是 `read-only`，但该 ID 的 sandbox 实际为 workspace-write。隔离执行本地 AgentMode 声明确认了这张映射表。 | UI 两种意图没有被当前 staged connector 严格区分，且 Turn 参数会覆盖启动配置中的 reviewer 意图。责任属于 Provider mapping，修改时须同时处理相应 Current 合约；本次未修改。 |
| 进入审批面板前丢失操作细节与授权范围 | `acp_transport.rs` 仅把 `/params/toolCall/title` 复制进 `AgentPermissionRequest`；`session_controller.rs`、交互 payload 与 `ElicitationPanel` 也只携带标题。Codex 提供的命令、cwd、路径、权限内容和原因在其他字段中。额外权限可能只显示 “Additional sandbox permissions”。 | 请求可以到达 Human，但批准面板缺乏精确操作与范围。允许操作会选第一个原生 allow_once；当前 connector 的额外权限项中，该选项表示授权整个 Turn，UI 没有区分。责任属于 ACP 权限合约及 Host/UI 投影。 |
| 后台待审批可能长时间只显示运行中 | `AgentInteraction` 只查询当前渲染的根会话族。`ProjectSessionRail` 消费运行、未读、错误等事实，没有 pending-interaction 投影；子行还固定传入 unread=0。Host 在 Turn 活跃期间没有等待期限。 | Human 查看其他根会话、只读子详情或其他工作区时，可能直到返回父会话才发现需要批准。这是可发现性和推进问题，并非请求身份丢失；外部 Provider 是否自行终止另由 Provider 决定。责任属于 Host attention 投影与 Session 呈现。 |
| 自动审核拒绝没有专门接通的 Human 重试批准入口 | Codex 自动审核事件映射为 `SessionActivityKind::ApprovalReview`；只有真正的 `session/request_permission` 建立 pending permission。在已检查的 Host/UI 链路中，没有自动拒绝转人工请求的规则，也没有原生 denied-action retry approval 命令入口。 | 被拒绝的操作可能只作为工具／审核失败返回，依赖 Agent 汇报和之后明确授权的流程，不能保证自动出现批准卡。不得把拒绝改写为用户批准或绕过审核策略。责任属于 Provider 审批接入。 |

前两项同时影响普通主会话与受管子会话；第三项在其所属父会话不可见时影响两者。Evidence Review 拒绝新权限属于明确角色上界，不能归为审批桥丢失。原生模式协商缺失或失败会在 prompt 前拒绝并允许显式重试，也不属于无限挂起的批准请求。

## 与原生 Codex 的对照

官方 [Subagents 文档](https://learn.chatgpt.com/docs/agent-configuration/subagents#approvals-and-sandbox-controls) 说明：子 Agent 继承父级 sandbox／permission 设置；交互式 CLI 可以把未激活线程的请求显示在当前界面，标注来源，允许进入来源线程后批准／拒绝。非交互路径或无法发起新审批时，操作失败并把错误返回父流程。App／IDE 的继承行为有文档依据，本次没有操作已安装客户端来验证其具体 UI。

官方 [Auto-review 文档](https://learn.chatgpt.com/docs/sandboxing/auto-review#denials-and-failure-behavior) 说明：拒绝及理由返回 Agent，要求改用实质更安全的方案或停下询问用户。当前开源 TUI 还提供 `/approve`，可对某个已拒绝操作授权一次精确重试；重试仍经过审核，不能覆盖不可由用户豁免的策略。这不能证明使用 ACP 的 SDable 已自动获得相同入口。

## 验证边界

- 仓库与 staged connector 源码检查，以及本地纯 AgentMode 声明的隔离求值，证明映射差异。
- 既有父子浏览器 fixture 验证两个子请求依次呈现，以及 accept／decline 通过父入口回传请求身份；Host 为 fixture。
- Rust 既有契约用例覆盖来源身份、父结束、取消和迟到回答；本次阅读了这些用例，未执行 Rust 或真实 Provider 的权限场景。
- 未声明原生 App、真实主／子 Agent 权限升级或 Human Accept 已验证。
