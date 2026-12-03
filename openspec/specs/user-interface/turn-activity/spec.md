# user-interface/turn-activity Specification

## Purpose

在所属讨论中呈现当前 Turn 的实际进度、用时、工具摘要和详情，区分尚未接纳的本地发送与已有的执行事实。

## Requirements

### Requirement: Turn 运行状态由真实执行事实决定

Discussion SHALL 将已有 Core Agent Turn 的 `phase`、`outcome`、`status`、`revision` 与匹配 Session assistant Transcript event 的 Provider Text、Reasoning、Plan、Tool Part 投影为单一执行状态。已有本地 submission/active Turn 状态 MAY 在 durable Turn 尚未读回时投影为“提交中”，但 SHALL NOT 将该窗口解释为 Provider 已进入某个 phase。状态 SHALL 保留原始事实，且 SHALL NOT 从 ActionExecution、Change Stage、标题、Service 或计时器推断 Agent 活动。

Reasoning、Plan 和 Tool 的具体活动 SHALL 由各自的既有活动摘要原位表达；状态指示 SHALL NOT 重复其“正在思考 / 计划 / 执行中”文案。

#### Scenario: Core phase 映射为真实执行状态

- **WHEN** 当前 Session 的 durable Agent Turn 处于 `accepted`、`dispatching`、`dispatched`、`streaming` 或 `settling`
- **THEN** Discussion SHALL 只呈现一处状态指示，其运行文案 SHALL NOT 因上述 phase 不同而切换
- **AND** 状态指示 SHALL 位于常驻时间 block 的右侧，时间 SHALL 保持在左侧
- **AND** `terminal` phase、非空 outcome、完成、失败、中断或取消状态 SHALL NOT 显示运行中过渡提示

#### Scenario: Provider Part 优先表达当前活动

- **WHEN** 当前 Turn 的匹配 assistant Transcript event 有 running Reasoning、Plan 或 Tool Part，或这些 Part 依次完成
- **THEN** Reasoning、Plan 和 Tool SHALL 继续由各自的活动摘要原位呈现
- **AND** Discussion SHALL NOT 为这些 Part 新增、切换或重复一处独立运行状态行
- **AND** 状态指示 SHALL 保持稳定，继续位于时间 block 右侧，且不推动左侧时间
- **AND** ActionExecution Part SHALL 继续只作为动作展示材料，不得反推 Agent 活动

#### Scenario: 本地提交尚未读回 durable Turn

- **WHEN** Human 的已有提交状态仍为 active，但 Core durable Turn 尚未读回
- **THEN** Discussion MAY 在稳定 150ms 后显示提交中文案
- **AND** 该文案 SHALL NOT 声称 Provider phase、百分比、预计剩余时间或 Agent 工具活动

#### Scenario: Turn 与 Session 切换保持事实隔离

- **WHEN** 当前可见 Session 或当前 Turn 改变，或较早的 `listAgentTurns` 响应晚于较新的请求返回
- **THEN** Discussion SHALL 立即清除旧 Turn 状态，并只接受当前 Session、当前请求序号及不倒退 `revision`/Turn 身份的结果
- **AND** 后台 Session 的 phase 或 Part SHALL NOT 覆盖当前 Chat
- **AND** 最新 Turn SHALL 按 Core 严格递增的接纳时间选择，不以列表或 ID 字典序代替时间
- **AND** 已有 Session 的本地提交 SHALL 复用既有请求 Turn ID 过滤前一轮事实，不能依赖旧事实已经加载或本地时间猜测

### Requirement: Turn 时间区统一承接匹配的会话准备和等待反馈

运行中的执行状态 SHALL 由一处 Turn 级状态指示表达。当前 Turn 的时间 block 已存在且正文尚未到达时，系统 SHALL 将可证明属于该 Session 当前执行的会话准备、首次会话建立与无正文等待反馈统一投影到其右侧状态区域，并撤下相同事实的独立提示及无内容占位。映射 SHALL 优先显示已确认的首次会话建立，其次为当前执行准备，其他运行状态使用既有处理中文案；仅未收到正文 SHALL NOT 被解释为历史为空、执行失败或没有返回内容。独立历史读取的加载、仅可继续、不可用及重试 SHALL 保留原展示，不挂接到历史 Turn。没有当前 Turn 时间区域时 SHALL 保持现有提示位置，不为提示创建 Turn 或虚构用时。

#### Scenario: 当前 Turn 承接首次会话建立
- **WHEN** 当前 Turn 已有时间 block、尚无正文，且 Host 已确认同一 Session 正在首次建立 Provider 会话
- **THEN** 右侧 SHALL 只显示建立会话提示，独立建立提示 SHALL 不再出现
- **AND** 建立完成后 SHALL 在同一区域转为既有处理提示，不重置计时或重新挂载运行指示

#### Scenario: 当前执行准备及空内容占位统一承接
- **WHEN** 当前 Turn 已有时间 block 且尚无正文，存在属于该执行的准备提示或仅表示正文尚未到达的独立空内容占位
- **THEN** 系统 SHALL 由右侧状态区域统一表达准备或处理进度，并移除对应的独立提示及占位
- **AND** 真实工具、公开思考正文、错误诊断、治理记录和交互操作 SHALL 保持可达，不得按空正文删除

#### Scenario: 没有当前 Turn 区域时保持原展示
- **WHEN** Human 打开会话恢复上下文，或当前执行尚无时间 block
- **THEN** 系统 SHALL 保留原有恢复、准备或历史提示位置，不借用旧 Turn 的时间区域
- **AND** 空白讨论的引导、历史不可用原因与显式重试 SHALL 保持原有语义

### Requirement: Turn 状态指示在正文或终态到达前与用时稳定并列

同一 Turn 的运行指示 SHALL 稳定挂载在常驻时间 block 的右侧，固定高度且动效连续。左侧用时独立更新，状态出现、更新或撤下均不移动其位置、不重新转换未变历史。Reasoning、Plan、Tool Part 及文案变化不重挂、不移动、不改变指示类型；形成统一过程块时只交接一次，复用该时间 block 作折叠标题，不重复用时。

运行持续满 150ms 方可显示动效。匹配正文先到时 SHALL 停止运行态，终态到达时立即撤下；阈值内完成则跳过过渡指示。时间锚点及终态完整用时规则保持。

#### Scenario: Assistant 正文先到或 Turn 快速完成

- **WHEN** assistant 匹配 event 的 Text/content 在 150ms 阈值内到达，或 Turn 在阈值内进入终态
- **THEN** Discussion SHALL 跳过运行中过渡提示并保留正文或终态事实

#### Scenario: 状态指示与累计用时在投影更新中保持稳定

- **WHEN** 同一 Session 运行期间收到多次投影更新，包括 Part 增加、完成、用时推进或过程块展开与收起
- **THEN** 除既有常驻时间 block 成为过程折叠标题的一次交接外，状态指示 SHALL 保持同一挂载身份、固定布局和连续动效，并支持 reduced motion
- **AND** 时间 block 与状态指示 SHALL 继续保持并列可见：时间在左、状态在右；Part 更新 SHALL NOT 让其中一方替换、隐藏或吸收另一方，SHALL NOT 移动左侧时间
- **AND** 用时推进 SHALL 只更新其时间文案，SHALL NOT 重新挂载标记、改变布局或重新转换未变化的历史

#### Scenario: 正文与终态结束统一等待反馈
- **WHEN** 当前 Turn 正文到达，或执行进入终态或取消中
- **THEN** 系统 SHALL 撤下统一运行提示，SHALL NOT 将被承接的准备、建立或空正文占位重新显示到独立区域
- **AND** 时间、真实失败和中断事实 SHALL 继续按既有规则呈现，独立历史读取失败 SHALL 不被吞掉

### Requirement: 聊天执行步骤只显示必要状态信息
系统 SHALL 以步骤图标和颜色投影已完成状态，SHALL NOT 在每个已完成步骤下方重复显示完成文案。失败、等待及需人工操作的状态说明和诊断 SHALL 保持可读，步骤状态 SHALL 保持可访问的文本语义。

#### Scenario: Human 查看定义 Change 的执行步骤
- **WHEN** Definition 的 ActionExecution 包含已完成、进行中或失败的步骤
- **THEN** 已完成步骤 SHALL 以图标和颜色表达，步骤下方 SHALL NOT 再显示“已完成”或“Completed”
- **AND** 进行中与失败 SHALL 保留必要状态文字，辅助技术 SHALL 能读取每个步骤的状态

### Requirement: Sdable tool activity uses human-readable action labels

Assistant SHALL 为当前所有 Sdable MCP 工具及其代理 Web 工具显示与 locale 一致的动作文案，不直接显示方法名。未知方法 SHALL 使用通用 Sdable 动作文案。投影 SHALL 保留原始工具身份，SHALL NOT 从调用完成推断 Evidence admission、Ready 或 Human Accept。

#### Scenario: Known and unknown tool labels

- **WHEN** 已知、未知或参数缺失的 Sdable 工具被投影
- **THEN** 中英文界面 SHALL 显示动作或通用文案而非方法名
- **AND** 同一工具的已知 action MAY 显示更具体的动作，未知 action SHALL 使用该工具的通用动作

### Requirement: Tool details prioritize readable values

普通、Sdable 与 Plan 工具 SHALL 共用只读详情。展开时可见有标签的输入输出；初始短标量随区段标签行内排布，不逐字段独占一行；嵌套集合默认折叠并标出数量，长文本显示紧凑的可展开预览。已知 Sdable 返回值复用现有解码，错误或未知传输保留可检查的原件，不推断成功。原始投影输入输出在默认折叠的原始数据区仍可读。阅读不改变生命周期、业务事实或持久 payload。

#### Scenario: Structured tool result

- **WHEN** a tool returns structured values including nested objects or arrays
- **THEN** the detail view SHALL show labeled fields and expandable collections, and retain the original projected payload in raw data

#### Scenario: Failure or partial payload

- **WHEN** a tool fails or returns plain text, malformed JSON, false, zero or null
- **THEN** the detail view SHALL preserve those values, error diagnostics and original status without inventing success or recovery actions

#### Scenario: Shared detail presentation

- **WHEN** ordinary, Sdable, Plan or generic tool details are opened
- **THEN** they SHALL use the same renderer with localized input, output and raw-data labels

### Requirement: 流式输出只更新所属讨论的原事件

讨论 SHALL 以真实 Session、Turn 和事件身份投影已建立会话的流、快照和重读。新讨论尚无 Session 时，仅其自身 stream 关联可接收建立事件和首轮增量。

#### Scenario: 会话建立前后或切换时收到增量

- **WHEN** 首次发送、普通重试、受控执行、自动续轮或 Reviewer 产生增量，或 Human 停止、重开、关闭或切换讨论
- **THEN** 相符的消息实时原位更新，建立后按正式 Session 接续；同一 Session 的不同 Turn 保有各自事件。外来及旧窗口的增量不能进入新讨论。重开沿原事件读回可用内容；停止仅向匹配身份提出请求。

### Requirement: 每个活动 Part 在其真实观察位置披露一次

活动视图 SHALL 复用 Project、Session、事件与 Part 身份，在实时、分页、重放和终态按原序呈现。聊天流 SHALL 只把可见正文作为内容层；Provider 提供的可读 Reasoning（summary 与 raw）与工具 SHALL 属于过程层，参与所在输出区域的过程聚合，SHALL NOT 以聊天正文段落铺开。过程行的形态 SHALL 由活动是否变化决定：有新的 Part、工具、summary 分段或可见正文到达时显示最新活动，其中普通工具按讨论区的活跃候选及标题交接规则选择封面；没有活动变化而内容持续增长时使用有界预览。已识别的 reasoningSummary 仅有标题时 SHALL 只在当前活动位置显示临时思考提示；同一 Part 到达可读正文后 SHALL 按已有过程行披露。Plan 只展示协作域提供的窗口、清单和成员，治理操作、正文与交互保留自己的入口。

#### Scenario: 普通工具和 Plan 关联更新

- **WHEN** 连续普通、Sdable、代理和第三方工具中有 MCP 已被某个窗口观察，随后清单重排、完成、停止或旧调用迟到
- **THEN** 未关联的工具按序进入普通中性活动组；仅成员 MCP 进入原窗口一次，保留动作、参数、结果及诊断。窗口更新原位替换清单，完成后的新调用留在外部，迟到结果更新原成员。后续未完成清单按实际新窗口显示；空清单、旧历史缺成员、Turn 停止均不能生成归属或步骤完成。进行中活动保持可见，已结算的可展开并读取；未完成本身不会强制展开或加阻塞标识。实际失败与已有诊断仍按原调用披露，真实的 Turn、交互和队列阻塞沿原位置显示。

#### Scenario: 识别真实工具、临时提示与缺失终态

- **WHEN** 当前 Turn 最新运行 Reasoning、真实 think 工具、未知工具或 Provider 的归一化 phase、活动及关系相继出现
- **THEN** 各 Agent 与 Custom ACP 沿同一规则消费已证事实；可选临时思考提示在后续 Part、正文或终态到达时撤下。真实工具保留标题、类别、原状态和诊断；缺失终态保持未完成，明确失败保持失败。重读不从私有字段、工具名或文字猜归属和结论，不造空提示或空组。相邻治理操作仍独立可达。
- **AND** 当前最新运行的 `reasoningSummary` 只有标题时，活动行 SHALL 显示本地化的「思考中」并沿用当前活动扫光；后续 Part 接替或正常完成时撤下该提示。

#### Scenario: 压缩形成可读的独立分界

- **WHEN** 权威 Part 已识别上下文压缩，或历史只能证明普通工具
- **THEN** 已识别者在原位置单独显示紧凑图标及本地化标题。分别按当前运行、已证完成、历史或未完成显示“正在压缩上下文”“上下文已压缩”“上下文压缩”。可读原诊断，减少动态时静态；不把旧活动放入当前动效、工具组或结论折叠。未知类别保留原工具，缺终态不自动产生失败或阻塞。

#### Scenario: 运行中直接阅读思考与工具调用

- **WHEN** 同一输出区域依次收到可读思考 A、工具调用、可读思考 B
- **THEN** 运行中它们 SHALL 归入同一过程行，只显示一行当前活动，普通工具按讨论区的封面规则选择，不把 A 或 B 铺成正文
- **AND** 展开该过程行后 SHALL 按 A、工具、B 的原序直接阅读，思考使用各自原文，界面不为段落添加「思考」「思考记录」等标题或标签，工具保留自己的标题和详情
- **AND** Claude Code 的 thinking 与 Codex 的公开摘要采用同一阅读方式
- **AND** 同一 `reasoningSummary` 从只有标题变为有可读正文时，原活动位置 SHALL 切换到已有思考呈现，展开可读该 Part 原文一次。

#### Scenario: 重读同一通道及相邻工具

- **WHEN** Human 展开因同区域出现明确最终答复而收起的过程，或在原位置重读与工具相邻的思考
- **THEN** 一次展开 SHALL 即可按原序阅读各段思考与工具调用。通道类别晚到、正文分节、分页或终结后重放时，按原 Part 和通道保留段落，每段只出现一次。复制最终答复只取答复正文。
- **AND** 原视图的展开选择与重新打开时的默认值沿用讨论阅读规则。raw 或未知通道保留原文及诊断；仅有诊断的记录保留原详情入口，仅签名或空提示不占行。
- **AND** 正常完成后展开过程或重开会话，只有标题的公开摘要 SHALL 不占行或生成空展开入口；有正文的摘要仍按原序可读。

#### Scenario: 单一推理长流使用有界预览

- **WHEN** 活跃推理区域持续增长，且没有新的 Part、工具、summary 分段或可见正文到达
- **THEN** 过程行 SHALL 使用限高、可滚动并跟随底部的多行预览
- **AND** 任何活动变化、区域结束或最终答复出现时 SHALL 回到一行或收起；推理正文 SHALL NOT 进入聊天正文或复制内容

#### Scenario: 既有独立展示边界同时是过程边界

- **WHEN** 过程之间出现任何在产品中已独立展示的项，其身份和展示方式由各自权威定义
- **THEN** 该项 SHALL 独立可见并结束当前过程行，前后即使同为工具或思考也不合并
- **AND** 交互与诊断 SHALL 保持可达，不因过程收起而隐藏
- **AND** 本规则 SHALL NOT 另建边界名单，SHALL NOT 从正文内容、类别或时间猜测边界
