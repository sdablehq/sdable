## MODIFIED Requirements

### Requirement: 预定义场景统一标题与正文

本 Requirement 中普通正文与展示字段的保留范围 SHALL 遵守 Agent 正文所有权：实时与 Agent 实际重放可见，SHALL NOT 由 Core 保存完整正文。Core SHALL 仅保存来源锚点、必要治理事实及尚未结清的输入；明确结清后清理队列正文，已知同身份重试以原指纹校验。
SDable 预定义场景 SHALL 在生产入口明确提供 title 与 content。现有 Transcript 的 event.content SHALL 保存展示标题，text part SHALL 保存实际正文；固定预设任务 SHALL 复用同一品牌标题与折叠组件，默认只显示标题；Human 交互响应 SHALL 直接展示实际内容，SHALL NOT 使用该折叠组件或显示预设标题。标题 SHALL NOT 根据正文匹配或截断生成。普通 Composer 输入 SHALL 只采用共享浅青色表面，不获得预设身份。

#### Scenario: 所有预定义入口
- **WHEN** 完善方案、确认 Definition、发送方案调整、推进或继续执行、Evidence Review、问题回答或表单响应生成消息
- **THEN** 预设任务 SHALL 有明确标题和完整正文，实时及实际可恢复投影使用相同矩形折叠样式；交互响应 SHALL 保留原事件事实并按回答语义直接展示
- **AND** 预设图标 SHALL 不遮挡标题或正文；静态消息 SHALL 不制造展开入口

#### Scenario: 预设默认任务与主动输入分层

- **WHEN** Human 发起预设方案任务、发送调整或启动包含已提交意见的返工
- **THEN** 展开的预设消息 SHALL 分别展示 Sdable 默认内容与实际 Human 输入，默认内容 SHALL 使用次要文本样式；两个部分均有内容时才显示分割线
- **AND** 实时与可验证的 Agent 重放 SHALL 保留各段归属。没有结构的历史保持原文；普通 Composer 输入及交互回答沿用现有呈现
- **AND** Agent 返回的额外前后内容 SHALL 独立保留，SHALL NOT 参与计算已验证正文的分段，也不改写用于纠正的原正文
- **AND** 展示分割线与 Session 标题 SHALL NOT 成为 Agent 指令或改变意见的权威归属

#### Scenario: 交互回答即时进入来源 Session 的对话流
- **WHEN** Human 在进行中的 Agent Turn 回答选择题、表单、URL 或操作许可请求，且 Host 已成功持久化该回答
- **THEN** 当前展示来源 Session 时，界面 SHALL 立即在可证明的原 Part 锚点显示 Host 返回的同一 SessionEvent，不显示预设 icon、标题或展开控件，也不等待 Agent Turn 结算或下一次 Transcript 刷新；无可证明锚点时 SHALL 不在聊天流渲染回答
- **AND** 重复刷新、后续流式输出与历史重载 SHALL 保持该事件唯一；切换到其他 Session 时 SHALL NOT 将回答插入其他对话
- **AND** 校验或持久化失败 SHALL 保留交互面板及输入，不得显示尚未接纳的回答

#### Scenario: Agent 只消费正文
- **WHEN** 预定义消息被发送
- **THEN** Agent SHALL 仅消费正文及原有必要上下文，展示标题 SHALL NOT 被拼接为指令
- **AND** source、title 与展开动作 SHALL NOT 赋予确认或执行权限

#### Scenario: 失败与历史恢复
- **WHEN** 请求未接纳、接纳后失败、重载或分页读取
- **THEN** 未接纳请求 SHALL NOT 伪造持久记录；尚未结清输入的标题与正文 SHALL 保持原值，已结清的判重使用原始提交摘要；相同 Turn ID 的不同标题 SHALL 被视为不同输入
- **AND** 缺少标题正文结构的旧记录 SHALL 保持原始内容，不按文案推测场景或自动改写

#### Scenario: 中断后编辑预定义消息
- **WHEN** Provider 已声明且实际实现原生纠正能力，Human 使用中断消息编辑入口编辑预定义讨论消息
- **THEN** 编辑框 SHALL 加载正文而非标题，取消 SHALL 恢复原正文
- **AND** 修改后重新发送 SHALL 成为普通 composer 输入；原替换关系由 Core 保存，原正文仅在当前缓存或 Agent 能重放时可见
- **AND** 未实现原生纠正能力时 SHALL 不开放编辑入口，旧调用 SHALL 明确拒绝，不把纠正请求当作普通续聊或替换原锚点

### Requirement: 消息阶段仅来自可验证的协议事实

本 Requirement 中普通正文与展示字段的保留范围 SHALL 遵守 Agent 正文所有权：实时与 Agent 实际重放可见，SHALL NOT 由 Core 保存完整正文。Core SHALL 仅保存来源锚点、必要治理事实及尚未结清的输入；明确结清后清理队列正文，已知同身份重试以原指纹校验。

Host SHALL normalize an optional visible message phase (`commentary` or `finalAnswer`) when an ACP Adapter can prove the phase from its supported protocol contract and associate it with the same message identity across streaming fragments. The shared bridge contract SHALL accept `_meta.sdable.messagePhase = {version: 1, value: commentary|finalAnswer}` from any ACP Provider; an Adapter MAY additionally interpret verified private metadata, but private and shared phases for one update SHALL agree or fail closed. The normalized phase SHALL be consumed by the common projection for every Provider that supplies an equivalent fact. Provider names, model names, endpoints and text position SHALL NOT establish a phase. The phase SHALL NOT change Core Turn lifecycle. The system SHALL NOT persist raw Provider metadata, infer phase from prose, or backfill unknown history.

#### Scenario: 流式阶段经持久化和重启保留
- **WHEN** any ACP Adapter supplies a supported shared or Adapter-verified private `commentary` or `finalAnswer` phase for `agent_message_chunk`
- **THEN** Host SHALL 保留对应消息阶段及消息身份，后续不带阶段的片段 SHALL NOT 擦除已知阶段
- **AND** 实时、终态内存投影和 Agent 返回相同字段的历史重放 SHALL 保留阶段；纯阶段更新 SHALL 不重复正文

### Requirement: 过程说明按消息阶段折叠并保留展开选择

Only a nonempty `finalAnswer` SHALL establish the final-answer transition. Before it, the common projection SHALL keep commentary, ordinary Tool activity, raw Reasoning and public reasoning summary visible and streaming. On the first nonempty finalAnswer in a provable presentation region, prior commentary, ordinary Tool activity and raw Reasoning in that same region SHALL enter one default-collapsed process projection in original order. 既有 Steering 及明确隔离的治理边界 SHALL 保持独立；一个区域的 finalAnswer SHALL NOT 将另一独立区域的过程收起或重新合并到其前方。普通只读附加内容仅改变展示分段时 SHALL 保留原区域归属与展开选择。 Public reasoning summary SHALL remain visible outside the process block and SHALL NOT be hidden by it. Unknown content, invalid or incomplete text, Plan, ActionExecution, human interactions, Definition Review and governed results SHALL remain outside the block. If the Turn fails, stops or has an unknown outcome and the projection contains a finalAnswer, the successful process fold SHALL NOT be presented; the full observed process SHALL remain recoverable. Failure diagnostics SHALL follow the applicable turn-error and operation contracts, including the existing dismissal choice; process disclosure SHALL NOT change their applicability or the availability of applicable recovery actions.

#### Scenario: 最终答复开始时整轮过程统一收起
- **WHEN** 关联 Turn 的 Assistant 消息首次出现非空 finalAnswer 文本 Part，包括仍在 streaming 的 Part
- **THEN** 界面 SHALL 将首个非空 finalAnswer 之前已明确标记 commentary 且未标记 incomplete 的普通文本（允许仍标记 running）、普通工具活动及 raw Reasoning 统一放入一个默认收起的过程说明块；工具穿插或独立内容 SHALL NOT 将过程拆成多个折叠块；已验证公开推理摘要遵循 render-reasoning-summary-as-activity 的原位活动标题及共享活动折叠规则
- **AND** 过程块 SHALL 位于首个纳入条目的位置，块内保持原始相对顺序；未知及治理内容保留在块外并保持彼此相对顺序，最终答复在块外继续流式更新
- **AND** 首段最终答复到来前 SHALL 保持过程正文流式展开；仅有空阶段标记或没有明确最终答复时 SHALL NOT 折叠，也 SHALL NOT 因折叠而推断 Turn 终结或提前显示复制按钮

#### Scenario: 公开摘要不随过程块收起

- **WHEN** the first nonempty finalAnswer arrives and prior process content forms the default-collapsed process block
- **THEN** public reasoning summary SHALL remain visible outside the block in its observed position
- **AND** 过程开合、后续流式追加和失败恢复 SHALL NOT 隐藏、复制或移动摘要；展开后所有已观察材料 SHALL 恢复原相对顺序，raw 详情保持自身既有展开规则
- **AND** 过程开合 SHALL NOT 改变轮次错误提示的适用条件、既有关闭选择或对应操作恢复动作的可用性；错误提示的呈现 SHALL 继续遵循其所属合约

#### Scenario: 最终答复中断后恢复完整过程
- **WHEN** 已开始输出 finalAnswer 的 Turn 以失败、停止或结果未知结算，或其 Assistant 消息被标记 interrupted
- **THEN** 界面 SHALL 不再使用成功结论的过程折叠，并 SHALL 展示原有 commentary、工具活动及公开 Reasoning 的共享活动详情与失败诊断
- **AND** 未完成的 Definition Review MAY 展示已到达的部分材料，但 SHALL NOT 呈现为可确认的完整方案；刷新与历史分页在 Agent 实际重放对应材料时 SHALL 保持相同结果；缺失时 SHALL 明确历史状态

#### Scenario: 过程展开选择在结论流式更新期间保持
- **WHEN** Human 展开或收起过程块，随后同一最终答复追加文本、增加后续 Part 或 Turn 结算
- **THEN** 界面 SHALL 保留该过程块的展开选择，不重复创建局部过程块；最终答复之后的内容 SHALL 留在块外
- **AND** 刷新或历史分页在 Agent 实际提供原有消息阶段时 SHALL 重新推导同一个默认收起的过程块；新 Turn SHALL NOT 混入旧 Turn 的过程或改变旧块的展开选择

#### Scenario: 未知阶段和异常内容不被隐藏
- **WHEN** 阶段缺失、值非法、同一消息阶段冲突，或记录来自未携带阶段的历史
- **THEN** 未知内容 SHALL 保持可见，SHALL NOT 通过文本位置、Turn outcome 或 Provider 名称推断最终答复
- **AND** 畸形或冲突的 shared/private phase SHALL 产生明确协议诊断并终止当前 Turn；其他 Provider 的同名私有 metadata SHALL NOT 被解释为 Codex phase unless its Adapter verifies that contract

#### Scenario: 治理内容始终独立可见
- **WHEN** 过程说明包含 Definition Review 标记，或时间线包含 Human 审批交互、ActionExecution 或 Plan 节点
- **THEN** 这些内容和诊断 SHALL NOT 被过程说明折叠隐藏
- **AND** 未关联 Plan 的 MCP 调用 SHALL 按 Provider 规则参与普通活动和过程说明，不因 SDable 身份或 incomplete 状态排除；普通工具和 Reasoning 的历史状态 SHALL NOT 单独阻止过程折叠，调用详情与原始失败状态 SHALL 在展开后保留
- **AND** Plan 内非运行的普通工具调用 SHALL 使用中性的活动详情折叠，不将 incomplete 当作当前阻塞而默认展开，也不得将混合结果统称为已完成；真正的交互与执行 blocker SHALL 继续独立可见
- **AND** incomplete 文本以及最终答复之后的内容 SHALL 保持可见

#### Scenario: 摘要追加与过程折叠遵守 Steering 边界
- **WHEN** 同一 Turn 的公开摘要 Part 已发布前缀 A，成功 Steering S 固定该输出边界，随后同一 Part 追加 B，或其前后继续出现工具、raw、commentary 与 finalAnswer
- **THEN** 界面 SHALL 保持 A、S、B 的顺序及原始完整内容；A 与 B SHALL 以协议实际收到的正文增量顺序确定，后来的分节组织 SHALL NOT 重排已经发布的 A；类别晚到、无文本完成通知、过程开合及 Turn 结算 SHALL NOT 扩大 S 之前的已发布前缀或隐藏 S
- **AND** 原区域内摘要与过程交错 SHALL 保持原位；Steering 后的独立区域 SHALL 按其自身已验证 phase 决定折叠，不将新输出并回 S 之前
- **AND** 已有工具的状态和结果在原条目更新，展示分段不新增 Turn、不改变终态资格、不重复同轮计时与复制入口
- **AND** 历史、分页和重启 SHALL 仅在有可验证边界时恢复该顺序；缺少依据时保留读取状态和诊断，不从摘要正文、时间或类别推断 Steering 位置

### Requirement: 聊天用时与完成时刻按所属轮次呈现

聊天执行用时与完成时刻 SHALL 消费精确关联的 Provider 原生时间事实。

Core 接纳、派发和结算时间 SHALL 仅承担治理、恢复与审计，不作为聊天执行用时的回退来源。运行中的 Turn 状态与累计用时 SHALL 并列呈现在同一常驻时间 block：累计用时固定在左侧，运行状态位于右侧；状态 SHALL NOT 替换、隐藏或移动用时，用时 SHALL NOT 替换、隐藏或移动状态。时间 block 所属输出区域出现过程块时 SHALL 复用为该区域的过程折叠标题；Steering 或已验证治理边界导致其他展示区域拥有过程控制时 SHALL NOT 复制该轮原生用时。

在拥有原生时间展示资格的输出区域，过程控制 SHALL 复用既有顶端时间 block，SHALL NOT 复制、移动或移除它；其他因既有 Steering 或治理边界隔离的区域可使用既有过程控制但 SHALL NOT 再显示同轮用时。

#### Scenario: 运行用时固定在输出顶端
- **WHEN** 当前 Session 正在执行 Turn 且已取得精确关联的 Provider 原生开始时间
- **THEN** Assistant 输出 SHALL 持续展示唯一一处累计用时：一个常驻时间 block 位于输出顶端、分隔线上方并左对齐；没有统一过程块时它是静态时间行，出现统一过程块后同一 block 成为过程折叠标题；该 block SHALL NOT 被移除、复制或移动到另一行；首条输出前 SHALL 在待输出位置展示
- **AND** 该累计用时 SHALL 固定在 block 左侧；运行状态 SHALL 位于其右侧；状态出现、更新或撤下 SHALL NOT 移动、隐藏或替换左侧累计用时
- **AND** 在运行状态尚未因正文或终态撤下前，该累计用时 SHALL 与同一 Turn 的稳定运行状态并列展示；状态 SHALL NOT 替换或隐藏用时，用时 SHALL NOT 替换或隐藏状态
- **AND** 正文或终态到达后，运行状态 SHALL 立即撤下；累计用时 SHALL 保留在同一 block，取得原生终态耗时时显示原生完整用时，SHALL NOT 因为状态撤下而移动或消失
- **AND** 用时 SHALL 按整秒显示，60 秒前为 `59s`，60 秒起为 `1m 0s`，3600 秒起为 `1h 0m 0s`；切换 Turn 或 Session SHALL NOT 沿用旧计时

#### Scenario: 终态完成时刻持续可读
- **WHEN** 关联 Turn 已进入 Core terminal，且 Provider 原生完成时间可用
- **THEN** 对应 Assistant 消息 SHALL 在底部复制按钮旁直接展示 Provider 原生完成时间的本地完成时刻：本地日期为今天时显示 `HH:mm`，昨天及更早显示本地化的月日及 `HH:mm`，均不显示秒和年份，不依赖 hover；刷新、历史分页和新 Turn 开始后仍可见
- **AND** 顶端常驻时间 block SHALL 保留并冻结为 Provider 明确报告的完整耗时；仅在未报告耗时且提供同轮有效起止时间时按该原生时间计算，SHALL NOT 在终态移除或改用另一处重复时长
- **AND** failed、interrupted 和 unknown 终态在具有可验证原生结束时间时 SHALL 同样保留该时刻；缺少或无效时间的历史记录 SHALL NOT 猜测或显示伪造时刻

#### Scenario: 历史逐轮时间不形成底部孤立计时
- **WHEN** Human 重载、补页或重新挂载包含多个可验证原生 Turn 的对话窗口
- **THEN** 每轮已加载输出 SHALL 在其首个输出区域上方展示唯一的原生用时及与正文之间的分隔线，SHALL NOT 只保留最后一轮或统一追加到聊天末尾
- **AND** 分段与折叠 SHALL 不复制同轮时间；原生时间或身份缺失时 SHALL 不补造数值、不借用 Core 时间，也不产生无所属输出的终态计时

#### Scenario: 原生时间缺失与运行估算
- **WHEN** Provider 未提供某轮时间、只提供耗时，或运行中只提供开始时间
- **THEN** 界面 SHALL 仅展示可证明的字段；没有开始时间时 SHALL 不伪造动态计时，没有完成时间时 SHALL 不由本机接收时刻补造完成时刻
- **AND** 有原生开始时间时运行中的累计值 SHALL 仅是展示估算；取得明确原生耗时后 SHALL 以该结果结算，SHALL NOT 从 API 单独耗时或各工具耗时相加冒充整轮耗时

#### Scenario: 过程折叠后流式输出只有一处用时
- **WHEN** 最终答复开始输出并产生统一过程块，但关联 Turn 尚未终结
- **THEN** 过程标题 SHALL 承接唯一的累计用时，独立顶端计时 SHALL 不再渲染；展开、收起与最终答复追加 SHALL 保持此规则
- **AND** Turn 终结后 SHALL 使用持久时长，下一 Turn 没有过程块时 SHALL 正常显示自己的顶端计时；没有明确最终答复或可折叠过程时 SHALL 保留顶端计时

#### Scenario: 过程折叠标题展示关联 Turn 用时
- **WHEN** 消息显示统一过程折叠块
- **THEN** 标题 SHALL 显示“用时 xxx”和其后的展开箭头，下方显示与过程块等宽的分隔线；点击标题 SHALL 展开或收起原有过程内容
- **AND** xxx SHALL 复用既有整秒时长格式，运行时取关联 Turn 累计用时，终态取有效的持久 finishedAtMs 与 startedAtMs 之差；缺少有效时间 SHALL 显示“用时未知”，不得猜测

#### Scenario: 摘要先到仍保持顶端唯一时间
- **WHEN** 本轮公开摘要先于可收起过程项到达，随后非空 finalAnswer 建立过程折叠，或 Human 开合该过程
- **THEN** 唯一时间 block SHALL 始终在该原生轮次首个输出区域顶端；该区域存在过程控制时复用该 block，SHALL NOT 移到摘要下方；其他展示区域的过程控制 SHALL NOT 新增第二处同轮时间
- **AND** 有有效原生用时时 SHALL 使用该事实；缺少或无效时 SHALL 使用既有未知用时文案，不借 Core 时间补造数值

### Requirement: 问答历史保留明确配对并直接呈现
Host SHALL 独立保存已验证问题请求、Human 精确响应及其 Session/Turn/请求身份，并从该唯一治理事实生成有序 question/answer 展示。可证明的 Part 展示锚点 SHALL 与回答事实共存；锚点缺失时 SHALL 不在聊天流渲染。该变化 SHALL 不新增交互生命周期或 Agent 必填参数，不改变等待工具的原响应、source、kind 与确认权限。UI SHALL 只使用完整有效的 Host 配对事实，不从标题、正文或换行猜测问答结构。

#### Scenario: 回答一题或多题
- **WHEN** Human 回答一个或多个问题且 Host 成功持久化该响应
- **THEN** UI SHALL 按请求顺序逐组显示问题与答案；问题 SHALL 使用较弱但可读的文字颜色、单行和超宽省略号，完整问题 SHALL 保留供辅助技术读取及原生提示查看
- **AND** 对应答案 SHALL 使用正常正文样式完整展示，允许多行与自然换行；SHALL 不显示 icon、标题、预览副本、展开控件或额外答案折叠

#### Scenario: 重新读取问答历史
- **WHEN** 问答响应经重载、分页或离线历史恢复后重新展示
- **THEN** 同一治理事件 SHALL 保持相同的问题顺序和精确答案；Agent 历史具有唯一可证明的展示锚点时 SHALL 在原位置显示，否则 SHALL 不在聊天流渲染；历史回答 SHALL 不作为恢复 prompt 或再次交付的许可

#### Scenario: 取消或历史缺少结构
- **WHEN** Human 取消问题，或旧交互记录缺少有效的 question/answer 配对事实
- **THEN** UI SHALL 在普通浅青色输入表面完整展示已有字面正文，不制造答案、预设标题、折叠或猜测分组
- **AND** 旧回答仅按版本化维护转换为可归属的只读事实；响应校验或保存失败 SHALL 保持原 pending 与重试语义

#### Scenario: 无 Agent 顺序锚点时阅读独立治理问答

- **WHEN** Host 已记录 Human 问答，但 Agent 历史中缺少可确认的相对位置
- **THEN** 聊天流 SHALL 不渲染该问答或追加末尾入口；持久交互结果 SHALL 保留，取得唯一可验证的原 Part 后 SHALL 在原位置展示一次
- **AND** 缺少有效配对的旧记录 SHALL 在可验证原位置或已有独立领域入口原样可读，不从换行或文案猜测配对；SHALL NOT 将这些记录伪装为完整 Agent 对话或改变 Provider 历史顺序

#### Scenario: 迟答通过接续位置进入对话
- **WHEN** 已声明的工作流交互原 Turn 已结束，Human 保存回答并经其准入继续来源 Session
- **THEN** 原交互 SHALL 保存并直接显示回答；Host SHALL 从该结果生成等价输入，经同一 Session 队列派发后在真实接续消息位置显示来源引用与实际状态，完整答案仍只在原交互结果区域展示
- **AND** 内部请求、交互标识与投递说明 SHALL 通过非正文上下文传递，不作为队列或聊天正文展示；没有继续请求时 SHALL 不制造接续消息

#### Scenario: 原位置与接续位置共同可见
- **WHEN** 原 Part 锚点和接续消息均已可靠关联同一已处理交互
- **THEN** 原交互 SHALL 保留直接可读的结果气泡；接续消息 SHALL 仅按统一队列事实显示来源引用与实际状态，SHALL NOT 复制完整答案或生成无定位副本
- **AND** 接续失败 SHALL 保留已保存答案和仅重试接续的入口；入队或启动 SHALL 不被展示为 Agent 已使用答案

#### Scenario: 关联不可证明时不隐藏必要回答
- **WHEN** 原请求与接续位置均缺失、尚未加载、跨 Session 或存在身份冲突
- **THEN** 界面 SHALL 从同一持久交互的详情入口保留结果读取能力并说明关联不可用，SHALL NOT 在聊天底部创建独立未定位结果气泡，也不得用时间、正文、最后一轮或工具名称猜测位置
- **AND** 后续可靠关联出现时 SHALL 恢复原锚点入口，不经历结果气泡先无定位再搬移；未知旧内容 SHALL 保持可读，不按固定文案批量删除

#### Scenario: 回答位置来自原请求而非回答时现场
- **WHEN** 提问后 Agent 继续输出、并发提出其他问题、原 Turn 结束或 Host 重启后 Human 回答
- **THEN** 结果 SHALL 消费原请求已固定且可验证的来源关联，原请求有可读原位置时 SHALL 仍附着该位置
- **AND** SHALL NOT 以回答时最后一个 Part、当前最新 Turn、工具结果正文或时间接近重新确定位置；原位置未加载时 SHALL 保留原交互详情入口，不生成底部副本

### Requirement: Definition 文档使用稳定页签

系统 SHALL 在确认面显示总览、说明、提案、需求、设计和任务六个固定页签，默认选择总览。总览 SHALL 展示已到达的标题、目标、说明及全部文档正文，且 SHALL NOT 显示骨架或未到达文档的空标题；说明与四个文档 SHALL 分别有独立页签。页签选择 SHALL NOT 改变权威材料或授予确认。

#### Scenario: 文档乱序到达
- **WHEN** 任务先于提案到达且 Human 切换到任务
- **THEN** 后续提案 SHALL NOT 插入任务上方或切换当前页签
- **AND** 总览 SHALL 无文档骨架

#### Scenario: 总览展示完整材料
- **WHEN** 说明和各文档陆续到达或完整方案已生成
- **THEN** 总览 SHALL 展示全部已到达正文，不以说明代替其余材料
- **AND** 说明 SHALL 可单独查看，单文档页签选择 SHALL 保持

#### Scenario: 完整方案没有需求
- **WHEN** 完整方案的 specs 为空
- **THEN** 需求页签 SHALL 显示明确的无需求提示而非骨架

#### Scenario: Definition 输出中断时保留已到达材料
- **WHEN** Assistant 已输出部分 Definition Review，但 Turn 在完整 JSON 围栏形成前中断
- **THEN** 确认面 SHALL 展示可安全解析的已到达字段并明确标记中断，SHALL NOT 显示仍在生成或允许确认
- **AND** 刷新后 SHALL 仅使用 Host 当前缓存或 Agent 实际重放的部分材料；无法恢复时 SHALL 显示明确历史状态并保留 Core Turn 中断事实，不得把部分内容视为独立完整 Review 或确认依据

## ADDED Requirements

### Requirement: Agent 历史恢复使用轻量加载提示

界面 SHALL 仅在既有 Agent 历史读取处于加载状态时，以无边框、无卡片底色的文字提示展示“正在从Agent恢复上下文”，并在文字末尾显示动态省略号。提示 SHALL 复用共享聊天加载动效和既有减少动态效果偏好，不新增恢复状态或改变 Host 的历史读取、失败与重试语义。

#### Scenario: 打开 Session 等待恢复上下文

- **WHEN** Human 打开已有 Session 或子会话详情，界面正在等待 Agent 历史读取结果
- **THEN** 中文界面 SHALL 展示“正在从Agent恢复上下文”及末尾动态省略号，英文界面 SHALL 提供对应本地化文案；提示 SHALL 无边框、无卡片底色
- **AND** 减少动态效果开启时 SHALL 保留静态省略号，装饰性省略号 SHALL 不触发辅助技术反复播报

#### Scenario: 恢复结果替换加载提示

- **WHEN** 历史读取返回已加载、尚未开始、仅可继续或不可用结果，或 Human 显式重试
- **THEN** 界面 SHALL 依据既有历史状态移除或重新展示加载提示；不可用的实际原因与重试入口 SHALL 保持可见
- **AND** 治理记录 SHALL 依据可验证锚点呈现在原位置，未定位记录不进入聊天流，动画 SHALL 不推断恢复成功、创建 Turn 或触发额外历史请求
