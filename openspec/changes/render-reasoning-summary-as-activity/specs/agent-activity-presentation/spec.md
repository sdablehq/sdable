## MODIFIED Requirements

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
- **THEN** Reasoning、Plan 和 Tool SHALL 继续由各自的活动摘要原位呈现；当前公开摘要 SHALL 更新其活动组封面，不重复顶部等待提示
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

运行中的执行状态 SHALL 由一处 Turn 级状态指示表达。当前 Turn 的时间 block 已存在且正文尚未到达时，系统 SHALL 将可证明属于该 Session 当前执行的会话准备、首次会话建立与无正文等待反馈统一投影到其右侧状态区域，并撤下相同事实的独立提示及无内容占位。映射 SHALL 优先显示已确认的首次会话建立，其次为当前执行准备，其他运行状态使用既有处理中文案；当前公开摘要由原位活动组表达，取消同一等待提示的重复显示；仅未收到正文 SHALL NOT 被解释为历史为空、执行失败或没有返回内容。独立历史读取的加载、仅可继续、不可用及重试 SHALL 保留原展示，不挂接到历史 Turn。没有当前 Turn 时间区域时 SHALL 保持现有提示位置，不为提示创建 Turn 或虚构用时。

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

该指示 SHALL 在运行反馈期间保持同一挂载身份、固定高度和连续动效，SHALL NOT 因 Provider 的 Reasoning、Plan、Tool Part 到达、完成或文案变化而卸载、重建、切换位置或改变状态类型；既有「统一过程块形成时复用常驻时间 block 作为折叠标题」的一次交接除外。

公开摘要预览 SHALL NOT 视为撤下此状态指示的首条有效输出；有更晚 Provider Part、摘要不再运行或轮次终止时 SHALL 立即撤下旧标题。

状态指示 SHALL 与同一 Turn 的常驻时间 block 并列展示：时间固定在 block 左侧，状态指示位于右侧。状态 SHALL NOT 替换、隐藏或吸收时间，时间 SHALL NOT 替换、隐藏或吸收状态；状态出现、更新或撤下 SHALL NOT 移动左侧时间。时间 block 出现统一过程块时 SHALL 同时作为其折叠标题，SHALL NOT 产生第二处用时。累计用时的文本更新 SHALL 只更新其时间显示，SHALL NOT 重新转换未变化的消息或历史。

状态指示的动效必须持续至少 150ms 才显示；持续不足 150ms 的状态 SHALL 被跳过。执行在阈值内完成或匹配 assistant 正文先到时 SHALL NOT 展示运行中过渡指示。正文到达时，当前运行指示 SHALL 立即停止。后续运行摘要依原位活动规则表达。终态到达时，状态指示 SHALL 立即撤下。时间 block 继续遵循既有的输出顶端、过程标题与终态完整用时规则，并保持其左侧锚点不被状态撤下推动。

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

### Requirement: 内部活动类别按结构化来源判定并更新

Host SHALL 在既有 Message Part 上保留可选 activityKind（thinking、reasoningSummary、approvalReview，以及 本能力的「Provider context compaction retains an explicit conversation boundary」Requirement 约束的 contextCompaction），只作为展示类别，不产生审批授权或新的生命周期。`reasoningSummary` SHALL 仅由已验证的 summary reasoning channel 产生；`thinking` SHALL 表达已验证 raw channel；缺少 channel 且没有精确类别依据的 Reasoning SHALL 保持未知，仅在 UI 沿用 raw 的折叠外观。标准 ACP kind=think SHALL 保留为真实工具的 toolData.kind=think，SHALL NOT 映射为 reasoning 或临时思考占位；其他标准工具 kind 和实际身份按本能力的「Provider activity retains its observed identity through the shared Turn」Requirement 保留，SHALL NOT 被 title 覆盖或归为 thinking。已识别 Codex Connector 的 guardian_assessment 身份与匹配 reviewId 的结构化审批事件映射为 approvalReview；已验证 Codex 与 Claude Connector 的版本化 contextCompaction 元数据映射按本能力的「Provider context compaction retains an explicit conversation boundary」Requirement 约束。不得按 title、正文、语言、模型、端点或未知工具名猜测类别。更新省略类别时 SHALL 保留已有类别；Reasoning 的已知 summary/raw 类别冲突 SHALL 明确拒绝，其他类别的明确更新 SHALL 继续覆盖旧提示。

#### Scenario: 审批类别跨更新与恢复保持
- **WHEN** Codex 自动审批开始、更新、完成，或只收到完成事件
- **THEN** 同一 reviewId SHALL 对应同一工具 Part，保留 approvalReview、原始输入输出和运行/完成/失败状态；缺少 kind 的后续更新 SHALL 不抹除类别
- **AND** 已观察类别 SHALL 随所属持久边界保留，并在原 Agent 历史、分页和中断后重启按精确身份恢复；旧历史 SHALL 不根据 Guardian Review 名称回填

#### Scenario: reasoningSummary 类别跨更新与恢复保持
- **WHEN** 已验证的 Provider 为 Reasoning Part 提供 summary channel，或只收到带类别的完成事件
- **THEN** Host SHALL 在同一 Part 上保留 reasoningSummary，后续缺少 channel 的更新 SHALL NOT 抹除已知类别；同一 Part 出现冲突的 summary/raw 类别 SHALL 明确失败关闭
- **AND** 同一 Provider Session、Provider Turn、原生 item 和 Part 的类别事实 SHALL 经所属持久边界保留，并在 Agent 历史、分页及重启恢复；重放省略 channel 但已有唯一精确类别记录时 SHALL 恢复该记录，没有依据时 SHALL 保持 unknown，不根据正文或语言回填

#### Scenario: 临时思考提示不替代真实工具
- **WHEN** Provider 投影使用临时思考提示，且当前运行 Turn 的最新 Provider Part 为 running Reasoning
- **THEN** 该投影 MAY 显示无类型 icon、无状态圆球的“正在思考”并复用既有扫光；后续 Provider Part 到达或 Turn 终结后 SHALL 撤掉该临时提示，不推断或修改原始 Part 状态
- **AND** `kind=think` 的真实工具及其标题、状态、详情 SHALL 保持工具行，公开思考正文和失败详情 SHALL 继续可达；不改变原始 Part 状态或 Core Turn 生命周期

#### Scenario: 异常与未知工具保持明确
- **WHEN** 内部活动为 incomplete，或工具缺少可确认类别
- **THEN** 自动审批与 raw 思考 SHALL 保留明确类别、已观察正文、原始状态与诊断详情，但 SHALL NOT 仅凭 incomplete 添加异常或当前阻塞标记；非当前 raw 思考与审批 SHALL 使用静态、中性的类别标题，SHALL NOT 冒称仍在执行或已经成功
- **AND** 错误复制 SHALL 在展开详情中保留实际诊断；当前工作阻塞 SHALL 复用既有权威错误、交互、队列暂停及执行 blocker 提示，而非由 Part 状态另行推断
- **AND** 读取、命令、修改、搜索、图片及普通 MCP SHALL 保留既有动作展示；未知工具 SHALL 保留通用工具展示，不因名称含 thinking、review 或 Guardian Review 而改变类别

#### Scenario: 已结束的内部提示不堆积为历史条目
- **WHEN** Provider 投影退休临时内部提示，且非当前 Reasoning 没有非空公开正文、输入输出或结构化诊断材料
- **THEN** 该投影 SHALL 隐藏无材料的 Reasoning 占位，包括仅被历史回放标为 incomplete 的占位；成功审批的独立展示由 Codex 投影决定，`kind=think` 与普通工具及其失败 SHALL 保持真实动作和详情
- **AND** 有正文或诊断材料的 raw/unknown Reasoning SHALL 在展开明细以静态思考记录保留；有内容的 reasoningSummary Part SHALL 按「Structured reasoning follows its observed channel in the timeline」使用同一活动组的正文折叠规则；有结果的 `kind=think` 工具 SHALL 保留自身真实标题、身份和详情；incomplete SHALL NOT 单独成为创建空条目、默认展开诊断或优先选作封面的依据
- **AND** 无可见活动的分组及过程折叠 SHALL 不产生空壳；尚存活动组 SHALL 从原 Part ID 保持分组身份和展开选择

### Requirement: Reasoning channels require observed protocol facts

The common projection SHALL create a visible Reasoning Part only when ACP supplies a structured reasoning fact such as `agent_thought_chunk`. It SHALL NOT infer reasoning from prose, title, language, model name, endpoint or Connector version.

Host SHALL normalize an optional reasoning channel when an ACP Adapter can prove it from its supported protocol contract: `summary` for a Provider's public, display-oriented reasoning summary, and `raw` for raw reasoning content. The shared bridge contract SHALL accept `_meta.sdable.reasoning = {version: 1, kind: summary|raw}` from any ACP Provider; an Adapter MAY additionally interpret verified private metadata, but private and shared channels for one update SHALL agree or fail closed. Provider names, model names, endpoints and Connector versions SHALL NOT establish the channel. 缺失、未知版本或不支持的 channel 值 SHALL 保持未知；已支持协议的结构损坏或共享/私有已知值冲突 SHALL 沿既有协议错误通路明确诊断并关闭当前 Turn。系统 SHALL NOT 从正文、语言、位置或 Turn outcome 推断 channel。

#### Scenario: Structured reasoning is normalized once

- **WHEN** any ACP Provider sends nonempty `agent_thought_chunk` updates followed by completion, failure or interruption
- **THEN** the Host SHALL retain one Reasoning Part identity with the observed status, visible text and channel when supplied
- **AND** later updates without channel metadata SHALL NOT erase a known channel; conflicting summary/raw metadata for the same Part SHALL fail closed

#### Scenario: Unsupported reasoning shape remains ordinary prose

- **WHEN** an endpoint returns reasoning-like text as ordinary `agent_message_chunk`, or supplies only a signature without visible reasoning content
- **THEN** the common projection SHALL treat the ordinary text as assistant prose and SHALL NOT create a Reasoning row or fabricate a title from text
- **AND** no empty visible Reasoning row SHALL be created for the signature-only case

#### Scenario: 同一原生 item 的 summary 与 raw 分别保留
- **WHEN** 一个原生 reasoning item 同时提供非空 summary 与 raw，无论来自流式、完成事件或历史回放
- **THEN** Host SHALL 保留两个独立 Reasoning Part，保留同一原生 item 身份，各自正文、类别和状态 SHALL 不相互混入或覆盖
- **AND** 每个通道的后续更新 SHALL 接续其稳定 Part，公开摘要 SHALL 使用共享活动的折叠规则，raw SHALL 保持既有折叠详情

#### Scenario: 省略 channel 的双通道更新拒绝猜测
- **WHEN** 同一原生 item 已有多个 Reasoning 通道候选，后续更新省略 channel 且不能唯一证明归属
- **THEN** Host SHALL 明确报告协议诊断并关闭当前 Turn，不按最近 Part、正文或到达位置选择通道
- **AND** 已观察的两通道材料及身份 SHALL 保留，SHALL NOT 静默合并或改写

#### Scenario: 非法元数据与未知扩展分别处理
- **WHEN** reasoning channel 缺失、版本不支持、值不支持，或受支持结构损坏、已知共享/私有值冲突
- **THEN** 前三者 SHALL 保持未知且不猜测，后两者 SHALL 给出实际协议诊断并关闭当前 Turn
- **AND** 等价事实 SHALL 跨 Provider 使用同一公共规则，Provider 名称、模型、语言与文本内容 SHALL 不参与判断

#### Scenario: 摘要分类不依赖其他独立能力事实
- **WHEN** 任意 ACP Provider 提供合法的 summary/raw 通道，但未提供原生历史身份、原生用时或治理调用归属
- **THEN** Host SHALL 按通道事实投影对应类别与可见性，SHALL NOT 因缺少其他独立能力事实而忽略该合法通道
- **AND** 类别持久关联、原生时间和治理锚点 SHALL 分别只消费各自可证明的身份；一个事实 SHALL NOT 代替另一个事实或扩大其资格

### Requirement: Structured reasoning follows its observed channel in the timeline

已验证的 summary Reasoning SHALL 与相邻普通工具或思考使用同一活动分组。当前最新的运行摘要具有完整 Markdown 粗体或 ATX 标题且已有可读正文时，该标题 SHALL 在原位活动组封面作为单一弱化状态提示；只有标题而无可读正文时，原位活动组封面 SHALL 显示本地化思考状态文案并沿用当前活动动效，SHALL NOT 显示该标题。后续摘要更新同一活动封面，工具或正文开始及终态 SHALL 退休过期提示。在准备、建立会话或待用户交互期间，既有 Turn 状态规则保留相应反馈。标题只作为展示文案使用；标题识别仅处理原 Part 开头，不将延续片段或显示分段的格式当成新标题。没有正文的已结束摘要 SHALL 不生成可见活动行或空展开入口。非空正文和待补读范围 SHALL 保留在共享活动明细，可读正文使用共享 Markdown，文本不得进入答复复制。终态组有普通工具时用实际工具动作作封面，无工具而有摘要正文时用单一中性过程封面。

A raw Reasoning Part, and a Reasoning Part whose channel is unknown or unsupported, SHALL retain the existing localized static category title and collapsed detail. Raw reasoning SHALL NOT enter assistant answer text or copied answer content. Adjacent raw Reasoning and tool-call Parts SHALL enter one expandable activity group in observed order; a group containing tool calls SHALL use the observed tool action as its cover.

 Empty or signature-only Reasoning SHALL NOT create a visible historical row. These rules SHALL apply equally across Providers that supply the same structured fact and SHALL NOT alter Part identity, status, content, governance authority or Turn lifecycle.

#### Scenario: 公开摘要按普通输出铺开

- **WHEN** 已验证的公开摘要含完整标题和正文、只有完整标题、只有正文，或只有签名及空白
- **THEN** 界面 SHALL 在共享过程或活动组中收起正文。只有标题的摘要 SHALL 不留下“已思考”独立行，只有正文或待补读正文才参与详情。
- **AND** 结束后公开摘要 SHALL 不作工具组封面，不进入答复复制；共享活动展开后直接读正文，不为每段额外创建展开层

#### Scenario: Adjacent tools use the common reasoning group

- **WHEN** a raw or unknown-channel Reasoning Part is adjacent to one or more tool-call Parts in the same assistant message
- **THEN** they SHALL enter one expandable group in observed order with stable identities
- **AND** a group containing tool calls SHALL use the actual tool action as its cover; a reasoning-only group SHALL use the static category title
- **AND** tool arguments, results, failure diagnostics and Reasoning text SHALL remain unchanged

#### Scenario: 当前公开摘要标题更新已有状态

- **WHEN** 已验证的 summary Reasoning 是当前运行轮次的最新 Provider Part，分片拼成完整标题，或另一个摘要、工具、正文、完成通知随后到达
- **THEN** 之后到达可读正文时，完整标题 SHALL 作为普通文本更新当前原位活动组的状态指示；仅有标题而无可读正文时 SHALL 显示本地化思考状态文案并沿用当前活动动效；标题不完整时 SHALL 沿用既有运行提示，不先显示半截 Markdown 标记
- **AND** 后续 Part 或结束事实 SHALL 使过期提示失效；后台、历史、raw 和未知类别 SHALL NOT 提供标题，当前交互及准备反馈 SHALL 保持既有优先级
