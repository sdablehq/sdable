## ADDED Requirements

### Requirement: 公共历史分页契约从共同语义提炼

系统 SHALL 以原会话、请求范围、有序消息、范围完整性和续读边界定义公共历史分页契约，SHALL NOT 把某一 Provider 的 Turn/item、offset 或消息结构直接作为所有 Provider 的必填模型。所属连接器 SHALL 分别验证并映射其真实消息及定位锚点；共享层 SHALL 只消费经该契约确认的语义。Agent SHALL 继续持有普通历史，Host SHALL 只在进程内维护既有展示缓存，SHALL NOT 为统一分页建立持久 Transcript、原始协议日志库或第二历史权威。

#### Scenario: Codex 与 Claude Code 映射各自原生锚点
- **WHEN** Codex 或 Claude Code 的实际连接器提供已实现且已声明的分页契约
- **THEN** 系统 SHALL 通过相同公共页面语义呈现其有序消息，并分别保留该 Provider 实际提供的会话、消息及相关原生身份
- **AND** Claude 消息 UUID SHALL NOT 被冒称为 Codex Turn/item，Codex Turn/item SHALL NOT 成为 Claude 普通消息可读的前置字段

#### Scenario: 分页消息缺少可选精确关联
- **WHEN** 原生页提供合法消息边界，但没有可验证的 Turn 或工具来源关联
- **THEN** 普通消息 SHALL 按实际边界可读，依赖该关联的精确定位或刷新 SHALL 明确不可用
- **AND** 系统 SHALL NOT 按文本、数组位置、最后一轮或临时编号补造对应关系

#### Scenario: 原生续读位置与展示游标保持责任边界
- **WHEN** 页面请求携带原生续读位置或完整回放快照的展示游标
- **THEN** 所属 owner SHALL 在原会话、请求范围和有效读取代次内验证其适用性，只有连接器解释原生位置，只有展示 owner 解释本地窗口
- **AND** 跨会话、跨模式或失效范围 SHALL 被拒绝，Host 与 UI SHALL NOT 解析或互换各 Provider 的游标内部格式

#### Scenario: 数据追加或压缩使续读范围失效
- **WHEN** Provider 历史变化导致当前原生位置无法维持所声明的顺序或范围
- **THEN** 适配器 SHALL 明确返回范围失效及可适用的显式重试，保留现有有效内容
- **AND** SHALL NOT 静默重置位置、重复或跳过内容并宣称续读成功，也不要求 Agent 手工维护可推导的分页参数

#### Scenario: 重启后重新向原 Agent 读取
- **WHEN** Host 进程重启或所属进程内历史缓存被淘汰
- **THEN** 系统 SHALL 依据原持久 Provider 绑定和实际能力重新读取，由原 Agent 提供普通正文
- **AND** SHALL NOT 从本地完整 Transcript、历史页面副本或原始协议日志恢复正文，也不创建替代 Provider Session

## MODIFIED Requirements

### Requirement: 原生对话事实沿同一身份传递
系统 SHALL 在已声明支持的 Provider 路径中保留原生 Session、消息及实际提供的 Turn、item 和工具调用身份、顺序与明确关联，使实时、历史读取、分页及适用的精确轮次刷新使用同一事实。不同 Provider 的消息、Turn、item 和工具边界 SHALL 由所属适配器分别映射，不默认等价。Core 业务身份与原生身份 SHALL 保持各自权威，通过真实提交或回执取得必要映射；原生字符串本身 SHALL 不接纳业务 Turn、授予权限或确认治理。普通正文 SHALL 继续由 Agent 持有。

#### Scenario: 实时输出后重新读取历史
- **WHEN** 同一 Provider 返回带真实消息及适用的原生 Turn/item 身份的历史
- **THEN** 消息、工具及其来源关联 SHALL 与已观察实时事实保持一致，不按数组位置、文本、最后一轮或临时消息编号重新推导归属
- **AND** 页面只取得部分内容时 SHALL 保留原生边界，未加载 SHALL 不被解释为删除或完整

#### Scenario: 重载包含同轮追加输入的对话

- **WHEN** Agent 历史按原生 Session、Turn 和消息顺序返回同一轮内追加的输入，以及输入之前与之后的助手内容
- **THEN** 历史投影 SHALL 保留输入前后的助手正文与活动、原有 Part 身份和相对顺序，并复用实时聊天的分段结构
- **AND** 能精确关联 Core Turn 时，重载 SHALL 使用同一个持久 Turn 决定状态与操作资格，并保留该轮可验证的时间；轮次操作栏 SHALL 仍在最后一个助手段出现
- **AND** 同一 Part 的后续增量 SHALL 保留先前文本，已有活动的后续状态 SHALL 更新原条目；历史缺少精确关联时 SHALL 保留已返回的内容与顺序，不推断额外轮次或操作资格

#### Scenario: 原生数据缺少必要关联
- **WHEN** 某 Provider 或历史记录不能提供所请求操作必需的原生关联
- **THEN** 系统 SHALL 明确该操作不可用或位置未知并保留原材料；当前合法发送与独立治理读取 SHALL 沿原准入继续
- **AND** SHALL NOT 通过扫描旧回答、强行改写消息身份或切换旧读取路径制造可定位、时间完整或精确刷新成功

#### Scenario: 消息分页不授予精确 Turn 刷新
- **WHEN** Provider 支持普通消息分页或完整回放，但不能证明目标 Core Turn 与原生范围的精确对应
- **THEN** 精确 Turn 刷新 SHALL 保留旧内容并报告缺失的关联或能力
- **AND** SHALL NOT 隐式完整回放、扩大到其他 Turn 或因普通历史可读而补造刷新成功

### Requirement: 原生历史按请求范围读取
系统 SHALL 按当前连接实际能力及已实现适配策略使用明确的历史读取模式。Codex 首版 SHALL 使用明确声明的标准 `session/load` 完整回放；Claude Code SHALL 在官方连接器声明并验证分页契约后优先使用分页，否则 MAY 使用其明确声明的标准 `session/load` 完整回放；OpenCode 与 Cursor 的目标模式 SHALL 为标准 ACP 完整回放。目标模式本身 SHALL NOT 代替实际能力声明和验证。分页 SHALL 将当前窗口及适用的精确 Turn 范围传递到所属原生边界，保留真实续读位置及身份，SHALL NOT 为返回一页先聚合全会话正文再切片。明确完整回放 SHALL 在原会话上接收并验证 Agent 提供的完整历史，只在成功后发布同一 Host 内存快照，前端 SHALL 继续有界传输与展示。已选模式失败或缺少所需能力时 SHALL 明确限制，SHALL NOT 自动切换模式、静默回退或补造支持。

#### Scenario: Codex 原生分页与精确 Turn 阅读
- **WHEN** Human 请求对首版 Codex 原包使用原生分页或精确 Turn 阅读
- **THEN** Host SHALL 以当前连接能力报告该范围不可用；完整回放 SHALL 作为独立读取模式，SHALL NOT 被用于伪造本次原生分页或精确读取成功

#### Scenario: Codex 原包明确完整回放
- **WHEN** Human 打开原 Codex Session 且当前连接声明标准历史读取
- **THEN** 系统 SHALL 在原 ID 上执行 `session/load`，验证后发布内存快照，并提供有界展示
- **AND** 回放不发送 Prompt 或执行工具，失败保留有效内容；普通回放不授权精确 Turn 读取

#### Scenario: 未接通的 Provider 不建立兼容回退
- **WHEN** Provider 未声明或未通过本次目标历史读取契约及实际边界验证
- **THEN** 系统 SHALL 报告该模式缺失的实际能力，不启用旧全量回放或本地 Transcript 旁路补齐；明确完整回放模式本身 SHALL 不被当作分页兼容回退
- **AND** 适用的普通流式执行、独立治理材料和已保存 Human 决定 SHALL 不因该读取限制被重新解释

#### Scenario: Claude Code 分页取得有界消息窗口
- **WHEN** Claude Code 实际连接器已交付并声明公共分页契约，Human 打开最新窗口或请求更早消息
- **THEN** 请求 SHALL 通过 ACP 到达该连接器所属原生接口，按当前窗口取得有序消息并保留其真实消息和续读边界
- **AND** SHALL 以实际读取证明不先聚合全会话正文再切片；仅有 SDK limit/offset 参数或本地补丁包 SHALL NOT 被当作该能力已经成立

#### Scenario: Claude Code 当前官方完整回放
- **WHEN** Claude Code 官方连接器未声明经验证的分页契约，但当前 `session/load` 明确声明并成功完成完整历史 update 回放
- **THEN** Host MAY 在读取开始时选择独立完整回放模式，成功验证后发布同一 Host 内存快照，并由前端有界展示
- **AND** 该模式 SHALL 保留真实消息、工具和可用原生关联，SHALL NOT 冒称分页、精确 Turn 刷新或 Agent 侧有界 I/O
- **AND** 若该连接同时声明并已实现分页，Host SHALL 优先选择分页；已选分页失败后 SHALL NOT 改用完整回放

#### Scenario: OpenCode 与 Cursor 明确完整回放
- **WHEN** Human 打开 OpenCode 或 Cursor 的原会话且没有适用缓存，并且当前连接支持标准历史 load
- **THEN** Host SHALL 在注册原会话 receiver 和被动防护后执行标准完整回放，成功且验证完成后发布内存快照；前端 SHALL 从同一快照按有界窗口读取
- **AND** SHALL 明确该读取成本可能随会话历史增长，不宣称 Agent 侧按页读取；回放 SHALL 不产生 Prompt、Turn、审批或工具执行

#### Scenario: 分页失败不降级完整回放
- **WHEN** 已明确选定分页的 Provider 缺少声明、读取失败或范围失效
- **THEN** 系统 SHALL 保留已有有效内容、原模式及原范围错误，允许适用的显式重试
- **AND** SHALL NOT 调用 session/load、旧原生协议或另一 Provider 来替代本次失败读取

#### Scenario: 完整回放中断后显式重试
- **WHEN** OpenCode 或 Cursor 完整回放在成功响应与验证完成前失败、超时或中断
- **THEN** Host SHALL 保留原绑定、已有有效内容与结构化原因，不发布部分替换快照；实际未结清读取 SHALL 继续占用原 owner 的互斥边界
- **AND** 只有适用的显式重试 SHALL 再读原会话，普通状态刷新 SHALL NOT 循环重连、创建替代会话或重放 Prompt

#### Scenario: 分页与完整回放共享实时及代次隔离
- **WHEN** 历史读取与实时更新、页面切换、并发读取或显式重试交错
- **THEN** 两种模式 SHALL 复用同一 Session 历史 owner、代次和内容修订校验；可合并的同范围请求 SHALL 合并，其余同会话冲突读取 SHALL 串行
- **AND** 旧范围或旧会话响应 SHALL NOT 覆盖新内容、丢弃适用实时更新或重复消息；某会话等待 SHALL NOT 阻止其他会话工作，治理状态 SHALL 继续由原权威投影

### Requirement: 对话替换不保留旧运行旁路
本次替换触及的能力 SHALL 仅保留一个承担该语义的生产与消费路径。公共分页契约 SHALL 替换旧 Codex 专用公共页面协议和能力声明，已验证的原生实现 SHALL 只保留在各自适配责任内。明确选择的标准完整回放 SHALL 属于当前读取模式，SHALL NOT 由原生分页失败激活。原生数据缺失、历史缺少结构、旧配置或升级失败 SHALL NOT 激活兼容读取、正文扫描定位、自动猜测、静默回退或双轨执行。不为假想旧数据新增适配器；确有已登记支持且需转换的持久来源 SHALL 仅沿 storage-compatibility 的统一离线升级入口处理，转换后正常打开 SHALL 只使用当前实现。原记录、备份及历史决定 SHALL 不被伪造或删除以消除错误。

#### Scenario: 旧配置或缺失数据不能重新激活旧实现
- **WHEN** Human 使用旧配置或打开缺少新能力必要事实的历史
- **THEN** 系统 SHALL 给出实际不支持、未知或升级诊断并保留原件，旧定位、旧计时、旧 Codex 专用公共页面协议及分页失败后的全量读取入口 SHALL 不可达
- **AND** 不存在的原生时间、工具关联或 Human 决定 SHALL 不被补造；当前明确完整回放模式 SHALL 只由其已声明契约进入

#### Scenario: 已登记持久来源转换失败
- **WHEN** 一个实际登记的相邻数据库转换失败或进程中断
- **THEN** 数据与版本 SHALL 保持所属原子边界并能从最近已提交版本恢复，正常打开 SHALL 不切回旧实现
- **AND** 没有发生持久结构或 payload 语义变化时 SHALL 不为清理代码伪造迁移版本
