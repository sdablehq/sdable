# agent-collaboration/intent-selection Specification

## Purpose

规定四种活动意图在保存、解析及 Turn 接纳时使用的配置、快照和失败恢复。 本能力按来源身份界定实际操作、拒绝条件与可恢复的结果，供后续会话和各业务 owner 核对。

## Requirements

### Requirement: 意图配置具有单一持久化权威

Host SHALL 持久化有序完整 default 配置以及意图的可选显式配置；节点未显式选择模型 SHALL 表示继承 default；discuss、draft、execute 的协作偏好 SHALL 各自独立保存，不随模型继承而改变。每档 SHALL 包含 Agent、模型及其声明的能力参数，Runtime 指纹 SHALL 由 Host 确定。所有新配置驱动启动 SHALL 要求至少一档完整 default。UI 草稿 SHALL NOT 成为执行配置；保存 SHALL 原子化并具有防乱序 revision。

#### Scenario: 首次进入未配置意图设置

- **WHEN** 没有完整的已保存 default
- **THEN** Host SHALL 拒绝启动，不自动挑选 Agent、厂商或模型。

#### Scenario: 新增空白档位

- **WHEN** 草稿中增加尚未选定 Agent 或模型的档位
- **THEN** 解析 SHALL 继续采用已保存配置；空行不得参与执行或替代完整选择。

#### Scenario: 移除档位保留完整 default

- **WHEN** 移除一个已保存 default 档位
- **THEN** Host SHALL 保留其余档位顺序与值，拒绝移除最后一个完整 default，忽略未保存的空白行。

#### Scenario: 保存失败或旧读取返回

- **WHEN** 保存失败、revision 冲突或读取旧 revision
- **THEN** 实际生效配置 SHALL 保留最近成功提交的版本，未成功的草稿不得被执行。

### Requirement: default 基于真实资格在启动前顺延

Host SHALL 使用现有连接验证、catalog 和 Provider 能力事实确认完整选择对目标意图的资格。继承 default 的新启动 SHALL 按保存顺序选取首个合格配置，单档内部 SHALL NOT 静默更换模型或参数。显式意图配置无效 SHALL 拒绝，不自动退到 default。顺延 SHALL 仅限尚未发送 Prompt、未执行工具且未建立不可变产品 Session 绑定的阶段。

#### Scenario: 前档不可用后档合格

- **WHEN** 继承 default 的新活动启动，前档不合格而后档满足真实能力要求
- **THEN** Host SHALL 使用后档的完整选择并记录实际解析结果
- **AND** SHALL NOT 修改前档保存的值或伪造其能力

#### Scenario: 所有档位不合格

- **WHEN** default 中没有对该意图合格的配置
- **THEN** 启动 SHALL 在创建产品 Turn 前拒绝并提供明确原因和修复入口
- **AND** SHALL NOT 发出 Prompt 或回退到未配置 Agent

#### Scenario: 显式选择不再受支持

- **WHEN** 节点显式模型、Runtime 指纹、推理强度或速度无效
- **THEN** Host SHALL 拒绝并要求修复或显式切换到使用 default
- **AND** SHALL NOT 静默换模型、丢弃参数或采用 default

#### Scenario: 预览后资格变化

- **WHEN** hover 预览与点击启动之间资格发生变化
- **THEN** Host SHALL 在接纳前重新校验，按相同规则解析并投影实际选择
- **AND** 若已发生发送或绑定 SHALL 遵循 Session/Turn 不换绑规则

#### Scenario: 原先不可用档位恢复

- **WHEN** 原先靠前的档位在既有检测链中恢复合格
- **THEN** 后续新启动 SHALL 重新按序优先使用它
- **AND** SHALL NOT 抢占已运行或已绑定 Session

### Requirement: 可用性检测复用现有连接与能力事实

系统 SHALL 由已有 Host 连接/配置/目录拥有者提供带有效基础的检测结果，SHALL 区分未知、检测中、合格和不合格。配置、认证、Runtime 或 catalog 基础变化 SHALL 使旧结果失效并淘汰迟到结果。同一基础的重复检测 SHALL 去重；界面 SHALL NOT 成为第二检测权威。

#### Scenario: Settings 展示不可用档位

- **WHEN** 已保存档位的资格检测得到结果或仍在进行
- **THEN** 提供资格的 Host owner SHALL 区分未检测、检测中、不合格及其原因。没有存活连接本身不能证明无执行资格。

#### Scenario: 检测期间配置变更

- **WHEN** 检测进行中 Human 改变 Runtime、认证或能力基础
- **THEN** 旧检测结果 SHALL 不再能更新新配置的资格
- **AND** 新检测 SHALL 沿用既有配置测试与目录发现分离，不把目录失败写成认证失败

#### Scenario: 查看配置或悬停按钮

- **WHEN** Human 仅查看设置或悬停操作预览
- **THEN** 系统 SHALL NOT 安装软件、发起登录、发送业务 Prompt 或创建产品 Session
- **AND** hover SHALL 只读现有投影，所需无 Prompt 检测 SHALL 由已有生命周期触发

### Requirement: Prompt 按意图配置且保留 Core 授权语义

Host SHALL 将已保存的普通意图用户 Prompt 作为活动指导，并保留 Core 阶段指令、权限、工具边界和明确 Human 决定的独立性。Core 审查 POLICY 不可被用户指导改写。Review 模型仍可单独配置，按当前能力校验。

#### Scenario: 保存普通意图 Prompt

- **WHEN** Human 成功保存 discuss、draft 或 execute Prompt
- **THEN** 后续对应活动 SHALL 通过既有组装边界使用该 Prompt，并保留 Core 指令
- **AND** 已接纳 Turn 的输入快照 SHALL 不改变

#### Scenario: 尝试修改证明复核 POLICY

- **WHEN** Human 提供 Review 补充指导，或调用方尝试以自定义内容取代正式复核政策
- **THEN** 新 Review Turn 使用 Core 的原政策，再附上独立标识的用户指导；替换正式政策的快照拒绝生效。原 Turn 已冻结的输入、工具和正式判断依据保持原样

### Requirement: 替换旧配置时明确失效且不破坏连接数据

系统 SHALL 移除旧路由和用户 Stage Prompt 的可达读写及执行路径；旧值 SHALL NOT 自动迁移到意图、被兼容读取执行或作为静默回退。对混存于 agents.json 的退休 route 字段，系统 SHALL 明确诊断并要求 Human 定向清除后重新配置意图，SHALL NOT 因解析失败以默认值覆写整个文件。

#### Scenario: 升级后发现旧配置

- **WHEN** 启动发现旧 route 字段或旧用户 Stage Prompt 文件
- **THEN** 旧值 SHALL 不参与新执行，新意图配置 SHALL 显示未配置或其实际保存状态
- **AND** 原始数据 SHALL 保留，Runtime、认证与自定义 Agent SHALL NOT 被静默重置

#### Scenario: Human 显式清除旧路由

- **WHEN** Human 确认定向清除退休 route 配置
- **THEN** 系统 SHALL 仅删除旧 route 字段，保留无关连接字段且不生成新意图值
- **AND** 清除失败 SHALL 保留原文件与可恢复诊断，不能产生半写配置

#### Scenario: 旧命令和工具再被调用

- **WHEN** 调用方请求旧 setRoute、start_routed_agent_session 或 Stage Prompt 命令
- **THEN** 系统 SHALL 拒绝或明确不存在该入口，SHALL NOT 转发到新协议
- **AND** IPC 注册、工具 Schema、生成类型和正常 UI SHALL 不再暴露旧入口

### Requirement: 意图 模型能力选择绑定当前 Agent Runtime

每个已保存选择 SHALL 绑定 Agent 及决定能力矩阵的 Runtime 身份。路径、版本、认证、账号、connector 和 catalog 内容不得进入该指纹；实际资格仍依最新能力事实判断。

#### Scenario: 同一 Runtime 的版本或认证发生变化

- **WHEN** 已保存 意图选择 的 Agent 与 Runtime 保持不变，但可执行文件版本、路径、认证方式、账号或 catalog 内容发生变化
- **THEN** 系统 SHALL 保持该 意图选择 的 Runtime 绑定有效
- **AND** 模型与附加能力仍 SHALL 通过当前 live catalog 独立校验

#### Scenario: Agent 的当前 Runtime 发生变化

- **WHEN** 当前 Agent Runtime 与保存指纹不同
- **THEN** Host SHALL 将选择标为失效并在执行前拒绝，不能静默迁移或复用旧模型。

#### Scenario: Human 在当前 Runtime 下重新选择

- **WHEN** Human 显式选择当前 catalog 中的有效模型
- **THEN** Host SHALL 以当前 Agent 与 Runtime 指纹替换旧绑定。

### Requirement: Agent permission intent has one central meaning

Core SHALL 定义 requestApproval、approveForMe、fullAccess；每个 Provider 声明可用的原生表示。approveForMe 依赖原生自动 reviewer；不可用须在启动或发送前拒绝。工具的领域准入保持有效。

#### Scenario: Native automatic review leaves a permission request

- **WHEN** a native reviewer still requests approval
- **THEN** Host SHALL route the residual request using its original Turn and role policy, retaining the actual answer or refusal. An automatic reviewer does not authorize a residual request by itself.

#### Scenario: 已发布的审查工具与剩余许可分别处理

- **WHEN** Provider 为正式 Review Turn 的工具调用发出权限请求
- **THEN** 只有当前 Turn 已发布、并由该 Provider 的可信调用身份精确关联的审查工具适用现有工具准入；需要回送一次性许可时使用原请求的 allow_once 选项，缺少可表达的选项则保留诊断、停止该次处理。外部工具、未确认身份或其他 Turn 的请求不能借此取得许可
- **AND** 本正式 Review 角色对其余请求拒绝或取消，不转给 Human。其他 Turn 只有其原角色策略明确要求人工决定时才按原请求交 Human。原生自动审核和 fullAccess 本身均不构成 Host 代答依据；完成工具准入不发布 Review 结论，不代替业务校验或 Human Accept

#### Scenario: Provider has no native automatic reviewer

- **WHEN** approveForMe is submitted to a connection without verified native automatic review
- **THEN** Host SHALL reject before spawning or prompting rather than silently allow or downgrade

### Requirement: Agent 活动通过封闭意图登记准入

系统 SHALL 仅登记 `discuss`、`draft`、`execute`、`review` 四种 Agent 意图。每个产品 Session 创建入口和 Turn 接纳入口 SHALL 声明可校验的意图与 trigger 来源，并由 Host 验证对应关系及真实能力；SHALL NOT 将 `default` 当作意图，SHALL NOT 用未登记入口隐式落到默认配置。意图 SHALL NOT 替代 Stage、SessionSpace、Subject、Attempt、权限或 Human 确认。

#### Scenario: 普通会话选择讨论意图

- **WHEN** Human 从 Project Assistant、Changes 总体、Specs、Principles、Guide 或 Settings 创建普通会话
- **THEN** 系统 SHALL 使用 discuss 并保持该入口原有的 SessionSpace 和 Subject

#### Scenario: Change 讨论和定义选择定义意图

- **WHEN** Change 讨论、Refine plan、Define 或 Definition 修订进入原有会话入口
- **THEN** Host SHALL 选择 draft；即使 Change 已 Running 也不得授予执行身份。

#### Scenario: 开始和继续执行选择执行意图

- **WHEN** Human Approve & Run，或 Host 处理 Run、continue、resume、rerun
- **THEN** 系统 SHALL 使用 execute 并经过现有 Attempt/Workspace/Stage 准入
- **AND** SHALL NOT 将 draft Session 直接当作执行 Session，rerun SHALL 只是已登记 trigger

#### Scenario: Host 发起证明复核

- **WHEN** Host 发起正式证明复核或 Human 试图创建复核身份
- **THEN** Host SHALL 对正式审查使用 review 和已绑定 ReviewInput、POLICY 与只读范围，拒绝普通 Human 消息自报此身份。已有 reviewer 仅按受限接续入口重新准入。

#### Scenario: 启动入口遗漏或伪造意图

- **WHEN** 新增生产 Turn 启动入口未声明意图，或意图与 trigger 不匹配
- **THEN** 编译或入口覆盖检查 SHALL 发现遗漏，Host SHALL 拒绝非法请求
- **AND** SHALL NOT 自动补 discuss 或 default

### Requirement: 意图解析保持 Session 与 Turn 身份

系统 SHALL 在新 Session/Turn 接纳边界保存意图与实际生效输入，复用既有会话和 Turn 记录。已有 Session 的 Agent 绑定 SHALL 保持不变；节点协作指导和父 Turn 的全局子 Agent 模型偏好 SHALL 在同一既有输入快照边界一并捕获；运行中、已生成或已入队 Turn 的选择、权限、Prompt、协作指导和选型偏好 SHALL NOT 被之后的配置修改覆盖。新保存值 SHALL 仅供此后新捕获的快照采纳。Host SHALL NOT 在 Prompt 已发出或发送状态不明时自动换 Agent 重放。

#### Scenario: default 改动后继续已有会话

- **WHEN** default 顺序或可用性变化后 Human 继续一个已有 Session
- **THEN** 系统 SHALL 使用该 Session 已绑定的 Agent，并校验下一 Turn 的显式模型能力输入
- **AND** 绑定 Agent 不可用时 SHALL 提供修复路径，SHALL NOT 换绑到另一档

#### Scenario: 入队后配置变化

- **WHEN** Turn 已接纳或入队后，意图 Prompt、default、权限选择、节点协作偏好或全局子 Agent 模型偏好发生变化
- **THEN** 队列消费、派发、原身份重试及当轮子 Agent 选型指导 SHALL 使用接纳时捕获的意图和输入；实际目录、权限与运行资格仍 SHALL 按既有规则重验。已有历史快照缺少后来新增的偏好字段不得成为读取或沿原输入恢复的新门禁，不从当前配置补写
- **AND** SHALL NOT 从当前页面或新配置重建成另一项任务，或因配置保存停止本轮已有子任务

#### Scenario: 发送之后失败或结果不明

- **WHEN** Provider Prompt 已发送、工具已经执行，或 Host 无法证明尚未发送
- **THEN** 失败 SHALL 留在原执行身份并使用既有明确恢复路径
- **AND** SHALL NOT 通过下一 default 档自动重放

#### Scenario: 历史会话缺少可证明的活动身份

- **WHEN** 旧 Session 的活动身份不能由既有创建动作及范围确定
- **THEN** 新 Turn SHALL 失败关闭并提供创建新意图会话的入口
- **AND** 历史 transcript SHALL 保持可读，SHALL NOT 猜测迁移旧路由身份

#### Scenario: 终态解释与候选门禁

- **WHEN** 已有 Session 在 Ready、Done 或 Cancelled 解释，或 Host 正在 VerifyCandidate
- **THEN** 单独的阶段变化 SHALL 保留已有活动身份，继续执行仍须通过归档、移除、归属、Provider 工作区与收束门禁。Host gate 不生成新的 Agent 意图。

### Requirement: 普通意图独立选择子 Agent 协作指导

discuss、draft、execute SHALL 分别保存协作偏好，缺省关闭且与模型继承独立。具备受管委派能力的根 Session 在新 Turn 快照中捕获该偏好。启用时，指导父 Agent 在适合任务且有助目标时拆分工作，用真实目录和当轮偏好选型，分配范围并汇总；关闭时不附加指导或禁止委派。此偏好不改变工具面、权限、并发限额或完成条件。

#### Scenario: 三个节点分别保存协作偏好

- **WHEN** Human 对 Discuss、Draft、Execute 设置不同 checkbox 值，或切换某节点是否使用 default 并保存
- **THEN** 重开配置后 SHALL 分别还原各节点的值，切换模型来源 SHALL NOT 改写 checkbox，节点之间 SHALL NOT 互相继承
- **AND** 新配置和受支持旧格式升级后的新增偏好 SHALL 默认为未勾选，不把全局模型偏好解释为勾选状态

#### Scenario: 已勾选节点为新父 Turn 注入指导

- **WHEN** 具备既有受管委派能力的根工作会话按已勾选的 discuss、draft 或 execute 捕获新输入快照
- **THEN** Host SHALL 将该节点协作指导加入本次快照并经既有 instructions 组装送给父 Agent
- **AND** 原用户 Prompt SHALL 保持；系统 SHALL NOT 把指导写回可编辑 Prompt、伪装为 Human 消息，或因勾选强制创建子任务

#### Scenario: 未勾选和取消勾选保持工具能力

- **WHEN** 对应节点未勾选，或 Human 取消勾选并保存后再次捕获该节点父 Turn 快照
- **THEN** 新快照 SHALL 不追加主动协作指导；父 Agent 仍可依据用户请求使用既有可用委派工具和模型偏好
- **AND** 系统 SHALL NOT 因未勾选拒绝委派、停止已有子任务或删改历史输入；历史中曾注入指导不等于新快照再次注入

#### Scenario: Review 和子会话保持既有边界

- **WHEN** 为 reviewer、已委派子或没有受管委派能力的会话捕获输入
- **THEN** Host SHALL 不追加主动委派指导或扩大委派能力。复核策略、正式上报、单层委派及 Provider 能力约束继续生效。

### Requirement: Git 资源沿既有原生权限意图处理

requestApproval、approveForMe、fullAccess SHALL 保留各 Provider 已支持的原生语义。Git 文件/命令/网络请求 SHALL 同样经过原权限机制；Host SHALL 不自动提升 FullAccess、不代答原生 Human 请求、不把拒绝变批准。原生批准 SHALL 不改变 Project/Workspace 归属或 Sdable 治理工具、Definition、Ready、Accept 权威。

#### Scenario: 三档权限不因 Git 被改写

- **WHEN** 原 Session 或子 Agent 在 Git Workspace 使用三档权限意图之一
- **THEN** requestApproval SHALL 保留 Human reviewer，approveForMe SHALL 保留已支持的 native automatic reviewer，fullAccess SHALL 保留原生模式和残余请求语义
- **AND** 普通文件/网络与 Git 资源 SHALL 均不触发 Host 静默改模式或自制审批

#### Scenario: Git 权限明确批准拒绝或取消

- **WHEN** Provider 对原生 Git 所需范围提出有效权限请求
- **THEN** Host SHALL 将原 optionId 或 cancelled 交回同一请求并保持实际授权范围
- **AND** 拒绝/取消 SHALL 不被自动重试为批准，允许 SHALL 不推断治理授权

### Requirement: 托管执行权限由 Agent 运行时配置声明

每个完整 default 和显式 Execute 选择 SHALL 共同声明 Agent、模型、能力参数与托管执行权限。保存时校验每个可执行选择，启动时只重验并采用实际绑定的一档，写入当轮快照。Discuss、Draft 与 Review 显式选择拒绝托管执行权限。不得借用根值、其他 Agent 或选择的默认值降级，失败保留原配置、已提交的启动事实与显式重试资格。该声明不改变 Composer 的逐轮选择、审查角色或既有 ToolGateway 准入。

#### Scenario: 在执行意图声明权限

- **WHEN** 保存 default 或显式 Execute 的权限
- **THEN** Host SHALL 在同一 revision 保存当前 Agent 支持的权限与完整选择；保存失败、冲突或无支持时保留原选择及具体错误。

#### Scenario: 启动采用声明值

- **WHEN** Human 启动 Change，Execute 继承 default，且本次实际解析并绑定的是其中某一档
- **THEN** 本次派发的 ImplementChange Turn SHALL 使用该档自己的权限，并写入 Turn 输入快照
- **AND** 系统 SHALL NOT 使用其他候选档的权限；启动完成后的配置修改 SHALL 只影响下一次显式运行

#### Scenario: 执行 Agent 不支持声明值

- **WHEN** 本次实际解析的 Agent 或 Session 不声明支持该选择已保存的权限
- **THEN** 启动 SHALL 在派发 Turn 前失败关闭，并保留已提交的启动事实与显式重试入口
- **AND** 错误 SHALL 指出该选择的 Agent、已保存权限与受支持集合，SHALL NOT 自动降级、改写到其他选择或跳过该 Turn

#### Scenario: 非执行意图不携带执行权限

- **WHEN** 保存或读取 Discuss、Draft、Review 的显式选择
- **THEN** Host SHALL 拒绝其中非空的托管执行权限，不允许其充当第二声明。

### Requirement: Execute 保存 worker 派发偏好

Host SHALL 在 Execute 设置保存「每次新开 worker」或「优先续用原 worker」，用于后续受管工作派发。

#### Scenario: 保存策略后下一次派发生效

- **WHEN** Human 保存任一选项并重开设置
- **THEN** 设置 SHALL 还原已保存选项，Coordinator 在下一次派发时采用；已受理的工作继续使用原身份。
- **AND** 新配置或支持的旧配置缺少该项时，有效值 SHALL 为优先续用原 worker。

#### Scenario: 设置按默认策略优先展示

- **WHEN** Human 查看 Execute 的 Worker 接续设置
- **THEN** 左侧 SHALL 显示「优先续用原 worker」，右侧 SHALL 显示「每次新开 worker」，并选中当前有效策略。
