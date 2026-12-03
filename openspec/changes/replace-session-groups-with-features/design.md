# 会话功能的职责与替换边界

## 一次委派中的三种决定

| 概念 | 权威事实或来源 | 消费者与生命周期 |
| --- | --- | --- |
| SessionFeature | Host 声明 Subagents 的工具身份和 subsessions 视图身份。工具按角色、场景、Stage、适配器和实际配置选取；视图按会话已有业务记录选取 | Turn 装配查询工具，导航查询视图，两条读取路径共享成员声明。功能身份不需要持久化，也不需要由 Agent 传入 |
| SessionRoleContract / RoleGrant | Host 从持久化的评审触发和父子关系派生 Reviewer、Delegated 或 Root，再使用角色声明的操作上限。Managed delegation 还取决于适配器 | 工具装配、操作 schema 和领域准入。例如 Root 可管理子 Agent，Delegated 可向父会话回报。角色契约 revision 仍绑定到原有输入快照 |
| TurnSurface | Host 在一次 Turn 的工具处理函数实际建好后，使用该 Turn ID、角色契约 revision、实际工具身份、执行边界与审批策略生成不可变声明 | Provider 会话参数、权限请求关联及提示装配共同使用。新 Turn 重建，旧调用受当前准入拒绝；AgentInput 继续承载模型输入，沙箱执行归 Provider |

第一次委派前，Root 可有创建工具而没有子会话阅读入口。已建立子会话后，导航可提供阅读入口，包括没有活动 Turn 时。打开该视图不会启动或恢复委派。方案同理：没有可见材料时可先获得创建工具；写资格失效后已有合法材料仍可阅读。批准工具使用、确认 Definition、接受 Change 分别由原责任方处理。

## 声明、解析与失败

在[现有 Host 声明](../../../apps/desktop/host/src/agent_runtime/capabilities/session_features.rs)的位置替换 group 装配。工具绑定沿用 SdableTool、ToolName 与已有处理函数；视图沿用 SessionViewId，与前端已知槽位直接对接。每种入口只读取其需要的事实。Preview 和 ProjectServices 的共同 Preview 配置条件在相应声明处可见；成员还保有各自的 Settings 或 Running／Ready 条件。ContextAccess 的目录发现和上下文读取也分别判断，所以 Reviewer 可以发现本轮工具，同时保持固定复核输入。

功能成员只有稳定身份及适用条件。沿用现有声明完整性约束：遗漏或无效引用会导致发布面与声明不一致，应在声明装配边界拒绝；相同身份的相同定义只建立一次入口，冲突定义明确报错。依赖某个事实的入口在该事实读取失败时保留诊断。已知可读视图按原契约保留；显式重试只重读同一会话。实际调用仍使用原 Session、Turn、Stage 与领域处理函数判断资格。实现应复用这些约束，避免在导航或每次工具调用上增加全局扫描。

[工具装配](../../../apps/desktop/host/src/commands/session/agent_turn_tools/mod.rs) · [会话导航](../../../apps/desktop/host/src/commands/change/evidence/evidence_review_projection/mod.rs) · [Turn 构造](../../../apps/desktop/host/src/commands/session/agent_turn_execution/mod.rs) · [角色与审批声明](../../../apps/desktop/host/src/agent_runtime/capabilities/session_profile.rs)

## 相关 active Change 的合并次序

| 相关变更 | 本提案采用的边界 |
| --- | --- |
| [移除会话错误历史](../remove-session-error-history/proposal.md) | Current 仍列三个视图，已有差量替换成方案与子会话两个视图。本提案按两视图目标撰写，保留纯错误历史、跨 Turn、隔离、读取恢复和可访问性场景 |
| [会话方案视图](../session-owned-definition-view/proposal.md) 及 [直接提交项目方案](../submit-project-plans-directly/proposal.md) | 工具与视图独立解析。项目方案按当前 Session 的有效展示关联读取 Project 已登记版本；Change 修订按来源 Session 读取已登记提案。方案 owner 决定成员可见性、最新版本和确认资格。迁移不改方案存储、写入或关联流程 |
| [Agent 会话历史读取](../delegate-conversation-history-to-agents/proposal.md) | 沿用 Current 的简明能力目录及按名称读契约，并纳入 active 差量的恢复期间发现、结束后继续、按请求读取最新目录三个场景 |
| [暂缓首版 Preview](../defer-preview-first-release/proposal.md) | 迁移功能归属时覆盖两种配置条件；首版暂缓范围及 live 验证边界由该 Change 管理 |

本提案以当前 Current 为应用起点。若上述任一 Change 先推广，须先将本差量重定基到新 Current：已完成的删除不重复应用，已新增的两视图 Requirement 转为 MODIFIED，再合并实际改动。若本提案先推广，同次收口须协调其他仍活跃的差量、任务与 coverage，使后续推广无法恢复旧装配、第三种视图或旧方案所有权。本轮不改动其他 Change 文件。

## 如何认定 group 已退出

1. 在会话功能注册和消费链内清查 `Group`、`ResolvedGroups`、`group!`、`resolve_groups`、旧注册表、基于旧组名的条件、配置读取、测试夹具和诊断文案，逐一确认原入口已删除。复查旧标识的调用者以及绕开功能声明的直接工具追加、视图挂载、目录补全和静默回退。
2. 沿真实入口验证迁移：Turn 装配、MCP 实际注册、工具发现和直接调用、会话导航、视图挂载、续轮与重启。对照稳定工具和视图身份及业务回执；组名消失本身不构成运行证据。
3. 推广时清理两份 Current、仍生效的 active delta、现行说明和质量目录中以 group 指代本装配机制的条款与绑定。迁移前后映射、REMOVED 条目以及归档审计可记录旧名。聊天消息分组、操作系统进程组、界面布局分组等同名概念各按自身语义处理。没有持久组格式或外部组选择器需要兼容，无需引入迁移表或废弃别名。
