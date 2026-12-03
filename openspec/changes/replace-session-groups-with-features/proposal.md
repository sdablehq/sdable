# 用 SessionFeature 统一会话工具与业务视图

**状态**　提案已审阅并获准施工。实现与验证进度见施工清单。

## Why

现有 11 个 group 登记受管 MCP 工具和会话业务视图。`definition` 同时收录提出方案与立即创建 Draft Change 两类操作，组名难以说明一次工具调用会产生什么业务结果。与此同时，角色的操作上限和本轮已发布工具分别由另外两个对象承载。需要为这三种职责各给出一个清楚的名称。

## What Changes

用 12 个 `SessionFeature` 替换 11 个 group。下表供评审迁移前后的归属；完整工具及视图身份在[工具装配差量](specs/agent-tool-access/spec.md)中逐项定义。

| 原 group | SessionFeature | 业务工作 |
| --- | --- | --- |
| `context` | `ContextAccess` | 发现本轮已注册工具，读取当前范围内的上下文材料 |
| `human-interaction` | `HumanInteraction` | 向 Human 提问、收集表单或请求打开 URL |
| `definition` | `Plan` | 编制项目方案及准备、提出已绑定 Change 的 Definition 修订 |
| `definition` | `Change` | 从项目级 Changes 会话创建独立 Draft Change |
| `principles` | `Principles` | 创建及管理项目原则 |
| `guides` | `Guides` | 管理项目指南或在合格的 Change 中记录指南 |
| `project-services` | `ProjectServices` | 配置工作区目标、项目服务和依赖 |
| `agent-settings` | `AgentSettings` | 管理 Agent 设置 |
| `change-delivery` | `ChangeDelivery` | 提交或绑定证据、校验 Candidate、请求 Ready 和报告阻塞 |
| `preview` | `Preview` | 操作 Preview 运行时、会话、计算机、采集及目录内转发工具 |
| `collaboration` | `Subagents` | 父会话委派与跟进、子会话回报、Human 查看已有子会话 |
| `evidence-review` | `EvidenceReview` | 独立 Reviewer 提交正式证据复核结论 |

- **Plan 与 Change。** Plan 承载项目方案工具、Definition 修订指引与提案以及现有方案视图。Change 只有 `CreateChange`；创建需要 Human 明确确认精确标题与描述，产物是独立 Draft。原项目会话仍归 Project。本次范围排除 EditChange、Change 侧视图、按钮及占位。
- **角色与 Turn。** 将内部角色授权枚举 `Capability` 收窄命名为 `RoleGrant`，继续由 `SessionRoleContract` 持有。保留 `TurnSurface`，定义为本轮执行声明。公开工具 `sdable_list_capabilities` 继续返回本轮实际工具契约；Provider 能力协商沿用自身协议。
- **旧模型退出。** 生产工具注册与会话导航直接消费同一套 SessionFeature 声明。旧装配类型、入口、组名条件、无效声明诊断和回退路径在替换范围内清零。验收同时检查实际调用、原生 UI 行为和旧路径残留。

## Impact

涉及 Host 会话功能声明、工具及导航消费者、角色授权调用方、相关覆盖映射，以及 `agent-tool-access` 和 `agent-conversation-presentation` 两份 Current 的后续推广。当前稳定工具名、视图 ID、领域处理函数与存储格式均可沿用。产品功能只登记在 Host；Agent、桌面和 Provider 不需要维护一份平行功能目录。

[设计与并行差量协调](design.md) · [视图差量](specs/agent-conversation-presentation/spec.md) · [验收证据计划](coverage.md) · [评审后的施工清单](tasks.md)
