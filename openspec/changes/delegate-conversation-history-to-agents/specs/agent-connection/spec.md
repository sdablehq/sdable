## RENAMED Requirements

- FROM: `### Requirement: 浏览会话不准备 Agent 运行时`
- TO: `### Requirement: 浏览会话仅恢复 Agent 历史`

## MODIFIED Requirements

### Requirement: Provider 声明的执行能力投影到界面

系统 SHALL 把 Provider 定义中已声明的执行能力投影到 Agent catalog，供界面读取。界面 SHALL 依据该投影决定能力相关入口的可用性，并 SHALL NOT 通过比较适配器标识来推导能力。catalog 未声明为支持的能力 SHALL 按不支持处理。可用声明 SHALL 以本 Host 已实现的原生协议路径为前提；删除本地 Transcript 注入和会话重建后，未实现原生纠正的 Provider SHALL 不再声明 durable correction，不能把旧能力名称或厂商身份当作实现证据。

#### Scenario: 界面决定编辑被中断的消息

- **WHEN** 界面判断当前会话是否提供编辑被中断消息的入口
- **THEN** 该判断 SHALL 读取 catalog 中该 Agent 的能力投影
- **AND** SHALL NOT 依据适配器标识做判断

#### Scenario: 能力未声明

- **WHEN** 某个 Agent 的 catalog 投影未声明某项执行能力，或该 Agent 尚未被检查
- **THEN** 对应入口 SHALL 不可用
- **AND** SHALL NOT 通过回退到其他 Agent 或厂商默认值来补足

#### Scenario: Human 自定义的 Agent 声明能力

- **WHEN** Human 添加的自定义 Agent 在其 Provider 档案中被声明具备某项执行能力
- **THEN** 该能力 SHALL 与该 Agent 的内置能力一致地投影到界面并由同一入口消费
- **AND** SHALL NOT 因该 Agent 不是内置适配器而被拒绝


#### Scenario: 未实现原生纠正时拒绝所有连接分支

- **WHEN** Provider 尚无已实现的原生纠正路径，但旧界面或调用方仍提交 fork/correction 请求
- **THEN** Host SHALL 在 Turn 接纳前按能力拒绝，ACP 层 SHALL 在建立连接或发送协议请求前拒绝
- **AND** 活跃连接和重启后的冷连接 SHALL 使用相同拒绝语义，不将编辑作为普通续聊，不重建 Provider Session，不替换已保存锚点

### Requirement: 浏览会话仅恢复 Agent 历史
浏览已有且绑定 Provider 身份的会话 SHALL 按 ACP 历史读取规则准备已配置 Agent 并只读恢复历史。打开空白 Draft、改变语言或尚未提交的 Agent 选择 SHALL NOT 建立 Provider Session 或发 prompt。历史读取 SHALL 不受执行 Stage 的许可扩大影响，Archived/terminal Session MAY 只读加载。

#### Scenario: 打开已有 Session 或空白 Chat
- **WHEN** Human 浏览已绑定会话或空白 Draft
- **THEN** 已绑定会话 SHALL 尝试一次按能力恢复；空白 Draft SHALL 不创建 Provider Session
- **AND** 两者 SHALL NOT 因浏览产生 Turn 或执行动作

#### Scenario: 显式连接失败并重试
- **WHEN** 历史恢复暂时失败
- **THEN** 界面 SHALL 保留 Core 治理记录与原因，并允许 Human 明确重试
- **AND** 普通状态刷新 SHALL NOT 自动重复失败的连接

#### Scenario: 已验证 Agent 尚未连接
- **WHEN** 当前配置有效且已有 Provider Session 身份，但 runtime 尚未连接
- **THEN** 读取 MAY 启动所需 runtime 并只读恢复原 Session
- **AND** SHALL NOT 将加载过程解释为已派发 Agent Turn

#### Scenario: 回收通知不反向预热会话

- **WHEN** 已展示的会话运行资源因闲置被回收，界面收到连接事实变化或进行普通刷新
- **THEN** 界面 SHALL 保留已有展示内容及真实连接事实，SHALL NOT 仅因该通知或刷新重新取得运行资源
- **AND** 后续显式读取或新消息 SHALL 分别遵循历史读取和 Turn 准入规则

#### Scenario: 有缓存的会话返回前台

- **WHEN** 已打开的会话只因窗口重新获得焦点或恢复可见而返回前台，且同身份展示缓存仍可用
- **THEN** 普通正文 SHALL 复用该缓存并继续接收可应用的实时更新。窗口焦点或可见性变化本身 SHALL NOT 重读 ACP 历史或恢复 Provider 资源
- **AND** 重新打开或切换到已有会话 SHALL 按 agent-conversation 的「长会话初始读取有界并在需要时自动补页」展示可用缓存并读取有界最新页
- **AND** 权限、队列、连接、Turn 和治理事实 SHALL 继续沿所属权威同步，正文缓存 SHALL NOT 决定其当前资格

#### Scenario: 轮次刷新不扩大历史恢复范围

- **WHEN** Human 在一个已结束 Turn 的复制按钮旁点击刷新
- **THEN** 读取 SHALL 仅面向该 Turn 的可验证内容，不能精确读取时 SHALL 保留原因与旧内容
- **AND** 系统 SHALL NOT 隐式执行整会话 Provider 历史重放、创建替代 Session 或干扰其他活动 Turn

### Requirement: Agent 可用性约束对话操作

系统 SHALL 在 Agent 断开连接时保持 Project 与会话事实可读。已通过当前配置验证的 Agent SHALL 能打开空白 Chat；这不表示连接存活。Human 显式发送消息 SHALL 通过既有执行链准备连接并校验实际可用性。连接不能成立时 SHALL 按该执行的失败语义报告，SHALL NOT 向不可用 Provider 分发或宣称成功。

#### Scenario: Agent 在对话期间断开连接
- **WHEN** 已配置的 Agent 变为不可用
- **THEN** 已持久化的 Project、会话目录与治理事实 SHALL 保持可读；普通正文依赖 Agent 的实际历史恢复
- **AND** 首次打开已有 Provider 绑定会话 MAY 按历史读取契约只读恢复；失败后的普通刷新 SHALL NOT 自动重试；显式重试或发送 SHALL 校验实际连接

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
- **AND** 普通对话正文 SHALL 只进入进程内展示缓存，SHALL NOT 写入 SDable 的正常持久 Store
- **AND** 读取历史 SHALL NOT 接纳新 Turn 或自动继续旧 Turn
