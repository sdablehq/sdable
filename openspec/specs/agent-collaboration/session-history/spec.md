# agent-collaboration/session-history Specification

## Purpose

规定 Session 读取原生历史、恢复原绑定并区分治理记录与会话正文的责任。 本能力按来源身份界定实际操作、拒绝条件与可恢复的结果，供后续会话和各业务 owner 核对。

## Requirements

### Requirement: Provider 协议更新只投影为 Turn 对话材料

系统 SHALL 将 Provider 的文本、Markdown、Reasoning summary、Plan、结构化 Tool 生命周期、标准 ACP 图片与资源及音频提示所需信息、长运行输出、Stop、模型选择和失败分类投影到同一 Sdable Turn。Plan、Tool 输出、Provider Thread 和 Provider 自有状态 SHALL 只作为对话材料，且 SHALL NOT 形成 Change、Requirement、Evidence、Candidate、Accept、合并或归档事实。

#### Scenario: Provider 流式返回结构化内容

- **WHEN** Provider 在同一 Turn 中发送 Reasoning、Plan、Tool start/progress/completion 和最终 Markdown
- **THEN** Host SHALL 按同一事件身份发布进行中消息的结构化 Part，并在结算时发布最终状态
- **AND** SHALL NOT 将原始协议 JSON 作为 Assistant prose 发布 或把 Plan 解释为产品生命周期进度

#### Scenario: ACP 控制更新不伪装成正文

- **WHEN** Provider 发送 Human message echo、available commands、current mode、config option、session info 或 usage update
- **THEN** Host SHALL 明确识别该协议变体并路由到既有控制责任或无正文效果分类
- **AND** SHALL NOT 重复 Human 正文、创建空 Transcript Part 或把 Provider 控制状态提升为产品权威

#### Scenario: Provider 发送未知 ACP 更新

- **WHEN** Provider 发送当前 Host 未识别的 `session/update` 变体或缺少其必需字段
- **THEN** Host SHALL 保留带变体身份的协议诊断并失败关闭当前 Turn
- **AND** SHALL NOT 把该更新静默当作成功处理或为单个 Provider 建立旁路 Transcript 模型

#### Scenario: 消息与工具返回标准内容块

- **WHEN** 助手消息或工具结果包含 `image`、`resource_link`、`resource` 或 `audio`
- **THEN** Host SHALL 保留块的类型、展示所需信息和原顺序，随原消息或工具调用投影；工具结果更新沿用同一调用。

#### Scenario: 重开会话后回放标准内容块

- **WHEN** Provider 回放这些标准块
- **THEN** Host SHALL 按与实时相同的规则投影 Provider 实际返回的内容与归属。

### Requirement: Tool failures survive transcript text budgets

Host SHALL 在长度裁剪前按工具生命周期区分运行、失败或中断与成功。失败、中断及进行中工具调用的参数与结果 SHALL 不被单字段或 Turn 文本预算裁剪，以免后续失败失去上下文。成功工具输出 SHALL 继续遵守既有文本预算。结构化敏感值脱敏及图片字节文本省略 SHALL 对所有状态继续生效。历史已丢失内容 SHALL NOT 被伪造恢复。

#### Scenario: Failure surrounded by large successful output

- **WHEN** 失败工具调用前后存在超过成功输出预算的结果
- **THEN** 失败调用的参数及结果 SHALL 完整保留，成功内容 SHALL 有界

#### Scenario: Running output later fails or succeeds

- **WHEN** 大量进行中输出在后续更新中失败或被停止，且终态未重发输出
- **THEN** 已接收参数和结果 SHALL 保留
- **AND** 若终态为成功，系统 SHALL 对该成功调用应用既有预算

### Requirement: 首次 Session 建立与既有历史恢复分流

首次建立、已有绑定的只读恢复及不可证明的旧身份 SHALL 按持久事实和本进程真实建立过程区分。

#### Scenario: 尚未发送的空白会话

- **WHEN** Human 打开新 Session 的空白聊天且尚未发送首条消息
- **THEN** 系统 SHALL 空白未发送会话不发起 Provider 历史请求。

#### Scenario: 首条消息正在建立 Provider 会话

- **WHEN** 首个 Turn 已开始、原 Provider 身份尚未写入，且 Host 能证明当前进程正在为同一 Session 建立首次 Provider 会话
- **THEN** 系统 SHALL 仅在同 Session 的首轮正在建立 Provider 身份且可证时标明 establishing，保留已有实时输入输出，不启动旧历史恢复或替代 Turn。

#### Scenario: 身份写入后读取历史

- **WHEN** 原 Provider 身份和工作区已经为该 Session 完整持久化
- **THEN** 系统 SHALL 绑定与工作区均已持久后沿实际能力读取原身份，分别返回加载、仅可续聊或不可用。

#### Scenario: 无法证明首次建立或原身份

- **WHEN** 首次建立的进程归属已消失、派发结果未知，或既有会话有历史事实却缺失完整 Provider 身份
- **THEN** 系统 SHALL 不能证明首次归属、已有身份或派发结果时保留原因，不创建替代会话，旧结果不得覆盖较新状态。

### Requirement: Session 历史冷恢复沿用最后一个持久 Turn 的权限

冷恢复缺少进程内 Session 记录时，Host SHALL 使用该 Session 最后一个已持久化 Turn 的权限快照准备历史连接；最后一个 Turn SHALL 按开始时间、Turn ID 的既有稳定顺序确定，不按成功结果筛选。已有进程内 Session 记录时 SHALL 保留其权限。没有 Turn 或最后一个 Turn 尚无权限字段时 SHALL 保留既有 requestApproval 默认值。历史读取的被动执行边界不因权限快照改变。

#### Scenario: 冷恢复沿用最后一个持久 Turn 的权限

- **WHEN** App 重启后读取原 Session 历史，且最后一个已持久化 Turn 保存了权限
- **THEN** Host SHALL 以该权限准备原 Provider Session 的历史连接，包括最后一个 Turn 失败或中断的情况
- **AND** SHALL NOT 回退到更早成功 Turn 的权限或无条件使用 requestApproval；失败后的显式重试 SHALL 仍保留原 Provider 身份与该权限

#### Scenario: 历史恢复与同权限续聊复用连接

- **WHEN** 历史已恢复且随后 Turn 使用相同权限
- **THEN** Host SHALL 复用仍可工作的连接与原 Provider Session，SHALL NOT 因历史读取自行选择不同权限而关闭连接
- **AND** 已有进程内 Session 记录的历史读取 SHALL 保留该记录的权限；后续 Turn 显式选择不同权限时 SHALL 继续按新 Turn 快照执行既有权限切换与唯一写入者规则

#### Scenario: 旧 Turn 没有权限快照

- **WHEN** 原 Session 没有持久 Turn，或最后一个持久 Turn 缺少权限字段
- **THEN** 冷恢复 SHALL 使用既有 requestApproval 默认值，不从更早 Turn 猜测权限
- **AND** SHALL NOT 补写历史 Turn、新增 Session 权限持久字段或重放旧 Prompt

### Requirement: Agent-owned input replay is bound to accepted Core facts
Host SHALL 展示原 Provider 返回的内容，凭确切的原生提交关联恢复 Core 来源和类型。普通历史仅作展示投影，读取不触发派发或治理状态变更。

#### Scenario: Framed input survives restart and chunked replay
- **WHEN** Host 重启，Provider 将历史用户内容拆分或合并
- **THEN** Host SHALL 按原生边界显示返回内容；新输入的 Sdable 补充不进入用户气泡。

#### Scenario: User text contains transport-looking content
- **WHEN** 用户输入 JSON、Unicode、首尾空白或形似帧头的文字
- **THEN** Host SHALL 原样发送并展示 Provider 返回的用户文字。

#### Scenario: Multiple Sessions or consecutive inputs are replayed
- **WHEN** 不同 Session 或同一 Session 的同文提交被读取
- **THEN** Host SHALL 只将确切原生提交关联到对应 Core 锚点；无关联时按普通消息读，真实身份冲突沿既有诊断处理。

#### Scenario: Old and framed inputs are adjacent without an assistant reply
- **WHEN** 相邻的旧记录和新消息之间没有助手回复
- **THEN** Host SHALL 按实际协议边界归组并展示两者的返回内容。

#### Scenario: A predefined or image-only input is replayed
- **WHEN** 已关联输入具有预设标题或只有图片
- **THEN** Host SHALL 保留已核对的来源、预设标题及同次实际返回的图片。

#### Scenario: 格式与隐藏上下文变化不阻断阅读
- **WHEN** 显示历史时当前语言、上下文或旧文本序列化形式不同
- **THEN** Host SHALL 展示实际返回内容，既有 Core 提交指纹保持有效。

#### Scenario: 回放 Cursor 附加块与用户同名标签
- **WHEN** Cursor 返回拆块或合并的用户消息，用户正文也可含 `<sdable>` 字样
- **THEN** Cursor Provider SHALL 根据对应提交及正文边界，仅移除 Sdable 自己发送的附加块和块间分隔，保留用户原文、换行和附件。界面只消费还原后的可见消息。

### Requirement: Unverifiable historical input is not silently reinterpreted
新旧历史 SHALL 使用同一读取器，保留 Provider 返回的用户文本。旧内部 prompt 可见，回放不修改原件。

#### Scenario: An old flattened or ordinary external message is loaded
- **WHEN** 打开包含旧扁平输入或普通外部消息的会话
- **THEN** 读取器 SHALL 显示返回的用户内容，保留原有文字边界证据。

#### Scenario: A claimed frame is damaged or cannot be verified
- **WHEN** 旧帧头残缺、与原始文字混在同一内容块或含有过期身份
- **THEN** 该块 SHALL 作为历史文本显示，帧语法或内部身份不阻断整段历史读取。

### Requirement: 聊天分页读取不复制请求范围外的会话正文

Host SHALL 在聊天分页读取中只构造本次请求范围内的消息与 Part 展示数据。读取 SHALL NOT 为页数据、消息计数或治理锚点复制请求范围之外的会话正文；同一历史快照的锚点验证 SHALL 共享既有正文或使用精确身份，不通过克隆全部消息取得。该约束 SHALL NOT 改变分页的消息与 Part 身份、原始顺序、状态、替换与截短、上游截断、失败诊断、继续读取位置或治理事实。 同一有效游标继续阅读时，后续追加不混入已有范围或改变该游标含义。

#### Scenario: 长会话中只读取一页

- **WHEN** 已可读 Session 含大量消息和未请求的超长正文，而一次只请求其中一页
- **THEN** 该次读取的复制与序列化 SHALL 只涵盖请求页的展示数据，未请求消息的正文 SHALL NOT 被复制
- **AND** 返回消息与 Part 的身份、顺序、状态、截短标志、继续读取位置和治理事实 SHALL 与优化前一致

#### Scenario: 分页需要计数与治理锚点

- **WHEN** 分页同时需要消息计数、Part 计数或治理工具锚点
- **THEN** 系统 SHALL 从同一历史快照的精确 Session/event/Part 身份取得或验证这些事实，不通过复制全部正文取得
- **AND** 身份缺失、重复、歧义或已截短时 SHALL 保留既有不定位语义，不猜造位置

### Requirement: 分页与展示优化保留既有聊天数据语义

分页及增量读取 SHALL 保留 Session、事件、Turn 与 Part 的来源、顺序和替换语义。按实际已加载范围返回，读取失败不得改为不存在。

#### Scenario: 分页、更新与命令返回保持既有数据

- **WHEN** 优化后的分页、实时更新、Turn 返回或历史刷新向聊天返回数据
- **THEN** 系统 SHALL 离开后可按有界最新页恢复未收增量，保留事件/Part 身份、截短和执行状态，不重新派发业务。

#### Scenario: 失败、未加载与上游截断分别表达

- **WHEN** 分页或正文读取失败、内容尚未读取，或上游已经截断
- **THEN** 系统 SHALL 区分读取失败、未加载及上游截断，保留可读内容、原诊断及重试。治理位置仅用可证明的 Core 身份与原始结果，不猜锚点。

### Requirement: 已读位置在瞬时持久竞争中保留有效状态

Human 查看会话后的已读位置更新在短重试预算内遇到可恢复的数据库忙碌时，系统 SHALL 返回未推进的有效 Session 状态，SHALL NOT 增加 Session revision、写入回执或将更新记为已持久。已成立的已读位置 SHALL 保持不变并继续单调，未读计数 SHALL 保留；后续合法历史读取 SHALL 能再次尝试推进。系统 SHALL NOT 将该瞬时竞争呈现为会话读取失败或不可恢复用户事故；非忙碌持久化失败 SHALL 继续按既有结构化错误返回。

#### Scenario: 竞争持续时已读保持未读

- **WHEN** 已读位置更新在短预算内始终无法取得写锁
- **THEN** 返回的 Session SHALL 保留原已读位置和 revision，未读计数 SHALL 保持
- **AND** 界面 SHALL NOT 收到持久化失败事故，后续合法读取 SHALL 可再次尝试推进
- **AND** 已成立的已读位置 SHALL NOT 倒退

#### Scenario: 竞争结束后原子推进

- **WHEN** 写锁在短预算内释放
- **THEN** 已读位置 SHALL 只推进到本次请求确认的序号，并与命令回执一起原子提交
- **AND** 请求范围之后新增的内容 SHALL 继续未读

#### Scenario: 非忙碌失败仍显式报告

- **WHEN** 已读位置更新因身份、越界、命令载荷冲突、Schema 或非忙碌存储错误失败
- **THEN** 命令 SHALL 返回对应结构化错误，SHALL NOT 降级为未推进的有效状态
- **AND** 已成立的已读位置、Session 事实和回执 SHALL 保持不变

### Requirement: 会话占用阻塞保留原身份并支持显式恢复

可信占用拒绝 SHALL 只解释本次恢复尝试。保留原 Session、Provider 和 Workspace，显式读取与发送各自重新准入，未知派发不得借占用诊断重放。

#### Scenario: 打开原会话时明确被占用

- **WHEN** Human 打开已绑定会话，其历史恢复被 Provider 明确以会话占用拒绝
- **THEN** 系统 SHALL 保留当前材料与治理，可按原身份显式重试只读恢复，不送 Prompt、不猜占用人或创建替代。

#### Scenario: 外部释放后重试读取原历史

- **WHEN** 外部运行实例已经释放会话，Human 显式重试历史读取且既有请求与资源准入允许执行
- **THEN** 系统 SHALL 释放后按原身份重新读取，新成功更新当前状态而历史诊断保留，不派发输入。

#### Scenario: 重试仍被占用或页面普通刷新

- **WHEN** Human 显式重试后 Provider 仍报告占用，或页面仅发生普通刷新、重新挂载及状态回读
- **THEN** 系统 SHALL 仍占用时保留原因和可读内容；挂载、普通刷新不循环重连或重发。

#### Scenario: 发送前恢复被占用

- **WHEN** 已接纳的消息在业务 Prompt 派发前恢复原会话时收到明确占用拒绝
- **THEN** 系统 SHALL 输入已接纳但派发前被拒，保留接纳与未派发失败；明确重试仍按原身份和队列准入，不恢复其他旧项。

#### Scenario: 请求结果未知时保留原恢复约束

- **WHEN** 恢复请求或业务 Prompt 的写入、响应等待或结算结果仍然未知
- **THEN** 系统 SHALL 结果不可确认按原 owner 处理；占用提示不证明未执行或可安全重放。

#### Scenario: 重启或切换会话后不沿用陈旧占用

- **WHEN** 应用重启、Human 切换会话，或旧访问结果迟到
- **THEN** 系统 SHALL 重启、切换及旧观察不得形成永久锁，不覆盖后续成功、不污染其他 Session。

### Requirement: 原生对话事实沿同一身份传递

系统 SHALL 在已声明支持的 Provider 路径中保留原生 Session、消息及实际提供的 Turn、item 和工具调用身份、顺序与明确关联，使实时、历史读取、分页及适用的精确轮次刷新使用同一事实。不同 Provider 的消息、Turn、item 和工具边界 SHALL 由所属适配器分别映射，不默认等价。Core 业务身份与原生身份 SHALL 保持各自权威，通过真实提交或回执取得必要映射；原生字符串本身 SHALL 不接纳业务 Turn、授予权限或确认治理。普通正文 SHALL 继续由 Agent 持有。

历史投影 SHALL 按来源分级确定 Core Turn 归属：原生输出身份可用时，SHALL 使用原生身份；原生输出身份缺失时，MAY 以已核对的原生输入锚点界定该轮唯一输出；两级来源均不可用时，SHALL 保留未知。展示归属 SHALL 只用于时间、完成时刻和既有操作资格，SHALL NOT 写入持久事实或授予治理资格。

#### Scenario: 实时输出后重新读取历史

- **WHEN** 同一 Provider 返回带真实消息及适用的原生 Turn/item 身份的历史
- **THEN** 消息、工具及其来源关联 SHALL 与已观察实时事实保持一致，不按数组位置、文本、最后一轮或临时消息编号重新推导归属
- **AND** 页面只取得部分内容时 SHALL 保留原生边界，未加载 SHALL 不被解释为删除或完整

#### Scenario: 原生输出身份缺失且输入锚点唯一

- **WHEN** Provider 完整回放未提供助手输出的原生 Turn 身份，而已核对的原生输入锚点界定的区间内只有一个已完成的 Core Turn
- **THEN** 该区间的助手输出 SHALL 使用这个 Core Turn 的持久身份、时间和操作资格
- **AND** 归属 SHALL 由已核对锚点和回放消息边界确定，不按数组位置、文本或临时编号选择

#### Scenario: 锚点缺失或区间存在歧义

- **WHEN** 输入未核对、区间内出现第二个 Core Turn、区间内有未核对输入，或输出跨区间且无法唯一确定
- **THEN** 助手输出 SHALL 保留未知归属
- **AND** SHALL NOT 以位置、文本或候选顺序猜测 Core Turn

#### Scenario: 重载包含同轮追加输入的对话

- **WHEN** 历史按原生顺序返回同一轮内追加的输入，以及输入之前与之后的助手内容
- **THEN** 历史投影 SHALL 保留输入前后的助手正文与活动、原有 Part 身份和相对顺序，并复用实时聊天的分段结构
- **AND** 同轮多个已核对输入 SHALL 保持同一 Core Turn 归属；轮次操作栏 SHALL 仍在最后一个助手段出现
- **AND** 历史缺少可核对关联时 SHALL 保留已返回的内容与顺序，不推断额外轮次或操作资格

#### Scenario: 原生数据缺少必要关联

- **WHEN** 某 Provider 或历史记录不能提供所请求操作必需的原生关联
- **THEN** 系统 SHALL 明确该操作不可用或位置未知并保留原材料；当前合法发送与独立治理读取 SHALL 沿原准入继续
- **AND** SHALL NOT 通过扫描旧回答或改写已有持久身份制造可定位、时间完整或精确刷新成功

#### Scenario: 消息分页不授予精确 Turn 刷新

- **WHEN** Provider 支持普通消息分页或完整回放，但不能证明目标 Core Turn 与原生范围的精确对应
- **THEN** 精确 Turn 刷新 SHALL 保留旧内容并报告缺失的关联或能力
- **AND** SHALL NOT 隐式完整回放、扩大到其他 Turn 或因普通历史可读而补造刷新成功

### Requirement: 原生历史按请求范围读取

对已验证支持原生分页的 Provider，系统 SHALL 将首次窗口、补页与指定 Turn 的阅读范围传递到原生读取边界，保留原游标及所属身份；SHALL NOT 为返回一个有界页面先聚合全会话正文后再切片。Provider 缺少对应能力时 SHALL 明确限制，不广告或伪造支持，也不静默退回全会话加载。缓存与虚拟窗口 SHALL 只承担有界展示和既有读取复用。首版 Codex 原包 SHALL 在连接声明标准历史读取时显式使用 `session/load` 完整回放。

#### Scenario: Codex 原生分页与精确 Turn 阅读

- **WHEN** Human 请求对首版 Codex 原包使用原生分页或精确 Turn 阅读
- **THEN** Host SHALL 以当前连接能力报告该范围不可用；完整回放 SHALL 作为独立读取模式，SHALL NOT 被用于伪造本次原生分页或精确读取成功

#### Scenario: Codex 原包明确完整回放

- **WHEN** Human 打开原 Codex Session 且当前连接声明标准历史读取
- **THEN** 系统 SHALL 在原 ID 上执行 `session/load`，验证后发布内存快照，并提供有界展示
- **AND** 回放不发送 Prompt 或执行工具，失败保留有效内容；普通回放不授权精确 Turn 读取

#### Scenario: 未接通的 Provider 不建立兼容回退

- **WHEN** Provider 未声明或未通过某原生历史读取能力验证
- **THEN** 系统 SHALL 报告该读取能力的实际边界，不使用旧全量回放或本地 Transcript 旁路补齐
- **AND** 适用的普通流式执行、独立治理材料和已保存 Human 决定 SHALL 不因该读取限制被重新解释

### Requirement: 对话替换不保留旧运行旁路

正常打开 SHALL 仅使用当前支持的会话读取器，缺少可证明的映射或版本时保持真实失败及原件。

#### Scenario: 旧配置或缺失数据不能重新激活旧实现

- **WHEN** Human 使用旧配置或打开缺少新能力必要事实的历史
- **THEN** 系统 SHALL 给出实际不支持、未知或升级诊断并保留原件，旧定位、旧计时或兼容全量读取入口 SHALL 不可达
- **AND** 不存在的原生时间、工具关联或 Human 决定 SHALL 不被补造

### Requirement: Agent 正文与 SDable 治理事实具有独立所有权

Agent SHALL 持有普通用户与助手正文、思考、工具输出、计划与压缩历史。SDable SHALL 仅在 Host 进程内投影这些内容，SHALL NOT 将完整正文、正文 checkpoint、分支副本或原始 ACP 日志作为持久恢复来源。Core SHALL 继续持有 Session/Turn/Provider 路由、目录、输入指纹、未决交付、读取锚点与治理事实。SessionEvent 展示 DTO SHALL NOT 自身建立治理权威。

#### Scenario: 普通输出结束并重启

- **WHEN** 一个普通 Agent Turn 完成并在随后重启应用
- **THEN** Core SHALL 保留其身份、结果、路由及回执，常态数据库 SHALL NOT 保留用户/助手正文或工具内容副本
- **AND** 历史 SHALL 仅来自 Agent 的实际恢复结果；Agent 无法提供时 SHALL 明确不可用

#### Scenario: 治理材料独立于会话正文

- **WHEN** Agent 历史不可用而 Session 有 Definition、Human 决策、交互响应或执行回执
- **THEN** 这些 SDable 所有事实 SHALL 仍可读取、校验和按原授权恢复
- **AND** SHALL NOT 从 Provider 回放正文、事件位置或界面解析推断 Human 确认或执行权
