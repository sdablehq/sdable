## MODIFIED Requirements

### Requirement: Provider permission mapping is negotiated before prompting

Host SHALL 在新建、恢复和后续 Turn 对受支持意图应用 Provider mapping。对于需要设置原生权限模式的 Provider，配置值 SHALL 被声明并确认所请求的 currentValue；使用 native Session mode 时该模式 SHALL 被声明且 session/set_mode SHALL 成功。缺失、拒绝或降级 SHALL 阻止 prompt 并允许之后显式重试。Cursor SHALL 使用 agent。OpenCode 的原生 Session mode SHALL 由 OpenCode 当前 Agent 配置及已恢复 Session 决定；Host SHALL NOT 将权限意图映射为 build 或任何插件 Agent 名称。Change stage 或消息来源 SHALL NOT 被用于选择 read-only 模式；这些模式 SHALL NOT 被解释为原生自动审核。Claude SHALL 将 approveForMe 映射 auto、requestApproval 映射 default、fullAccess 映射 bypassPermissions。Codex mapping SHALL 区分 Human reviewer、auto reviewer 与 fullAccess，并以实际 connector 的协商和 Turn 配置语义为依据；SHALL NOT 把 Human 与自动审核都配置为同一原生审核方式或只依赖启动环境覆盖每轮配置。UI SHALL NOT 按 mode ID 的自然语言推断 sandbox。

#### Scenario: Configure a supported Provider mode

- **WHEN** Human 提交受支持权限意图
- **THEN** 对需要设置原生权限模式的 Provider，Host SHALL 在 prompt 前配置并确认实际声明的值，包括恢复后的 Session；OpenCode SHALL 保留原生 Agent 与权限策略，并路由实际权限请求
- **AND** 原生审批、sandbox 和 reviewer 的有效语义 SHALL 与该 Provider 已验证的 mapping 一致

#### Scenario: Provider omits rejects or downgrades a mode

- **WHEN** 本次权限映射要求的原生模式缺失、被拒绝或返回不同配置值
- **THEN** Host SHALL 在 prompt 前失败
- **AND** Human MAY 显式重试受支持意图，而不改变此前 Turn、切换 Provider 或静默提升权限

#### Scenario: Codex separates Human and automatic review

- **WHEN** Human 分别选择请求批准与帮我批准，或其子任务继承相应源 Turn
- **THEN** 实际 Codex Turn SHALL 分别使用 Human reviewer 与 native automatic reviewer
- **AND** 同一普通 sandbox 下的 reviewer 差异 SHALL 保持，历史名为 read-only 的模式 ID SHALL NOT 被宣称为材料只读

### Requirement: 本地 Agent 接入统一 ACP Host 并按协议协商能力

系统 SHALL 以一个 Provider-neutral ACP Host 负责本地 Agent 的 JSON-RPC stdio 传输、协议初始化、Session 建立或恢复、Turn 更新归一化、取消、Permission 响应和 SDable MCP ToolGateway 连接。Provider Profile SHALL 仅提供可执行身份、启动参数、环境策略和经过协商的扩展能力；它 SHALL NOT 创建第二套 Agent、Session、Transcript 或生命周期权威。

系统 SHALL 仅在实际初始化结果证明所需能力时启用 `session/resume`、图片输入、模型选择、Reasoning Effort 或 Provider 扩展。缺失能力 SHALL 关闭对应操作并明确报告，不得使用 Transcript recovery，且 SHALL NOT 由 Provider 名称、静态期望或历史成功推断。

系统 SHALL 只接纳本 Host 已实现的协议版本；协商出其他版本或没有返回版本时 SHALL 失败关闭并保留诊断，且 SHALL NOT 把更新的草案版本默认视为兼容。

#### Scenario: Provider 支持 Session resume

- **WHEN** 已连接 Agent 在 ACP 初始化时声明 `session/resume` 且持久化 Provider Session 的 Workspace 身份仍匹配
- **THEN** Human 明确 reconnect 时 Host MAY 恢复该 Provider Session
- **AND** SDable Session 身份、治理事实和 Project 范围 SHALL 继续作为上层权威；仅 resume 时 SHALL 明确无历史

#### Scenario: Provider 不支持 Session resume

- **WHEN** 已连接 Agent 同时缺少 load/resume 或既有 Provider Session 无法安全恢复
- **THEN** Host SHALL 保留原 Provider 身份并报告不可用，SHALL NOT 建立替代 Provider Session 或从本地 Transcript 注入恢复上下文
- **AND** SHALL NOT 假装旧 Provider Session 已恢复、读取完整 Provider 历史或在重启后自动继续 Turn

#### Scenario: Provider 请求 Permission

- **WHEN** ACP Provider 在 Turn 中请求文件系统、命令或 Tool Permission
- **THEN** Host SHALL 按已协商原生审批语义及既有角色/工具准入处理，保留实际操作、选项与环境授权范围，无法确认的协议身份 SHALL 失败关闭
- **AND** 原生批准 SHALL NOT 改变 SDable Project/Workspace 归属、Change Stage、Evidence、Definition、Ready、Accept 或账号/治理工具权限；允许指定外部路径或网络访问 SHALL NOT 将该资源纳入托管工作区或赋予额外领域权力

#### Scenario: Provider 能力不完整

- **WHEN** 一个已发现 Provider 无法证明文本流、结构化 Tool 生命周期、Stop、错误分类、持久化往返和 Session continuation 的完整合约
- **THEN** 系统 SHALL 将其保持为配置或检测能力而非 Chat-capable Agent
- **AND** 界面 SHALL NOT 因安装存在或认证成功而展示不可工作的 Composer 能力

#### Scenario: 协议版本不被支持

- **WHEN** Agent 在初始化时协商出本 Host 未实现的协议版本，或没有返回版本
- **THEN** Host SHALL 失败关闭并报告协商到的版本与支持版本
- **AND** SHALL NOT 使用未协商的私有路径继续连接

### Requirement: Operation 决定对话连接复用与治理工具范围

系统 SHALL 由 Core 决定 Session 的 Operation 边界：新 Operation SHALL 建立新的 SDable Session 并在其上建立或恢复 Provider Session；同一 Operation 内的多个 Turn SHALL 复用同一 Provider Session，SHALL NOT 因为工具面变化而重新协商 Provider Session。治理工具面 SHALL 按当前 Operation 与权威状态投影，并在变化时通知对端。

#### Scenario: 进入新的执行 Operation

- **WHEN** Change 从讨论进入执行
- **THEN** 系统 SHALL 建立新的 SDable Session 与 Provider Session，其上下文只包含 confirmed Definition、工作区事实、有效决策与执行结果
- **AND** 前一个 Operation 的 Provider Session SHALL NOT 被复用

#### Scenario: 同一 Operation 连续 Turn

- **WHEN** 同一 Operation 内连续发送多个 Turn
- **THEN** Host SHALL 复用同一 Provider Session 与同一会话级工具桥接
- **AND** 每个 Turn SHALL 解析其当前的工具与权威状态，SHALL NOT 重建会话

#### Scenario: 治理工具面随阶段变化

- **WHEN** 当前 Operation 或阶段变化导致可用治理工具集合变化
- **THEN** 系统 SHALL 更新工具面并通知对端重新读取
- **AND** 已经不适用的工具调用 SHALL 失败关闭，不产生写入

### Requirement: 普通对话历史归 Provider 持有

Core SHALL 持久化 SDable Session、Turn、轻量锚点、未决交付与治理事实；Agent SHALL 持有普通正文。Host SHALL 以单一进程内缓存投影 Agent 历史与实时输出，界面不得形成第二权威。正常 Store SHALL NOT 持久化完整 Transcript、正文 checkpoint 或分支副本。

#### Scenario: 首次启动存在旧 Session JSON

- **WHEN** 已登记维护来源包含旧 Session JSON 或数据库且业务尚未开放
- **THEN** 维护执行器 SHALL 按会话所有权转换规则保留受支持的 Session、Turn、未决交付、治理事实与幂等命令记录，将旧完整正文留在备份，并在验证后发布当前项目库
- **AND** 后续运行 SHALL 只读取 SQLite，SHALL NOT 双写、兼容读取或在数据库失败时回退到 JSON
- **AND** 对于字段引入前已具有 completed、failed 或 interrupted 终态但缺少 outcome 的 Turn，Core SHALL 从该既有终态确定性补齐 terminal phase 与对应 outcome，而 SHALL NOT 将其误判为活跃 Turn 或改写可视 Transcript

#### Scenario: 旧 Session JSON 导入失败

- **WHEN** 旧 JSON 无法解析、包含已退役内容或任一数据库写入失败
- **THEN** Core SHALL 保持旧源文件可供恢复且不暴露部分导入的 Conversation Store
- **AND** Host SHALL 呈现启动恢复诊断而不是建立空白 Store 覆盖旧数据

#### Scenario: 重启后读取原 Agent 历史

- **WHEN** Human 在 App 重启后打开已有 Provider 绑定的对话，且 Provider 声明并成功执行历史读取
- **THEN** Host SHALL 按原 Provider Session 身份取得历史并供页面展示
- **AND** 普通对话正文 SHALL 只进入进程内展示缓存，SHALL NOT 写入 Sdable 的正常持久 Store
- **AND** 读取历史 SHALL NOT 接纳新 Turn 或自动继续旧 Turn

## ADDED Requirements

### Requirement: 原生权限请求保留操作与可选决定

Host SHALL 将实际 ACP 权限请求无损关联到原连接、Provider Session、SDable Session、Turn 和工具调用。现有 Permission 交互 SHALL 保存可审阅的实际 toolCall 详情、有效 Provider 元数据及完整 options；同一工具投影可用于补齐被省略字段，但不得跨身份猜测操作。Human 回应 SHALL 为原请求的 selected optionId 或 cancelled；option kind SHALL 仅作为提示，不代替 optionId、标签和明确授权范围。Host SHALL NOT 将该请求压成标题与布尔值，不按相同 kind 自动挑选选项。未知展示分类 SHALL 保留原始标签和可查看资料，非法结构 SHALL 失败并保留诊断。

#### Scenario: Human 选择原生授权选项

- **WHEN** Provider 提供命令、文件、网络或额外权限请求以及可选决定
- **THEN** Human SHALL 能看到实际提供的操作、理由、范围和原生选项，选中项 SHALL 以原 optionId 回到原请求
- **AND** Turn、Session、严格自动审核等实际不同项 SHALL 保持不同；未暴露的权限子集 SHALL NOT 被 UI 合成

#### Scenario: 选项不存在或协议结构无效

- **WHEN** 回答的 optionId 不属于原请求，或请求含重复 optionId、无效身份或已知扩展的非法结构
- **THEN** Host SHALL 拒绝该输入并返回所属边界的结构化错误
- **AND** SHALL NOT 默认允许、回退第一个选项或把错误伪装成 Human 拒绝

#### Scenario: 同一 Turn 有多个原生权限请求

- **WHEN** 同一有效 Turn 同时产生多个不同原生权限请求
- **THEN** Host SHALL 独立保存每个请求并按稳定接纳顺序投影；相同 kind 的不同原生选项 SHALL 保持独立
- **AND** 回答一个 SHALL NOT 消耗另一个，也不要求父 Agent 转述或串行协调批准

### Requirement: 权限等待不阻塞传输且由执行生命周期收束

ACP reader SHALL 继续处理协议事件、取消和连接关闭，不得在读取线程内等待 Human。既有 Host interaction owner SHALL 管理请求有效性与可取消完成；transport SHALL 只负责原连接回包相关性。回答 SHALL 先按既有 Session 原子写入接纳事实，再交付原请求。取消、明确拒绝、校验/存储失败、传输失败与执行结果未知 SHALL 保持可区分。导航离开 SHALL NOT 回答请求；有效连接上的 Human 等待 SHALL 不因通用计时器自动允许或拒绝。源 Turn/连接失效 SHALL 终止等待并拒绝迟到回答。

#### Scenario: 等待时仍接收事件和关闭

- **WHEN** 权限请求尚未回答而 Provider 发送其他事件、结束 Turn 或关闭连接
- **THEN** Host SHALL 继续读取并按原 owner 收束受影响请求
- **AND** 不可再回答的请求 SHALL 从可操作投影移除，失败 SHALL 返回原执行和适用的父流程

#### Scenario: 回答与停止或重复提交竞争

- **WHEN** 同一请求收到重复/冲突回应，或回答与 Stop、源 Turn 结束、连接替换并发
- **THEN** Host SHALL 只接纳仍有效身份的一次明确决定；相同已接纳回应不得再次交付执行，冲突或迟到回应 SHALL 拒绝
- **AND** 系统取消 SHALL 使用实际协议取消语义，不伪装为 Human 选择拒绝；其他 Session 的请求保持不变

#### Scenario: 回答持久化或回包失败

- **WHEN** 保存 Human 回答失败，或保存成功后原连接回包失败/执行结果未知
- **THEN** 保存失败 SHALL 不发送允许并保留仍有效输入；已保存回答 SHALL 保留，其交付失败或未知 SHALL 单独报告
- **AND** SHALL NOT 宣称 Provider 已执行，也不自动重发批准、命令或 prompt；次生收尾错误 SHALL 复用 handling_failed 保留主因

#### Scenario: 重载或重启后查看审批

- **WHEN** UI 重载、用户重新进入会话，或 Host 进程已经重启
- **THEN** UI 重载 SHALL 从 Host 原活请求重建；Host 重启 SHALL 只恢复已存历史与治理事实，不恢复旧回包通道
- **AND** 历史记录 SHALL NOT 自动转为可回答请求或触发执行；无可用新审批通道 SHALL 明确失败而非无限等待

### Requirement: 自动审核拒绝仅通过已验证原生能力继续

Host SHALL 从已支持的结构化 ApprovalReview 元数据展示原生结果和理由，保留拒绝、超时与中止区别。普通错误或自然语言 SHALL NOT 建立权限请求。原生 denied-action 精确重试 SHALL 仅在当前 connector 已暴露、协商并验证其完整语义时可用；其目标、次数和再次审核 SHALL 由原生实现控制。未支持 SHALL 如实不可用，不用提升权限、另一连接、重建 Session、正文批准标记或自制 reviewer 模拟。

#### Scenario: 拒绝与超时保持原始含义

- **WHEN** 自动审核返回拒绝、超时或中止，或普通工具返回 Permission denied
- **THEN** UI SHALL 展示实际结构化状态和已提供原因；只有真实 request_permission 才建立待批准请求
- **AND** 超时 SHALL NOT 被解释为已证明不安全，明确拒绝 SHALL NOT 被自动改写为 Human 批准

#### Scenario: 有或没有精确重试能力

- **WHEN** Human 查看一个原生自动审核拒绝
- **THEN** 已验证原生能力可用时 SHALL 仅对该拒绝提供精确重试决定并继续原生审核；否则 SHALL 明确无该入口
- **AND** 普通对话、切换权限意图和界面按钮 SHALL NOT 被解释为对历史拒绝的原生精确授权

### Requirement: OpenCode 主 Agent 选择与权限意图分离

Host SHALL 通过既有 ACP 连接使用 OpenCode 返回的原生 Session 配置。在没有显式 Agent 选择的现有产品路径上，Host SHALL 保留对端 currentValue，SHALL NOT 主动发送 mode 设置、选择首个候选或维护 Agent 名称白名单。对端没有提供可选 mode 时，Host SHALL 允许 OpenCode 使用其原生默认行为。该规则 SHALL 同时适用于原生 build/plan、插件提供的主 Agent、新建、加载、恢复和后续 Turn。Host SHALL NOT 修改用户 OpenCode 或插件配置，SHALL NOT 在生产启动中禁用插件来消除模式不匹配。

模型和推理强度 SHALL 继续通过实际声明的 ACP 配置项设置；显式值无效或设置被拒绝 SHALL 在 prompt 前失败，SHALL NOT 被删除、替换或回退。当前产品没有独立主 Agent 选择入口，本 Requirement SHALL NOT 引入新的持久字段、UI 选择器或 Session 模式副本。

OpenCode SHALL 拥有原生工具 allow/ask/deny 策略。Host SHALL 将实际 request_permission 交给既有权限交互 owner，保留原 optionId、范围、拒绝与取消语义；SHALL NOT 从 Agent 名称推断授权，也不自动批准请求。Evidence Review 和精确 ToolGateway 准入 SHALL 保持既有边界。原生配置预先允许的操作 SHALL NOT 被宣称为逐次经过 Human 审批。

#### Scenario: 原生与插件提供默认 Agent

- **WHEN** OpenCode 新建 Session 并返回原生或插件主 Agent，或未提供 mode 配置项
- **THEN** Host SHALL 使用该原生 Session 发出 prompt，且不发送 mode 设置
- **AND** build 不在候选列表中 SHALL NOT 单独导致回合失败；模型与推理强度仍按实际请求设置

#### Scenario: 恢复与后续 Turn 保留 Agent

- **WHEN** 同一 Provider Session 被加载或恢复，或继续下一 Turn
- **THEN** Host SHALL 保留 Provider 的当前 Agent 和同一 Session 身份
- **AND** SHALL NOT 将恢复出的 Agent 重置为 build、插件默认值或任何本地缓存的模式

#### Scenario: 原生权限决定独立于 Agent 选择

- **WHEN** 原生或插件 Agent 对受控操作发出有效 ACP 权限请求
- **THEN** Host SHALL 将所选原 optionId 或 cancelled 回到原请求
- **AND** 拒绝或取消 SHALL NOT 被转换成批准；模式保持不变；新建和恢复路径 SHALL 遵循同一规则

#### Scenario: 显式配置无效时拒绝并可重试

- **WHEN** 显式请求的模型或推理强度未被声明，或 Provider 拒绝设置
- **THEN** Host SHALL 在 prompt 前返回原配置错误，不通过变换 Agent 模式消除错误
- **AND** 之后显式提交有效配置 SHALL 能沿既有 Session 建立或恢复路径重试
