# agent-collaboration/turn-surface Specification

## Purpose

规定每轮实际可用的工具及执行时的身份和范围。 本能力按来源身份界定实际操作、拒绝条件与可恢复的结果，供后续会话和各业务 owner 核对。

## Requirements

### Requirement: Session 范围内的 Chat 工具保持治理和协作式写入

Session 工具 SHALL 按已绑定 Project、Space、Subject 及最新权威状态接纳。业务写入要求 Human 对精确结果的同意及业务 owner 的最终校验，不开放安装、认证、Secret 或跨 Project 写入。

#### Scenario: 同一 Subject 存在其他活跃 Session

- **WHEN** Agent 准备在 Subject-bound Session 中写入，且上下文工具报告同一 Subject 下存在其他活跃 Session
- **THEN** Agent SHALL 避免并发修改可能重叠的材料，并在可能重叠时等待后重新检查 Workspace 和权威状态
- **AND** 系统 SHALL NOT 通过全局写锁或跨 Session 队列把另一 Session 变成写入权威

#### Scenario: Subject Session 请求修改另一个 Subject

- **WHEN** Human 或 Agent 在 Subject-bound Session 中请求修改同 Space 或其他 Space 的另一个 Subject
- **THEN** 系统 SHALL 拒绝以当前 Session 修改另一 Subject。

#### Scenario: Principles 或 Reachability Session 请求写入

- **WHEN** Agent 在 Principles 或 Guide SessionSpace 中工作
- **THEN** 系统 SHALL 先查实际材料，经 Human 明确同意后仅向本 Project owner 请求精确写入，Project Session 不得修改 Global Principle。

#### Scenario: Settings Session 请求写入

- **WHEN** Agent 在 Settings SessionSpace 中检查 Agent 或 Service 配置
- **THEN** Agent SHALL 先发现当前配置，并仅能操作已验证 Agent 路由或当前 Project 的 Service 定义
- **AND** SHALL NOT 安装 Agent、打开登录、存储凭据、跳过 Runtime 资格或把检测到但未验证的软件宣称为可用

#### Scenario: Settings Agent 管理 Service

- **WHEN** Agent 在 Settings SessionSpace 中检查、创建、更新或删除 Project Service
- **THEN** 系统 SHALL 分别发布适用的服务 list/create/update/delete 输入与确认边界；通用 Settings 不暴露相同写入。

#### Scenario: Settings Agent 管理剩余简单配置

- **WHEN** Agent 在 Settings SessionSpace 中管理其他尚未拆成专用工具的简单配置
- **THEN** 系统 SHALL 继续通过通用工具集提供该能力
- **AND** 通用工具集 SHALL 明确排除已有专用工具拥有的 Service 写入

#### Scenario: 六个混合入口按职责发布
- **WHEN** 普通 Agent 在有资格的 Session 中发现或调用下表中的功能
- **THEN** Host SHALL 将原动作拆成下表的独立工具，按原 SessionFeature、阶段及各动作的角色与 Subject 范围发布。每个 schema 只接受该动作需要的参数。
- **AND** 旧混合入口 SHALL 从实际工具目录和调用分派退出，恢复会话后亦然；历史工具回执保持可读。

| SessionFeature | 退出的入口 | 发布的入口 |
| --- | --- | --- |
| AgentSettings | sdable_manage_agents | sdable_read_agent_settings、sdable_update_preferred_agents、sdable_update_agent_intents |
| Principles | sdable_manage_principles | sdable_read_principles、sdable_create_principle（复用）、sdable_update_principle、sdable_delete_principle |
| Guides | sdable_manage_guide | sdable_read_guides、sdable_create_guide、sdable_update_guide、sdable_delete_guide |
| Preview | sdable_preview_runtime | sdable_read_preview_runtime、sdable_start_preview_runtime、sdable_stop_preview_runtime |
| Preview | sdable_preview_session | sdable_read_preview_services、sdable_connect_preview、sdable_disconnect_preview |
| ChangeDelivery | sdable_request_ready | sdable_read_ready_receipt、sdable_submit_ready_request |

#### Scenario: 单独查询后再写入
- **WHEN** Agent 读取设置、原则或 Guide，随后发起一项获准修改
- **THEN** 写入口 SHALL 使用原 owner、Human 同意及已有并发检查；AgentSettings 在同一 Turn 复用 Host 保存的检查依据，版本过期沿原入口返回冲突后重新读取。原则创建只发布已有合法范围的一个入口。
- **AND** 仅有 Ready 回执查询资格的会话 SHALL 只获得回执读取；工作轮次重复提交和历史查询沿用原请求身份及权限。

### Requirement: Host 能力目录由当前执行入口派生

Host SHALL 从当前 Turn 实际注册集合生成简明目录和按精确名称读取的完整契约。MCP tools/list 使用相同生产者的实际效果声明并提供协议所需的完整工具契约。ACP 继续作为主连接协议。

#### Scenario: Agent 读取当前能力

- **WHEN** 普通 Chat Agent 调用能力目录工具
- **THEN** 默认返回当前 Turn 已准入工具的简明目录与映射，不重复返回全部输入 schema，不暴露另一个 Session 的工具
- **AND** 同一工具 SHALL 不重复注册，目录不扩大任何权限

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

#### Scenario: 成员解析结果与实际工具入口一致

- **WHEN** 受管成员声明已完成适用性解析并建立当前 Turn 的工具入口
- **THEN** 系统 SHALL 两入口反映同一已注册集合、输入、效果与执行边界；被排除的工具不可经目录补成可执行，视图读取资格独立。

### Requirement: MCP 工具忠实声明只读效果

同一生产者 SHALL 为目录与协议声明一致的工具效果。只读提示仅用于确实不写业务、运行时或外界的工具，混合操作不得把整个工具标为只读。按实际能力分别声明破坏性、幂等性及开放世界影响；annotations 不代表已获授权，也不取消执行时校验。

#### Scenario: Agent 发现只读上下文工具

- **WHEN** Agent 通过真实 MCP tools/list 发现 sdable_read_context 或 sdable_list_project_services
- **THEN** SHALL 获取 readOnlyHint=true，调用结果与作用域保持不变

#### Scenario: 写入与失败不获得只读待遇

- **WHEN** Agent 发现混合管理、Definition 准备或生命周期工具
- **THEN** SHALL 获取 readOnlyHint=false，未知或缺省声明不视为只读
- **AND** 调用失败仍返回错误，annotations 不覆盖权限或业务拒绝

#### Scenario: 写入效果按真实行为区分

- **WHEN** 已核实的工具分别只能追加数据、能够覆盖或删除数据，或者包含多种可执行分支
- **THEN** SHALL 按这些分支共同允许的实际效果声明破坏性与幂等性，不再将全部写入等同于破坏性操作
- **AND** 具有请求标识或单个分支去重本身 SHALL NOT 证明整个工具幂等

#### Scenario: 只读与开放世界相互独立

- **WHEN** 工具仅查询受绑定的封闭材料，或只读查询开放的外部实体
- **THEN** 两者 SHALL 分别表达实际开放世界范围，即使 readOnlyHint 相同
- **AND** 未核实的代理工具 SHALL NOT 因本机转发而被声明为封闭范围

#### Scenario: 六个入口拆分后按实际动作声明效果
- **WHEN** 客户端发现拆出的读取入口
- **THEN** 工具目录和 MCP tools/list SHALL 对这些查询发布 readOnlyHint=true、destructiveHint=false；查询状态、列出 Preview 和读取 Ready 回执均不启动执行、占用控制连接或提交请求。
- **AND** 写入口 SHALL 分别声明实际效果。当前 Attempt 的 Preview 查询不新增 Sdable 人工确认；开始、停止、连接和释放仍按各自效果说明，Provider 按已协商权限处理原生审批。

### Requirement: 内置工具身份与文案具有编译期完整性

第一方生产工具 SHALL 使用已登记的稳定身份；测试专用入口单独构造。运行时不得以任意字符串绕过生产目录。

#### Scenario: 生产注册不能绕过工具集合

- **WHEN** 生产代码试图以任意字符串注册内置工具
- **THEN** Rust 编译 SHALL 失败；Web 工具 SHALL 仅能从已校验的注册目录进入传输
- **AND** 测试专用工具 SHALL 使用显式测试构造，不扩大生产可注册集合

### Requirement: Tool instructions explain observed misuse and recovery

工具说明 SHALL 描述真实输入、可观察拒绝和所属 owner 提供的恢复路径。

#### Scenario: Agent follows corrected call examples

- **WHEN** Agent 按工具描述准备读取上下文、等待、点击、连接及提交 Capture
- **THEN** 示例 SHALL 使用真实字段，省略不适用参数，明确拒绝后的恢复步骤而非建议原样盲重试

#### Scenario: Agent 准备已绑定 Change 的修订
- **WHEN** Agent 在 Draft、Running 或 Ready 的已绑定 Change 会话发现 sdable_get_openspec_definition_instructions
- **THEN** 目录、MCP 说明和展示名称 SHALL 告知 Agent 此工具为当前 Change 的标题、Description 或 OpenSpec 修订准备材料，说明 Host 固定目标 commit、保存本轮依据，并返回编写要求和 Current Spec 目录。
- **AND** 说明 SHALL 指出文档修订时如何读取原文并提交提案、重新准备可能替换本轮依据，以及提案需要单独 Human 确认。

### Requirement: 完整方案提交工具提供校验反馈闭环

Host SHALL 仅向合法 Project/Change 绑定发布实际适用的方案工具，保留领域执行结果、原校验诊断和调用身份。业务生成、提交、修订与 Human 确认各由原 owner 决定。

#### Scenario: 按 Session 范围提交候选

- **WHEN** 当前 Session 经有效提交入口请求新建或修订候选
- **THEN** 系统 SHALL 拒绝不匹配的绑定；可推导身份不由 Agent 重报，不将新建自动改作编辑。

#### Scenario: 根据校验结果继续修订

- **WHEN** 提交后文档校验失败且当前执行可继续
- **THEN** 系统 SHALL 在原调用返回文档、路径、原始原因及可定位的问题，允许按所属工具契约修正后重提。

#### Scenario: 校验失败与执行错误分别返回

- **WHEN** 返回文档问题、校验器不可用、并发冲突或持久登记失败
- **THEN** 系统 SHALL 拒绝或失败沿原身份与诊断回传，处理错误附加，仅在所属校验与登记均已成立时报告提交成功，单有合法 JSON 或进程启动不足以证明提交成功。

#### Scenario: 所有接入 Agent 使用同一提交契约

- **WHEN** 已接入的 Agent 生成或修订完整方案
- **THEN** 系统 SHALL 通过一致的发现、schema、提示与桥接提供有资格的项目及修订工具，聊天代码块不构成提交。

#### Scenario: Draft 与运行阶段使用相同修订输入

- **WHEN** 真实 Agent 分别在 Draft、Running、Ready 请求修改 Description 和 OpenSpec
- **THEN** 系统 SHALL 在支持的阶段使用同一修订工具与字段语义，并保留实际基础及诊断。

#### Scenario: 不可修订范围拒绝新提案

- **WHEN** Project 无绑定 Session、其他 Subject Session、Done 或 Cancelled 尝试调用既有 Change 修订工具
- **THEN** Host／Core SHALL 按真实绑定与当前状态拒绝，不通过客户端 Change 引用或工具旧缓存扩大范围
- **AND** Project 的新建候选和简单创建能力 SHALL 保持原权限，不把新建提交自动转换为修改既有 Change

#### Scenario: 项目工作流类别改变

- **WHEN** 项目治理成功保存不同类别的 schema，下一轮向所属项目会话发布 Plan 创建、编辑工具
- **THEN** 两工具 SHALL 保留名称，由方案域提供当前类别的说明、入参和提交处理。已看到旧定义的未受理写入收到刷新提示；其他项目的工具面保持原绑定。

### Requirement: 工具目标和授权依据来自当前 Host 绑定

Host SHALL 从可信的 Session、Turn、Project、Change、Attempt、Workspace 与材料绑定派生目标及授权依据，缺失、冲突或过期时拒绝；调用者不得覆盖这些身份。对外提供可核实的操作描述与实际范围，原生审批与领域命令分别判断。

#### Scenario: 已绑定 Change 的工具说明真实目标

- **WHEN** Host 为已绑定 Change 的有效 Turn 提供治理写入工具
- **THEN** Agent 客户端 SHALL 得到该工具实际作用的 Project、Change、适用的 Attempt 与写入结果说明，以及当前可核对的授权来源或缺口
- **AND** 工具 SHALL 继续由 Host 绑定目标并在调用时校验，不要求 Agent 重复填写这些可推导身份

#### Scenario: 未绑定讨论不生成执行授权

- **WHEN** 当前 Session 未绑定 Change，或当前只有方案准备请求而无适用执行决定
- **THEN** 上下文 SHALL 明确实际 Project 范围及授权缺口，不虚构 Change、Attempt、执行许可或对既有 Evidence 的重试许可
- **AND** 完整 Review 的登记 SHALL NOT 被表达为 Definition 已确认

#### Scenario: 后续 Turn 或恢复刷新范围

- **WHEN** 后续 Turn、恢复后的 Turn 或现有工具面更新需要重新提供上下文
- **THEN** Host SHALL 从当前权威事实重新生成范围与授权说明，并沿既有工具更新机制刷新消费者
- **AND** 过期上下文、另一 Session 的对象引用或历史许可 SHALL NOT 改变实际调用目标和准入结果

#### Scenario: 伪造声明不能扩大范围

- **WHEN** Agent 参数、材料正文或工具调用夹带其他目标、伪造授权文本或过期依据
- **THEN** Host SHALL 按实际绑定和领域规则处理；越界或不适用的写入 SHALL 被拒绝且目标不发生写入
- **AND** 错误 SHALL 保留所属边界的拒绝身份，不伪称为客户端已经作出的审批决定

#### Scenario: 多个工具共享同一范围说明

- **WHEN** 当前 Turn 注册多个 SDable 工具或上游代理工具
- **THEN** 每轮上下文 SHALL 只有一份当前目标和授权依据的共享投影，各工具 SHALL 不再逐个附加相同快照
- **AND** 工具本身的独有前置条件、危险效果、输入契约及失败恢复说明 SHALL 保留，原生审批 SHALL 继续由原 Provider 决定

#### Scenario: 原生审批不能证明消费共享说明

- **WHEN** 当前客户端无法证明其原生审批器读取了共享上下文
- **THEN** 系统 SHALL 保留该证明限制，SHALL NOT 把说明已发送声明为审批已理解或已批准
- **AND** 实际审批请求 SHALL 沿原权限通路保留可读目标与请求事实，Host/Core 的准入不依赖客户端是否展示共享说明

### Requirement: Agent 原生 Git 不建立第二治理权威

原生 Git SHALL 使用实际工作区与 Provider 权限，不产生第二份 Sdable 治理回执或重新开放旧 Git 工具。

#### Scenario: 旧 Git 工具调用失效

- **WHEN** Agent 读取工具面或调用旧 sdable_git_* 名称
- **THEN** 工具面 SHALL 无这六项，旧调用 SHALL 明确不可用且无 Git 效果
- **AND** 通用工具与认证范围 SHALL 保持原准入，不用旧协议、别名或兼容 handler 转发

### Requirement: Host 以 SessionRoleContract 与 TurnSurface 声明角色与每轮工作面

SessionRoleContract SHALL 持有 Session 范围的角色及其 revision；每轮捕获实际 TurnSurface、工具身份、必要上下文和批准策略。按当前 Turn 的角色与实际发布集合校验，并执行原 handler 的业务准入。角色名称、模型声明或 Provider 目录本身不授权。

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

### Requirement: 受管工具和视图按声明成员确定适用性

Host SHALL 按声明解析当前会话适用的工具。对每个声明了业务视图的 SessionFeature，只要该视图对应的工具中至少一项适用，Host 就将该视图投影为已启用；全部不适用时停用。工具适用性取自会话的能力规则，空闲或 Turn 结束可继续解析。只有实际发布的合法工具可执行。处理操作、资源及视图状态由各自 owner 持有。

#### Scenario: 完整声明目录通过同一入口装配

- **WHEN** 系统装配一个有效会话的工具与操作区业务视图
- **THEN** 系统 SHALL 每个发布工具可追溯至适用声明，包含目录和 Preview 转发，不另设例外入口。

#### Scenario: 工具与视图可以独立出现

- **WHEN** 当前会话具有某视图对应的工具，但尚无该视图可展示的材料
- **THEN** 系统 SHALL 将视图投影为已启用，界面按运行时材料决定是否展示入口。材料为空不影响合法工具，读取视图不授予工具或 Human 决定。

#### Scenario: 声明遗漏或引用无效

- **WHEN** 受管工具或业务视图缺少成员声明，或声明引用不存在的成员
- **THEN** 系统 SHALL 发现缺失的生产成员或无效引用时指出具体声明，拒绝无效装配，不获得默认权限。

#### Scenario: 同一成员被重复引用

- **WHEN** 多个适用声明引用同一个稳定工具或视图身份
- **THEN** 系统 SHALL 相同身份和条件只形成一个入口；同身份冲突须失败，不按登记顺序覆盖。

### Requirement: 会话装配使用权威环境并保持调用准入

工具面 SHALL 依据实际 Session、Change 和执行身份构建；无 Change 时阶段不适用。调用时按原绑定和当前资格判定。支持受管聊天工具的非 reviewer 会话 SHALL 均可使用 `sdable_create_definition_plan` 提交所属 Project 的独立方案，包括主执行与委派执行。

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
- **THEN** 系统 SHALL 总体讨论和 Settings 分别取得适用工具，提及其他 Subject 不改变绑定。

#### Scenario: 展示后权威状态发生变化

- **WHEN** 工具已被注册后原 Turn 结束，或者 Stage、目标范围、资格或权限发生变化，随后收到旧调用
- **THEN** 原执行边界 SHALL 按当前事实拒绝不再允许的调用，并保留原请求归属及真实错误
- **AND** 系统 SHALL NOT 为使旧调用成功而恢复已失效入口、重绑到新 Turn 或自动重放

#### Scenario: 环境读取失败或身份无法确认

- **WHEN** 当前装配所需的范围、阶段或执行身份读取失败或无法确认
- **THEN** 系统 SHALL 缺失必要适用事实时保留原因，关闭依赖它的新增入口，保留其他合法只读材料；同 Session 显式重读成功后才能更新。

#### Scenario: worker 在已绑定的 Change 中另提方案

- **WHEN** Human 要求绑定 Change A 的 worker 在本会话另提独立方案 B，worker 提交完整有效的方案
- **THEN** Host SHALL 返回 B 的独立方案和版本身份，登记来源为当前 Session，创建意图归所属 Project。A 的 Definition 与执行阶段保持原值。

### Requirement: 专项工具以草稿和直接前序决定本次 Plan 创建依据

系统 SHALL 在获准的 initiative SessionFeature 发布声明、关联、整组送审，并在 sdable_create_definition_plan 接受可选 initiativePlanId 和 dependsOn。

#### Scenario: 独立与专项根节点

- **WHEN** create_plan 省略专项字段，或提供草稿且直接前序为空
- **THEN** 前者沿用现行独立登记，后者在草稿固定提交校验并向该草稿写入成员。

#### Scenario: 依赖已提交成员

- **WHEN** B 的 review 携带草稿和 A 的身份，B 修改 A 新增的 R
- **THEN** Host 当场预演，通过后在同次提交写入 B 版本、归属与边，返回确切依据；失败保留原草稿并返回可修正诊断。

#### Scenario: 继续已有工作

- **WHEN** Agent 从来源会话恢复草稿，关联已有 Plan 或 Change，显式送审
- **THEN** 回读已提交成员，关联时只需已有引用与前序；整图校验通过后返回唯一可审阅版本。

### Requirement: 本轮输入包含适用 Feature 的职责指引

Host SHALL 在向 Agent 提供本轮输入时，按实际发布工具所属的 SessionFeature 匹配提示声明。声明所需 Feature 全部具备即命中，每份命中提示在本次输入中出现一次。计划指引依次声明为 [Plan]、[Initiative]、[Plan, Initiative]，分别说明方案职责、专项职责和拆分依据。

#### Scenario: 总览与绑定 Change 的会话同时具备两项能力

- **WHEN** Changes 总览或绑定 Change 的普通 Session 本轮同时具备 Plan 和 Initiative
- **THEN** 首次工具调用前的实际输入 SHALL 包含三份指引各一次，其他可用 Feature 不影响命中。绑定 Change 的会话只获得自身范围适用的操作说明。

#### Scenario: 工作流或角色缩小可用范围

- **WHEN** 当前工作流只发布 Plan，或独立评审会话两项能力都未发布
- **THEN** 前者 SHALL 只收到方案指引，后者收到零份计划指引；恢复会话后的新 Turn 按该轮已发布能力取值。

### Requirement: 明确的计划请求按实施和验收边界选择交付方式

Agent SHALL 在 Human 明确要求出具计划时，综合一个 worker 完整实施的可行性、Human 验收负担和拆分后的交接成本，选择足以覆盖目标的最少方案数，并沿本轮可用入口提交。仅讨论可行性时继续讨论。各成员的验收结果、直接依赖和交界行为应能明确归属。

#### Scenario: 多处改动共同交付一个结果

- **WHEN** Human 在绑定 Change 的普通 Session 明确要求为一项新工作出计划，几个上下文共同实现一项可连贯实施、整体验收的结果
- **THEN** Agent SHALL 将实现步骤、失败处理和验证写入一份 Project 方案并登记，沿原来源 Session 返回可审阅版本。

#### Scenario: 多组场景需要分开实施和验收

- **WHEN** 同一目标包含可分别验收的结果，交给单个 worker 容易遗漏具体场景，按责任拆分后各成员及其交界均有明确验收归属
- **THEN** 两项能力均可用时，Agent SHALL 建立专项草稿，按实际直接依赖登记成员并提交整组审阅。仅有 Plan 且交付确实需要专项时，Agent SHALL 说明拆分依据、建议边界和当前工作流限制，保留该组织意图。
