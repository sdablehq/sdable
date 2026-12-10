## MODIFIED Requirements

### Requirement: 本地 Agent 接入统一 ACP Host 并按协议协商能力

公共 ACP SHALL 提供 JSON-RPC stdio、初始化、标准 Session 操作、更新、取消及原请求回应。Provider profile 声明启动输入与协商扩展；所属 Provider 适配器 SHALL 按当前连接能力选择原生操作，将请求、事实与错误映射到 Sdable 契约。Sdable Host SHALL 持有活动连接、编排业务操作与治理工具接入，按原 Session、Turn 和请求归属发布结果。

#### Scenario: Provider 支持 Session resume

- **WHEN** 已连接 Agent 在 ACP 初始化时声明 `session/resume` 且持久化 Provider Session 的 Workspace 身份仍匹配
- **THEN** 系统 SHALL 同工作区原绑定声明 resume 且适用时可显式恢复同一 Provider Session；分别报告续聊与历史可回放。

#### Scenario: Provider 不支持 Session resume

- **WHEN** 已连接 Agent 同时缺少 `session/load` 与 `session/resume`，或既有 Provider Session 无法安全恢复
- **THEN** 系统 SHALL 无 load/resume 或无法安全恢复时保留原身份与原因，不新建替代会话、不从本地正文补造、不在重启后续派。

#### Scenario: Provider 请求 Permission

- **WHEN** ACP Provider 在 Turn 中请求文件系统、命令或 Tool Permission
- **THEN** 系统 SHALL 只沿原请求的真实操作、选项和范围回应，验证 Session/Turn/角色与选项；原生批准不改变领域权限，不单凭路径在项目外拒绝正常原生请求。

#### Scenario: Provider 能力不完整

- **WHEN** 一个已发现 Provider 无法证明文本流、结构化 Tool 生命周期、Stop、错误分类、持久化往返和 Session continuation 的完整合约
- **THEN** 系统 SHALL 缺少文本、工具生命周期、Stop、错误、持久化往返或 continuation 证明时仅允许配置/检测，不授予 Chat-capable。

#### Scenario: 协议版本不被支持

- **WHEN** Agent 在初始化时协商出本 Host 未实现的协议版本，或没有返回版本
- **THEN** Host SHALL 失败关闭并报告协商到的版本与支持版本
- **AND** SHALL NOT 使用未协商的私有路径继续连接

#### Scenario: 断开的旧连接收到迟到事实

- **WHEN** 同一 Sdable Session 已绑定新连接，旧连接的对端请求或结果迟到
- **THEN** Host SHALL 保持原连接和原操作的归属，只向有效原请求回应；迟到事实不能结算新操作。

### Requirement: Provider 能力矩阵显式化且方言解析归属 Provider

已初始化的协议连接 SHALL 提供可查询的 supported、unsupported(reason)、unknown 与 failed 能力事实。适配器解释 Provider 方言，公共 Session 和工具消费归一化结果。适用性不得仅由品牌推得。私有回执的适用范围和含义 SHALL 由所属适配器依据该连接的契约解释。不同连接器使用相同字段时，各家分别提供本次操作成立的依据。

#### Scenario: 初始化后能力矩阵可查询

- **WHEN** 一个 Provider 连接完成 ACP 初始化和能力协商
- **THEN** 系统 SHALL 提供协商与当前适用契约的矩阵并区分四种状态；支持状态与本 Turn 当下可用性分别记录。

#### Scenario: 单 Provider 能力不要求其他 Provider 补齐

- **WHEN** 某一能力仅由单个 Provider 适配器实现且其他 Provider 已证实不支持
- **THEN** 该单 Provider 实现 SHALL 被视为有效能力，其他 Provider SHALL 保留 `unsupported(reason)` 或 `unknown`
- **AND** 其他已成立能力 SHALL 继续可用，SHALL NOT 要求不支持的 Provider 伪造实现或返回占位数据

#### Scenario: 不支持或未知不伪造事实

- **WHEN** 聊天用时、完成时刻、消息阶段、elicitation、MCP 身份或其他可选事实对应的能力为 `unsupported` 或 `unknown`
- **THEN** 系统 SHALL 缺失能力不产生估算的原生事实；消费方保留缺失或未知。

#### Scenario: Provider 方言只在适配器解释

- **WHEN** Provider 发送私有原生事实、MCP 调用/授权标记、工具命名、elicitation 或空闲关闭信号
- **THEN** 只有所属 Provider 适配器 SHALL 解释该方言并映射为公共契约
- **AND** 中央逻辑 SHALL 消费归一化事实；新增或移除 Provider 时 SHALL NOT 需要修改中央 Provider 名称分支

#### Scenario: 未知不被当作不支持

- **WHEN** 某能力尚无实际声明、实现或探测证据
- **THEN** 系统 SHALL 明确不支持和未能确认分别返回，未知不是永久禁用或授权依据。

#### Scenario: 安装声明与目标声明不一致

- **WHEN** 当前安装的连接器声明缺少 Host 已实现的某项能力，而仓库目标连接器声明包含该能力
- **THEN** 系统 SHALL 将差异记录为连接器交付/升级事实，并保留当前连接的真实能力状态
- **AND** SHALL NOT 因 Provider 名称、历史成功或目标声明而宣称该能力已支持，也 SHALL NOT 将其解释为 Provider 永久不支持

#### Scenario: 两家连接器返回同形的私有回执

- **WHEN** 两家连接器使用同名私有字段，只有其中一家对本次操作协商了该字段的消费确认语义
- **THEN** 只有该家的适配器 SHALL 在核对原操作归属后据此报告已消费；另一家的同形字段不能据此结算输入
- **AND** Host SHALL 按各自适配器报告的事实处理原输入，消费未知时保留原身份与诊断

### Requirement: Provider permission mapping is negotiated before prompting

Core 定义权限意图。适配器 SHALL 在新建和恢复的 Session 派发前应用并核实本家可表达的意图，返回确认结果或失败。阶段和消息来源不能替代权限选择。

#### Scenario: Configure a supported Provider mode

- **WHEN** Human submits a supported intent
- **THEN** 系统 SHALL 在新建或恢复的 Session 中确认 Provider 实际接受所需模式，保留配置确认。

#### Scenario: Provider omits rejects or downgrades a mode

- **WHEN** a mode is absent, rejected, or acknowledged with a different config value
- **THEN** Host SHALL fail before prompt
- **AND** Human MAY explicitly retry a supported intent without changing the earlier Turn

### Requirement: Agent 内部重试由所属 Provider 解释

系统 SHALL 通过既有 ACP 连接接收 Agent 内部重试与终止失败事实，由所属 Provider 按实际支持的原生契约解释，再提供给公共会话投影。重试执行、退避与原生恢复 SHALL 继续归 Agent 所有；Host SHALL NOT 为观测而重发 Prompt、切换模型或建立第二连接协议。未获证实的连接保留未知。支持范围 SHALL 区分实际协议、运行版本与验证覆盖。

#### Scenario: 不同 Agent 提供同一类重试事实

- **WHEN** 适用连接明确报告当前轮次内部重试
- **THEN** 所属 Provider SHALL 将其映射为同一公共观测语义，保留源原因及可取得的进度
- **AND** 公共层 SHALL 不解释各家私有字段或控制原生重试策略

#### Scenario: 未提供重试观测

- **WHEN** 当前 Agent 或运行版本没有明确且适用的重试观测契约
- **THEN** 系统 SHALL 没有可验证原生重试观测时，保持该能力未知或无支持，不从静默或普通输出猜测重试或计时。

#### Scenario: 最终响应携带失败事实

- **WHEN** 已支持的 Provider 在最终响应元数据中明确报告当前轮次失败，即使协议停止原因为普通结束
- **THEN** 所属 Provider SHALL 将该明确失败传递给既有结算 owner，保留同一来源诊断
- **AND** 系统 SHALL 不仅凭普通结束字段将其当作成功，也不将有明确终态的失败改写为未知结果

### Requirement: Agent 连接通过原生权限访问真实 Git 资源

连接 SHALL 消费 execution-workspace 已解析的 worktree、private gitdir、common-dir 等必要实际资源，按原角色和 Provider 原生权限运行。只有资源身份变化或实际失败才走所属恢复。

#### Scenario: 新建恢复与冷历史

- **WHEN** Git Workspace 以原 requestApproval、approveForMe 或 fullAccess 新建、恢复或读取冷历史
- **THEN** Host SHALL 使用真实 Git 资源与原生权限映射，保留原逻辑 Session 与 Provider Session
- **AND** SHALL 不依赖 Git 专属厂商或权限档门禁、旧 launch fields 或旧 Prompt 重放

#### Scenario: Reviewer 与子 Agent 保留原角色

- **WHEN** 受控 Evidence Reviewer 启动或子 Agent 继承源 Turn 的 Workspace/权限
- **THEN** Host SHALL 沿原连接和角色合约提供真实 Git 资源，不为 Git 准入改写为 fullAccess
- **AND** 启动成功 SHALL 不被宣称为材料只读、Ready 或 Accept 证明

#### Scenario: 共享引用与 packed refs 写权限

- **WHEN** linked worktree 的原生命令需要写 common-dir 的引用、packed-refs 或 packed-refs.lock
- **THEN** Provider SHALL 按原权限机制处理完整实际范围，批准后可执行，拒绝或取消保留原含义
- **AND** Host SHALL 不因旧 private/objects/sdable refs 子集遗漏而制造假支持，也不自动提升权限

#### Scenario: 原连接基础更新

- **WHEN** 仍持有已退出 Git 隔离基础的原连接需要再次使用
- **THEN** 原 owner SHALL 收束不兼容基础并沿原 Session/providerSession 建立适用连接，失败保留原身份与诊断
- **AND** SHALL 不重放旧 Prompt、不自行切 Provider、不把未确认关闭当作已释放

#### Scenario: 热会话复用已解析资源

- **WHEN** Session 的工作区身份、权限范围与连接基础未被所属 owner 更新或失效
- **THEN** 后续普通输入 SHALL 复用已解析的必要 Git 资源，不重复执行 Git 身份发现
- **AND** 用户在外部静默替换内部路径的即时发现不属于热发送保证；实际资源访问失败 SHALL 保留诊断，不猜测新路径、扩大权限或重放输入

## REMOVED Requirements

### Requirement: Agent catalog 通过最全面官方接口逐维映射

**Reason**: 按领域结果与原生协议拆分责任。

**Migration**: 公共场景移至「模型目录与所选参数按有效来源分别返回」，专有场景归 provider-cursor 与 provider-opencode。迁移对应 Scenario 的 coverage 和现有用例。

### Requirement: OpenCode 按已确认的大版本读取模型与能力

**Reason**: 按领域结果与原生协议拆分责任。

**Migration**: 完整 Requirement 与全部 Scenario 转交 provider-opencode。迁移对应 Scenario 的 coverage 和现有用例。

### Requirement: OpenCode 模型选择展示服务提供方

**Reason**: 按领域结果与原生协议拆分责任。

**Migration**: 完整 Requirement 与全部 Scenario 转交 provider-opencode。迁移对应 Scenario 的 coverage 和现有用例。

### Requirement: Provider projects the TurnSurface before prompting

**Reason**: 按领域结果与原生协议拆分责任。

**Migration**: 公共场景移至「正式派发前确认本轮工具范围与原生策略」，专有场景归 provider-claude 和 provider-codex。迁移对应 Scenario 的 coverage 和现有用例。

### Requirement: MCP 调用归属按 Provider 中立的 Part 事实接收

**Reason**: 按领域结果与原生协议拆分责任。

**Migration**: 全部签发、归属与拒绝场景由「按签发身份验证对话 Part 的 MCP 调用归属」承接。迁移对应 Scenario 的 coverage 和现有用例。

## ADDED Requirements

### Requirement: 模型目录与所选参数按有效来源分别返回

系统 SHALL 让每个 Agent Provider 使用当前认证身份、运行时版本和连接配置边界内最全面的官方读取接口，并将明确声明的模型、推理强度与速度分别映射到统一 catalog。任一维度未被结构化声明时，Host SHALL 保持上游模型标识原样且不推断该维度；该维度缺失 SHALL NOT 清除同一模型已明确声明的其他能力。Provider 返回的扁平 preset 或模型 slug MAY 作为不可分解的模型标识进入选择框，但 SHALL NOT 仅按名称后缀拆分为模型能力。

#### Scenario: catalog 没有声明附加能力

- **WHEN** Agent 的最全面官方读取接口只返回模型标识
- **THEN** 系统 SHALL 只有模型 ID 时仍可选择，未声明维度保持缺失。

#### Scenario: 首次读取目录

- **WHEN** 调用方尚无选定模型
- **THEN** 系统 SHALL 按作用域返回当前接入实际可见的模型；按模型查询参数时才要求目标模型身份。

### Requirement: 正式派发前确认本轮工具范围与原生策略

Host SHALL 将当前 Turn 的角色、已发布工具与授权范围交给所属适配器，并以实际确认决定是否派发；拒绝、缺失或降级保留原输入。

#### Scenario: Provider cannot express the projection

- **WHEN** the selected Provider does not advertise or confirm the required tool-policy projection
- **THEN** Host SHALL fail before prompt with a structured diagnostic
- **AND** Human MAY retry later without silently switching Provider or widening permissions

#### Scenario: History replay does not approve

- **WHEN** Host replays historical tool or permission content
- **THEN** the projection SHALL NOT register a live approval or execute the historical call

### Requirement: 按签发身份验证对话 Part 的 MCP 调用归属

系统 SHALL 把“一次 Sdable MCP 调用属于哪个对话 Part”作为 Provider 可声明的连接能力处理。Host SHALL 在 ACP 初始化中声明支持该归属事实。Provider 连接器 SHALL 仅在实际观察到该次 Sdable MCP 调用的终态结果时，将签发的调用身份附加到对应 ACP tool call 的 `_meta`。

Host SHALL 接收任何 Provider 提供的该事实，并 SHALL 以 Core Turn、ACP tool call Part 归属及持久交互或方案身份验证它。系统 SHALL NOT 以适配器标识、厂商名或运行时名称决定是否接收，也 SHALL NOT 依据 Turn、工具名、调用顺序、时间或文本相似度推断归属。

缺失、格式无效、跨 Session 或跨 Turn、Part 不属于对应助手消息，或找不到同一 Turn 内持久交互／方案的归属 SHALL 保持位置未知。上述情况 SHALL NOT 生成替代锚点、补写位置或部分写入归属。

#### Scenario: 适配器提供可验证归属

- **WHEN** 一个 conversational Provider 在其 ACP tool call 上提供与同一 Turn 内持久交互或方案匹配的调用身份
- **THEN** Host SHALL 验证该 Part 属于同一助手消息且为 tool call，并建立可读取的锚点
- **AND** SHALL NOT 按厂商身份 而忽略该事实

#### Scenario: Provider 未提供归属

- **WHEN** Provider 没有提供调用归属，或声明支持但未在实际 tool call 上携带
- **THEN** 对应交互或方案的位置 SHALL 保持未确认
- **AND** Host SHALL NOT 在 Turn 结束、消息末尾或聊天底部生成推断位置

#### Scenario: 归属与持久事实不符

- **WHEN** 调用身份不属于该 Core Turn 内的持久交互或方案，Part 不属于该助手消息，或同一身份已绑定到不同 Part
- **THEN** Host SHALL 拒绝该归属并保留原状态与诊断
- **AND** SHALL NOT 部分写入、覆盖既有锚点或把拒绝表达为成功

#### Scenario: 历史回放复现同一归属

- **WHEN** Provider 在历史读取中重新发出同一 tool call 并携带同一调用身份
- **THEN** 重载后 SHALL 复现相同锚点且只呈现一次
- **AND** 历史未携带该事实时 SHALL 保持位置未确认，SHALL NOT 按消息顺序或工具名补造

#### Scenario: 归属事实与 Provider 原生历史／Turn 事实分离

- **WHEN** Provider 提供了调用归属，但没有提供用于历史回放或 Turn 时间归属的原生事实
- **THEN** Host SHALL 只使用该调用归属建立锚点
- **AND** SHALL NOT 因缺少原生历史／Turn 事实而关闭该 Provider 的锚点，也 SHALL NOT 把该归属用于历史回放或 Turn 时间归属
