## ADDED Requirements

### Requirement: 受管工具与会话业务视图只通过 SessionFeature 装配

Host SHALL 以 SessionFeature 作为受管 MCP 工具和会话操作区业务视图唯一的功能声明。工具和视图按稳定身份直接列在功能内，已有工具处理函数、视图内容、业务操作和资源生命周期各由所属模块负责。Provider 原生工具和聊天容器自身的归档操作沿用各自入口。

本次迁移的成员如下。工具列使用已有 SdableTool 身份；Agent 调用仍使用对应的稳定 MCP 名称。视图列使用现有 SessionViewId 的序列化值。

| SessionFeature | 工具 | 会话业务视图 |
| --- | --- | --- |
| `ContextAccess` | `ListCapabilities`、`ReadContext`、`ReadContextBatch` | — |
| `HumanInteraction` | `RequestUserInput`、`RequestForm`、`RequestUrl` | — |
| `Plan` | `CreateDefinitionPlan`、`EditDefinitionPlan`、`ListDefinitionPlans`、`GetOpenspecDefinitionInstructions`、`ProposeDefinitionRevision` | `definition-plan` |
| `Change` | `CreateChange` | — |
| `Principles` | `CreatePrinciple`、`ReadPrinciples`、`UpdatePrinciple`、`DeletePrinciple` | — |
| `Guides` | `ReadGuides`、`CreateGuide`、`UpdateGuide`、`DeleteGuide`、`RecordGuide` | — |
| `ProjectServices` | `GetWorkspaceEnvironment`、`SetWorkspaceTargets`、`ListProjectServices`、`CreateProjectService`、`UpdateProjectService`、`DeleteProjectService`、`ConnectProjectServiceDependency`、`DisconnectProjectServiceDependency` | — |
| `AgentSettings` | `ReadAgentSettings`、`UpdatePreferredAgents`、`UpdateAgentIntents` | — |
| `ChangeDelivery` | `SubmitEvidence`、`BindEvidence`、`VerifyCandidate`、`ReadReadyReceipt`、`SubmitReadyRequest`、`ReportBlocker` | — |
| `Preview` | `ReadPreviewRuntime`、`StartPreviewRuntime`、`StopPreviewRuntime`、`ReadPreviewServices`、`ConnectPreview`、`DisconnectPreview`、`PreviewComputer`、`PreviewCapture`，以及已登记的 Web 与原生 Preview 转发工具 | — |
| `Subagents` | `CreateSubagent`、`ListSubagents`、`MessageSubagent`、`FollowupSubagent`、`WaitSubagents`、`StopSubagent`、`MessageParent` | `subsessions` |
| `EvidenceReview` | `SubmitEvidenceReview` | — |

#### Scenario: 完整声明目录通过同一入口装配

- **WHEN** Host 为有效会话准备工具或投影视图
- **THEN** 每个发布的工具和每个挂载的视图 SHALL 能追溯到适用的 SessionFeature 成员声明，覆盖静态工具、两类 Preview 转发目录、工具发现和两种会话业务视图
- **AND** 调用与视图操作 SHALL 使用原有领域处理和资源实例

#### Scenario: 工具与视图可以独立出现

- **WHEN** 功能只有工具、只有视图，或角色、阶段和视图数据仅满足部分成员的适用条件
- **THEN** Host SHALL 从同一套功能声明分别选择合格工具与可见视图，Turn 装配只需取得工具侧事实，导航只需取得视图侧事实
- **AND** 一项功能适用 SHALL NOT 自动开放其全部操作或代替 Human 决策

#### Scenario: 纯错误历史不形成会话视图

- **WHEN** 会话有错误诊断，但没有方案阅读依据或已建立的委派子会话
- **THEN** 会话业务视图列表 SHALL 为空，可用工具按各自条件发布

#### Scenario: 声明遗漏或引用无效

- **WHEN** 生产工具或受管视图缺少功能声明、功能身份重复，或声明引用未知成员
- **THEN** 声明校验 SHALL 拒绝无效装配，指出具体功能或成员，并保留业务数据
- **AND** 目录发现、旧配置或前端直接挂载 SHALL NOT 补出缺失入口

#### Scenario: 同一成员被重复引用

- **WHEN** 多个适用声明引用同一稳定身份
- **THEN** 相同定义 SHALL 只建立一次入口及所属运行实例；冲突定义 SHALL 在装配时被拒绝

#### Scenario: 项目会话分别提供 Plan 与 Change

- **WHEN** 支持聊天的普通 Agent 在 Changes 总体会话取得项目工具
- **THEN** 项目方案创建、编辑和列举 SHALL 归 Plan；Change SHALL 仅发布 CreateChange，继续要求 Human 对创建 Draft 的精确标题与描述作出明确确认
- **AND** 合法创建产生独立 Draft Change，原会话仍归 Project；Change SHALL NOT 声明 EditChange、侧视图、空插槽或专用按钮

#### Scenario: 已绑定 Change 的 Definition 修订归 Plan

- **WHEN** 已绑定 Change 的会话具备准备或提交修订提案的既有资格
- **THEN** 指引和提案工具 SHALL 经 Plan 装配，按原 Draft、Running、Ready 条件处理；登记、Human 确认和实际写入仍遵循 Definition 合约
- **AND** 仅获得修订工具 SHALL NOT 开放项目级 CreateChange

#### Scenario: Preview 配置同时约束两项功能

- **WHEN** Host 在 Preview 配置关闭或开启时为 Settings 会话和已绑定 Change 的会话装配工具
- **THEN** 关闭时 SHALL 同时排除 ProjectServices 和 Preview；开启时 SHALL 继续分别按 Settings 范围、Change 阶段和已登记目录选择成员
- **AND** 配置本身 SHALL NOT 启动 Preview 或赋予其他业务操作

#### Scenario: 功能替换后没有旧装配入口

- **WHEN** Host 建立、接续或重开会话，或重新读取会话导航
- **THEN** 工具注册、实际发现、受管视图与原生界面入口 SHALL 全部经 SessionFeature 解析；旧 group 身份、注册表、配置读取、兼容别名、回退及调用路径 SHALL NOT 提供任何入口
- **AND** 旧名 SHALL NOT 被接受为功能选择参数；Agent 和 Human 均无需传入功能身份才能使用已装配的入口

### Requirement: Host 从本轮实际注册的工具生成能力目录
系统 SHALL 仅通过当前会话适用的 SessionFeature 工具成员装配当前 Turn 的工具。能力目录 SHALL 从当前 Turn 实际注册的工具生成，默认提供能力身份、简明用途、执行影响与 ACP/MCP 映射；Agent 按当前目录中的精确工具名请求详情时，SHALL 返回所选工具的完整说明和输入 schema。原生 MCP tools/list SHALL 继续提供协议所需的完整工具契约。能力目录自身也 SHALL 经 ContextAccess 的成员声明装配。已有领域工具 SHALL 保持原 handler 和准入边界。目录 SHALL NOT 推断未注册能力或以 Provider 名称替代协商；ACP SHALL 保持唯一主连接协议。能力目录与 MCP 工具列表 SHALL 使用同一生产者声明的效果语义，SHALL NOT 各自推断破坏性、幂等性或开放世界范围。

恢复期间 SHALL 可读取所属 Session 当前已注册的工具契约，执行仍需通过接续和调用准入。

#### Scenario: Agent 读取当前能力
- **WHEN** 普通 Chat Agent 调用能力目录工具
- **THEN** 默认返回当前 Turn 已准入工具的简明目录与映射，不重复返回全部输入 schema，不暴露另一个 Session 的工具
- **AND** 同一工具 SHALL 不重复注册，目录不扩大任何权限

#### Scenario: 恢复期间发现当前工具且不执行
- **WHEN** Host 通过 ACP new、load 或 resume 提供当前 MCP 服务配置，Agent 连接并发现工具
- **THEN** MCP tools/list SHALL 返回该 Session 当前已注册的工具；无已注册工具时返回空目录，不读取其他 Session 的工具
- **AND** load 或 resume 结束前的执行请求 SHALL 被拒绝，不触发业务 handler、Action 或审批；目录可见不授予执行权限

#### Scenario: 恢复完成后使用同一目录继续
- **WHEN** 已绑定会话在 Host 重启后通过 ACP 恢复，并在恢复期间发现了 MCP 工具
- **THEN** 恢复完成后的 Turn SHALL 能按现有准入调用当前工具，保持原 Provider Session 与工作区身份
- **AND** SHALL NOT 依赖工具名称变化、额外刷新、替代会话或重新派发历史工具来恢复能力；失败恢复仍不得执行工具

#### Scenario: 目录读取不依赖初始化快照
- **WHEN** 同一 MCP 连接在初始化后再次收到 tools/list，或工具注册已更新
- **THEN** Host SHALL 按请求读取最新目录；名称相同的工具 SHALL 返回当前说明、schema 与执行影响，移除的工具 SHALL 不再出现
- **AND** 工具面变化 SHALL 继续使用标准 tools/list_changed 通知，对已移除或未知工具的调用 SHALL 保持失败关闭

#### Scenario: 两个发现入口表达同一效果
- **WHEN** Agent 对同一当前工具分别读取能力目录与 MCP tools/list
- **THEN** 两个入口 SHALL 表达相同的只读、破坏性、幂等性和开放世界语义
- **AND** 工具面变化 SHALL 沿既有目录更新机制生效，不维护第二份效果或权限目录

#### Scenario: 按名称读取所需工具契约
- **WHEN** Agent 在同一能力目录工具中提交 1–16 个不重复的精确工具名
- **THEN** 系统 SHALL 只返回当前 Turn 中这些工具的完整契约，不同时附带全部目录详情
- **AND** 未注册、越范围、重复或超限的名称 SHALL 明确拒绝；名称过期时 SHALL 引导重新读取当前目录，不扩大准入

#### Scenario: 已获得契约的 Agent 直接调用
- **WHEN** Agent 已通过原生工具发现得到所需工具的当前完整契约
- **THEN** 系统 SHALL 不要求为了调用该工具而额外读取同一能力目录
- **AND** 调用时的实际绑定、领域资格及参数校验 SHALL 保持生效

#### Scenario: 功能解析结果与实际工具入口一致

- **WHEN** 同一会话的功能及其成员已经完成适用性解析并建立当前 Turn 的工具入口
- **THEN** 能力目录与 MCP tools/list SHALL 只反映实际注册成功的同一工具集合，各工具保留原始身份、输入、效果和调用边界
- **AND** 被排除、未声明或注册失败的工具 SHALL NOT 因目录补全而获得执行入口；会话视图 SHALL 消费所属会话的视图装配结果，不从当前工具列表是否为空推断历史阅读资格

## MODIFIED Requirements

### Requirement: Host 以 SessionRoleContract 与 TurnSurface 声明角色与每轮工作面

Host SHALL 从 Session 身份（trigger、parent、adapter）派生 session 级、provider-neutral 的 `SessionRoleContract`。该契约 SHALL 声明角色上限、指令 profile、交互与审批默认值、只读意图，并 SHALL 具有可记录的 revision；SHALL NOT 包含某个 Turn 的材料、已发布工具实例或 Provider 原生语法。

Host SHALL 在 Turn 接纳时从 `SessionRoleContract`、当前 Authority 事实、本 Turn 实际发布的工具身份和 turn id 组装不可变 `TurnSurface`。TurnSurface SHALL 记录 role contract revision 与 turn id，并声明：已发布的 Sdable MCP 工具身份、Provider 内置工具策略、执行边界（cwd、可写根、网络）、审批策略，以及上下文和指令的引用。TurnSurface SHALL 成为 MCP 工具发布、Provider 会话参数、权限解析和 prompt 装配的共同输入，SHALL NOT 被任何单一支路重新推断。

`SessionRoleContract` 与 `TurnSurface` SHALL 都是派生声明，SHALL NOT 成为新的授权来源；工具 handler、Core Authority 与既有交互 owner 的校验 SHALL 保持权威。Turn 接纳 SHALL 把当时的 role contract revision 记录在既有输入快照中；同一 Session 的后续 Turn、接续或历史回放 SHALL 重新解析并绑定各自 revision，SHALL NOT 复用上一 Turn 的 TurnSurface 或授权。

本合约中的角色授权项 SHALL 统一称为 RoleGrant。Root 的授权为 StandardTools、SubmitReady、QueryReady、ManageSubagents；Delegated 为 StandardTools、QueryReady、MessageParent；Reviewer 为 SubmitEvidenceReview。SessionRoleContract SHALL 继续拥有这些角色上限。角色授权同时用于相关工具操作的输入契约和调用准入，角色身份、授权项及 SessionFeature 均不得由 Agent 填写。

TurnSurface 是本轮执行声明。Host SHALL 从实际发布工具和本轮执行条件生成它；执行边界可以使用既有摘要及引用表达。AgentInput 继续承载模型输入，视图由会话导航投影，读取 TurnSurface SHALL NOT 产生授权或代为执行沙箱隔离。

#### Scenario: 同一交付工具按角色收窄操作

- **WHEN** Running Change 的 Root 与 Delegated 分别装配 Ready 工具
- **THEN** 两者 SHALL 获得只读的 `ReadReadyReceipt` 并受 QueryReady 约束；只有具备 SubmitReady 的 Root SHALL 获得 `SubmitReadyRequest`
- **AND** 委派方直接请求 Ready 提交 SHALL 在写入前被拒绝，历史状态读取保持可用

#### Scenario: Reviewer 调用已发布的正式结果工具

- **WHEN** Evidence Review Turn 的 TurnSurface 发布了 `sdable_submit_evidence_review`，Agent 调用该工具
- **THEN** Host SHALL 依据当前 TurnSurface 满足该调用的 Provider 权限请求，不向 Human 发起残余权限请求
- **AND** 工具执行 SHALL 继续通过既有 Review 绑定、Turn 状态、权限和结果校验

#### Scenario: Reviewer 请求发布面之外的权限

- **WHEN** Evidence Review Agent 请求运行任意写命令、修改文件、委派、Ready 或发布面之外的工具
- **THEN** Host SHALL 拒绝或取消该请求，Reviewer SHALL NOT 因此获得额外权限
- **AND** 拒绝 SHALL NOT 被解释为文件系统只读已成立

#### Scenario: 角色身份不变但工作面重建

- **WHEN** Reviewer Session 接续新 Turn，或 Host 回放历史
- **THEN** Host SHALL 保持 Reviewer 角色身份，同时从当前 role contract revision、Authority 事实和本 Turn 发布工具重新组装 TurnSurface
- **AND** 接续 SHALL 使用当前 revision；历史回放 SHALL NOT 自动满足历史权限请求

#### Scenario: TurnSurface 不扩大权限

- **WHEN** TurnSurface 与某个工具 handler 的领域校验冲突
- **THEN** handler 的拒绝 SHALL 生效，TurnSurface SHALL NOT 覆盖 Core Authority、Definition、Ready 或 Accept

#### Scenario: Provider 无法表达 TurnSurface

- **WHEN** 所选 Provider 无法在 prompt 前表达发布工具或审批策略
- **THEN** Host SHALL 在 prompt 前失败并保留诊断，SHALL NOT 让 Agent 在 Turn 中途才发现工具不可用

#### Scenario: Provider 私有标记与稳定身份冲突

- **WHEN** Provider 的标题、前缀或私有标记与当前 TurnSurface 的工具身份不一致
- **THEN** Host SHALL 以当前 TurnSurface 与稳定工具身份为准
- **AND** 无法关联的权限请求 SHALL 被拒绝并保留结构化诊断，SHALL NOT 被当作批准

### Requirement: 会话装配使用权威环境并保持调用准入

系统 SHALL 从既有 Session 范围、当前绑定 Change 阶段和实际 Agent 执行身份形成装配环境，并按工具各自适用的“场景、阶段、Agent 类型”规则装配工具。SessionFeature 的视图 SHALL 按各自已声明的业务事实独立解析；方案视图 SHALL 仅依据方案 owner 对当前 Session 提供的持久展示关联或来源修订事实装配。无绑定 Change 时阶段 SHALL 保持不适用；主执行、委派执行和独立评审 SHALL 从真实 Session 关系与触发来源派生。Agent、界面选择或工具参数 SHALL NOT 自行声明身份、阶段或扩大范围。

三项分类 SHALL 只决定工具装配及其他确实依赖该事实的入口。既有 Provider 能力协商、领域操作限制、材料可读性和 Human 决策 SHALL 继续由所属责任模块提供并收窄结果，SHALL NOT 被升级为第二套权限状态。每次实际工具调用 SHALL 仍校验原 Session、Turn 及当前业务事实；先前被展示或注册 SHALL NOT 代替当次准入。

#### Scenario: 同一阶段的主执行与委派执行

- **WHEN** 同一 Running Change 的主执行与委派执行分别取得工具
- **THEN** 主执行 SHALL 按现有资格获得委派管理及 Ready 提交入口；委派执行 SHALL 只能向父会话通信并查询已有 Ready 回执，不取得再次委派或提交整项 Ready 的入口
- **AND** 两者仍 SHALL 受各自真实 Session、任务范围和原领域准入约束；直接调用被禁止操作 SHALL 在写入前拒绝

#### Scenario: 独立评审保持固定范围

- **WHEN** Host 建立独立 Evidence Review 会话
- **THEN** 装配 SHALL 仅提供既有评审结论提交和能力发现入口，并保留固定评审输入与只读工作边界
- **AND** 即使该会话关联 Running Change 或来源工作会话，也 SHALL NOT 获得普通工作、通用问答、方案写入、Ready 提交或委派工具

#### Scenario: 场景不同且没有 Change 阶段

- **WHEN** Changes 总体会话与 Settings 会话都没有绑定 Change，且均为主执行
- **THEN** 装配 SHALL 根据真实场景分别提供已有方案或设置工具，阶段 SHALL 不被补作 Draft 或 Running
- **AND** 读取或提及另一 Subject SHALL NOT 改变工具范围或视图归属

#### Scenario: 展示后权威状态发生变化

- **WHEN** 工具已被注册后原 Turn 结束，或者 Stage、目标范围、资格或权限发生变化，随后收到旧调用
- **THEN** 原执行边界 SHALL 按当前事实拒绝不再允许的调用，并保留原请求归属及真实错误
- **AND** 系统 SHALL NOT 为使旧调用成功而恢复已失效入口、重绑到新 Turn 或自动重放

#### Scenario: 环境读取失败或身份无法确认

- **WHEN** 当前装配所需的范围、阶段或执行身份读取失败或无法确认
- **THEN** 系统 SHALL 保留具体失败并拒绝依赖该事实的新增入口，不假定主执行、当前阶段或全部功能适用
- **AND** 已有合法只读材料 SHALL 按原读取契约保留；显式重读成功后仅更新同一会话的装配，不启动任务、不重放工具或推断 Human 决策

## REMOVED Requirements

### Requirement: 受管工具与会话视图只通过组装配

**Reason**: 原声明通过 group 关联工具和视图。
**Migration**: 由「受管工具与会话业务视图只通过 SessionFeature 装配」完整接管。工具与视图稳定身份以及各自的领域处理由原模块继续提供。

### Requirement: Host 能力目录由当前执行入口派生

**Reason**: 原 Requirement 和“组解析结果与实际工具入口一致”场景使用旧装配术语。
**Migration**: 由「Host 从本轮实际注册的工具生成能力目录」承接全部目录契约。原组解析场景改称「功能解析结果与实际工具入口一致」，保留实际注册、效果、拒绝和视图独立读取的验收条件。
