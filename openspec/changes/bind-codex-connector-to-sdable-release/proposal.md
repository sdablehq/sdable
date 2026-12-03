# 统一受管连接器的官方目录与更新流程

状态：Proposed，2026-10-07。本轮按已确认方案整理 Spec、设计、任务和 coverage；运行实现、npm 发布与 Current 推广尚未执行。沿用原 Change 标识，历史实现和实际验证保留在 [验证记录](verification.md)，不视为本轮新增行为已经接通。

## Why

Codex 与 Claude Code 已共用 Connector 候选、npm 安装和原子发布边界，但支持来源仍要求用户填写，候选保存在界面局部状态，安装复核还绑定整份目录摘要。用户因此承担来源维护，关闭页面会丢失候选，另一 Agent 的目录更新也会使本次安装失效。

这些问题归属 Connector 的目录消费和维护边界。SDable 构建 Codex 派生包、验证并引用 Claude 上游包的差异只影响制品生产；用户应通过同一套检查、提示和显式安装流程获得更新。

## What Changes

- 使用数据包 `@sdable/connector-catalog` 承载同一个官方支持目录，独立版本化；首版只消费 `stable` 标签。Host 先解析精确目录版本与完整性，再读取归档中的 JSON，不安装或执行目录包。
- Codex 使用 SDable 发布的 `@sdable/codex-acp`；Claude Code 使用经验证的 `@agentclientprotocol/claude-agent-acp` 上游原包。目录固定各自精确版本、完整性、更新说明与真实支持证据，不跟随上游 latest 自动纳入。
- 从 [统一应用配置](../unify-application-configuration/proposal.md) 注入目录包、标签、Registry 和检查间隔。production 使用官方 npm；test 使用准备好的本机 Registry，两者消费同一目录协议。
- Host 在启动后及运行期间定期检查，默认六小时；进入 Settings 时过期则刷新，并保留手动检查。Host 持有结果，按 Agent 隔离候选、进度和错误；所有界面只读投影。
- 安装仍须 Human 确认目标。安装前及原子提交前复核所选 Agent 条目、当前客户端与材料；其他 Agent 条目变化不使该候选失效。忙碌拒绝、失败保留和重启恢复沿用现有 owner。
- 删除手填来源、最近来源选择、`packaged` bootstrap 及界面候选选择流程；历史来源退出运行选择，安装出处和既有事实原字节保留。
- 制品验证与远端回读通过后发布新版本目录，再推进 stable；失败与结果未知均如实处理。仓库只登记公开发布归属，真实权限由 npm 组织及发布工作流管理。
- Steering 按 `acp-steering-9529e590d06f` 两个冻结 Requirement 对齐：Host 使用当前存活 ACP 连接声明、适用安全空闲契约与实际制品身份及完整性启用能力；精确 Host／客户端版本证据只表述验证范围与审计事实，不再作为能力授权门禁。安装、目录和发布的材料与适用证据复核保持各自责任。

本次仅对齐仓库中的前序差量，不表示本 Change 的 Core Definition 已受管修订或确认，不推广 Current，也不将历史执行结果视为新规则已验证。

## Capabilities

### Modified Capabilities

- `agent-connection`：完整修改「唯一下一步动作由分层事实推导」「连接组件维护按 Agent 隔离并先探测更新」，保留全部 Current Scenario；修订既有独立发布差量，新增统一 npm 目录及 Host 检查行为。
- `release-verification`：新增连接器目录的发布顺序、两类制品归属、失败恢复和稳定标签确认要求；复用现有发布编排，不新建通用发布平台。

### New Capabilities

无新能力名。目录数据包具有独立发布身份，但不新增连接生命周期、组件类型或 Agent 运行时。

## Impact

- 未来实现涉及 `agent_connectors`、连接命令与状态投影、Settings/首次引导/失败入口、目录数据包及既有发布工具；有限批次与文件 owner 见 [tasks](tasks.md)。
- 与统一应用配置 Change 同步撤销“显式 HTTPS → 来源记忆 → 默认目录”及 production packaged bootstrap 的 Proposed 规则；配置层负责解析注入，Connector 负责检查、候选与安装。
- Current `managed-component-delivery` 仍只拥有 Preview/Tilt 的交付生命周期；Native ACP Agent 不进入 npm Connector 流程，外部 Agent 客户端仍由用户管理。
- 本轮只组织 OpenSpec 文档，不改代码、运行配置、包版本或发布权限，不执行公开发布。文档 commit 不表示 Ready、Human Accept 或 Release。

## 2026-10-26 Current 语义收口

本 Change 的环境预检、最低版本准入和失败资格陈述已按 [agent-connection Current](../../specs/agent-connection/spec.md) 精确收口：配置输入直接尝试，必要入口显式发现，当次诊断报告而非执行资格。真实 ACP、认证和模型期限，以及本 Change 其余未完成事项与原证据保持原边界；本 Change 未归档。Connector 的 6 小时远端候选更新属于原维护业务，未撤销。
