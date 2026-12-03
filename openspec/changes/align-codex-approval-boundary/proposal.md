# 对齐 Codex 原生审批边界

状态：Proposed，用户已于 2026-10-03 授权按本方案在独立工作树实施。原目标实现及证据已形成；用户于 2026-10-04 授权保留既有诊断测试失败并合并。未推广 Current，未发生 Definition 确认、Human Accept 或发布。

完整设计见 [design.md](design.md)，实施清单见 [tasks.md](tasks.md)，场景与证据计划见 [coverage.md](coverage.md)，实施与验证记录见 [verification.md](verification.md)。

## Why

权限选择器已在 51c0e081c 对齐共享组件，但运行时仍把 ACP 权限请求压成标题和布尔值，丢失操作、选项与授权范围；读循环同步等待回答，后台请求又依赖当前会话界面才能被发现。当前 staged codex-acp 1.12.0 的模式映射还会把 requestApproval 配成 auto_review。

原始调查见 [权限审计](../align-permission-mode-selector/permission-audit.md)。本方案以 Codex 原生执行与审批语义、ACP v1 已暴露的能力为依据，在现有责任边界修复接入，不建立 SDable 审批引擎。

## What Changes

- 正确映射 requestApproval、approveForMe、fullAccess，验证新建和恢复 Session 后实际用于 Turn 的原生配置。
- **BREAKING** 删除“权限请求 → bool → 第一个 allow_once/reject_once”的生产路径，完整保留 ACP toolCall、options、明确的 selected optionId 或 cancelled。
- **BREAKING** fullAccess 通过原生模式生效；取消 Host 对所有剩余请求的无条件放行。原生仍发出的 Human 请求须按原选项处理，已有精确 SDable MCP 工具准入例外保持在所属边界。
- ACP 读循环只分发请求，不等待 Human；同一 Turn 的不同原生权限请求各自保留，取消、结束和断连清退原请求。
- 从 Host 的活请求投影所属项目行、父会话行及原请求面板；导航不回答请求，不抢焦点，不扫描未打开 Project 的历史数据库。
- 自动审核拒绝保留原生理由、状态和失败语义。精确重试仅在实际 connector 暴露并验证原生能力时启用；不合成批准标记、不自动改模式、不把拒绝改成待批准。
- 复用现有持久 Human 回答；新数据保存精确请求与选项，旧标题／action 记录经所属版本迁移保留为不可执行历史，不反推原授权范围。
- 澄清原生文件／网络授权与 SDable Project、Workspace、角色、ToolGateway、Definition、Ready、Accept 权威的区别。

## 推荐评审决定

1. 采用现有 ACP Host 与受管子 Session，不为本项迁移到 Codex app-server 直连或启用 Codex 原生 subagents。
2. 采用原生三档语义：请求批准和帮我批准的常规 sandbox 相同，区别在 reviewer；全权访问也不能让 Host 代答所有其他协议的 Human 请求。
3. 原生请求可以按其明确范围申请环境访问。批准外部路径或网络访问不会把资源纳入 SDable 托管 Workspace，也不授予 SDable 账号或治理工具权限；替换旧 Spec 中把这些层次混写的表述。
4. 本轮必要交付为模式、请求、可发现性、失败恢复和历史闭环。当前没有证明 ACP 支持原生 denied-action 精确重试，交付须明确能力缺失；该入口以能力核验结论决定接通或保留不可用，不以自造协议补齐。

用户已授权上述施工范围；工程实现不替代 SDable 的 Definition 确认或 Human Accept。

## Impact

直接 delta：agent-intent-configuration、agent-connection、agent-subagents、agent-tool-access、agent-conversation-presentation、agent-conversation。

复用不改其权限：agent-input-presentation 的下一 Turn 快照、storage-compatibility 的版本和原子升级、error-reporting 的稳定错误身份、现有 ToolGateway 与 Evidence Review 角色准入。

相关 active Change：

- align-permission-mode-selector：保留已有下拉框及下一 Turn 语义。
- delegate-conversation-history-to-agents：以其 ACP/历史职责划分为合并基线，不恢复本地完整 Transcript、不恢复历史执行。
- group-evidence-review-sessions / align-evidence-review-contract：展示关联不等于真实父子控制；Reviewer 原生只读隔离的已知问题独立保留。
- fix-project-session-read-scope：全局提示只读活运行时索引，不恢复全局打开或扫描所有 Project Session Store 的路径。

同名 MODIFIED Requirement 合并时保留各 active Change 已有 Scenario，由同一实施 owner 合成完整 Requirement；本轮不推广 Current、不归档其他 Change。

## Non-goals

不新增授权 Agent、审批队列服务、审批账本、运行状态机、用户可配置审批规则或 OS 通知系统。不更换委派模型，不扩展委派层级，不修复独立的 Reviewer 原生 sandbox 隔离，不承诺 ACP 尚未暴露的 Codex UI 能力，不复制 Codex 自动审核熔断器，不以 Host 重启自动恢复执行或审批。

## OpenCode 适配修订（2026-10-07）

本 Change 的权限映射边界同时修正 OpenCode 将主 Agent 名称当作权限模式的问题，保留原生及 oh-my-openagent 当前主 Agent，只声明已有真实映射的审批意图。问题清单、协议依据、最小方案与验证范围见 [OpenCode 适配修订](opencode-adaptation.md)。
