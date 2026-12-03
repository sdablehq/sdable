## MODIFIED Requirements

### Requirement: 内部活动类别按结构化来源判定并更新

Host SHALL 在既有 Message Part 上保留可选 activityKind（thinking、approvalReview，以及 本能力的「Provider context compaction retains an explicit conversation boundary」Requirement 约束的 contextCompaction），只作为展示类别，不产生审批授权或新的生命周期。标准 ACP kind=think SHALL 保留为真实工具的 toolData.kind=think，SHALL NOT 映射为 reasoning 或临时思考占位；其他标准工具 kind 和实际身份按本能力的「Provider activity retains its observed identity through the shared Turn」Requirement 保留，SHALL NOT 被 title 覆盖或归为 thinking。已识别 Codex Connector 的 guardian_assessment 身份与匹配 reviewId 的结构化审批事件映射为 approvalReview；已验证 Codex 与 Claude Connector 的版本化 contextCompaction 元数据映射按本能力的「Provider context compaction retains an explicit conversation boundary」Requirement 约束。不得按 title、正文或未知工具名猜测类别。更新省略类别时 SHALL 保留已有类别，明确的新类别 SHALL 覆盖旧提示；旧历史缺少类别时 SHALL 保持未知。

#### Scenario: 审批类别跨更新与恢复保持
- **WHEN** Codex 自动审批开始、更新、完成，或只收到完成事件
- **THEN** 同一 reviewId SHALL 对应同一工具 Part，保留 approvalReview、原始输入输出和运行/完成/失败状态；缺少 kind 的后续更新 SHALL 不抹除类别
- **AND** 实时及成功 Agent 重放 SHALL 保留所报告类别，重启后 Agent 无该字段时不得猜测；旧历史 SHALL 不根据 Guardian Review 名称回填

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
- **THEN** 自动审批与思考 SHALL 保留明确类别、已观察正文、原始状态与诊断详情，但 SHALL NOT 仅凭 incomplete 添加异常或当前阻塞标记；非当前思考与审批 SHALL 使用静态、中性的类别标题，SHALL NOT 冒称仍在执行或已经成功
- **AND** 错误复制 SHALL 在展开详情中保留实际诊断；当前工作阻塞 SHALL 复用既有权威错误、交互、队列暂停及执行 blocker 提示，而非由 Part 状态另行推断
- **AND** 读取、命令、修改、搜索、图片及普通 MCP SHALL 保留既有动作展示；未知工具 SHALL 保留通用工具展示，不因名称含 thinking、review 或 Guardian Review 而改变类别

#### Scenario: 已结束的内部提示不堆积为历史条目
- **WHEN** Provider 投影退休临时内部提示，且非当前 Reasoning 没有非空公开正文、输入输出或结构化诊断材料
- **THEN** 该投影 SHALL 隐藏无材料的 Reasoning 占位，包括仅被历史回放标为 incomplete 的占位；成功审批的独立展示由 Codex 投影决定，`kind=think` 与普通工具及其失败 SHALL 保持真实动作和详情
- **AND** 有正文或诊断材料的 Reasoning SHALL 在展开明细以静态思考记录保留；有结果的 `kind=think` 工具 SHALL 保留自身真实标题、身份和详情；incomplete SHALL NOT 单独成为创建空条目、默认展开诊断或优先选作封面的依据
- **AND** 无可见活动的分组及过程折叠 SHALL 不产生空壳；尚存活动组 SHALL 从原 Part ID 保持分组身份和展开选择

### Requirement: 活动类别按精确原生身份保存与恢复

本 Requirement 中普通正文与展示字段的保留范围 SHALL 遵守 Agent 正文所有权：实时与 Agent 实际重放可见，SHALL NOT 由 Core 保存完整正文。Core SHALL 仅保存来源锚点、必要治理事实及尚未结清的输入；明确结清后清理队列正文，已知同身份重试以原指纹校验。

类别 SHALL 在实时投影与 Agent 实际重放该字段时保留，不要求本地持久化。

#### Scenario: 展示类别沿所属数据库版本链维护
- **WHEN** 保留 reasoningSummary 类别涉及新增持久结构或 payload 语义变化
- **THEN** 变更 SHALL 复用 storage-compatibility 的所属数据库唯一相邻版本链、精确来源、停写、备份、原子提交及回读恢复，SHALL NOT 新设 Session 正常打开格式版本
- **AND** 来源无类别事实时目标 SHALL 保持无类别事实，既有业务 payload、身份和治理事实 SHALL 保留；只有来源、目标和转换语义均一致的已登记步骤才 SHALL 作为等价步骤复用
- **AND** 目标分支已登记的历史版本及其业务转换 SHALL 保留；类别结构缺失时 SHALL 从所属数据库当前版本新增唯一相邻步骤，不覆盖已有版本、重编号存量数据或将分支内同编号格式视为同一来源

#### Scenario: 临时提示跨正文历史与恢复保持一致
- **WHEN** 旧 Reasoning 仍为 running 但后续 Provider 正文、工具或计划已经到达，或同一 Transcript 重新加载
- **THEN** UI SHALL 仅由当前 Turn 和最新 Provider Part 决定临时提示，历史摘要 SHALL 不扫光；ActionExecution SHALL NOT 冒充 Provider 活动
- **AND** 投影 SHALL 保持原始 Part 的状态、正文、输入输出和顺序不变；失败后恢复 running 的最新内部活动 SHALL 恢复临时提示

#### Scenario: 历史类别只读恢复且不制造正文
- **WHEN** Agent 历史返回正文及可证明的原生身份，或 Provider 无法读取原历史
- **THEN** 有唯一精确类别记录时 Host SHALL 恢复原 Part ID 和类别，不写入类别、不接纳 Turn、不执行工具或发送 Prompt
- **AND** 多候选或重复映射 SHALL 明确报告历史不可用并保留原身份和治理事实；缺少依据 SHALL 保持未知，SHALL NOT 按位置或标题猜测
- **AND** 历史不可用时类别记录 SHALL NOT 被用来重建正文、读取备份正文或新建替代 Provider Session

#### Scenario: 类别写入失败不发布持久成功
- **WHEN** 当前已派发 Turn 的所属写入者保存已观察类别或关联原生身份时发生持久失败
- **THEN** 该次写入 SHALL 在既有原子边界全部提交或全部失败，保留主错误并沿现有通路传播，SHALL NOT 声称类别已经持久恢复
- **AND** 原写入者重试或重启后 SHALL 按真实已提交状态恢复，不生成重复类别或改写治理结果

### Requirement: Provider activity retains its observed identity through the shared Turn

本 Requirement 中普通正文与展示字段的保留范围 SHALL 遵守 Agent 正文所有权：实时与 Agent 实际重放可见，SHALL NOT 由 Core 保存完整正文。Core SHALL 仅保存来源锚点、必要治理事实及尚未结清的输入；明确结清后清理队列正文，已知同身份重试以原指纹校验。

Host SHALL retain each received ACP tool call's stable Part identity, protocol `kind` when supplied, actual tool identity, display title, status, input, output, and parent relationship when supplied by the existing `session/update` stream. A display title SHALL NOT replace the actual tool name or determine the tool category. Missing or unknown fields SHALL remain unknown; Host SHALL NOT infer a tool, thought, parent, success, or product lifecycle fact from prose or a title. Updates to the same Part SHALL retain earlier known fields when omitted and preserve observed terminal failures and diagnostics in the current process and in Agent-provided history; ordinary tool bodies SHALL NOT enter Core storage.

#### Scenario: ACP title differs from actual tool identity

- **WHEN** a Provider sends a tool update whose display title differs from its tool name and whose `kind` identifies a standard action such as read, edit, execute, search, or think
- **THEN** the corresponding Part SHALL retain the actual tool identity, separate display title, category, and original status
- **AND** an ordinary tool SHALL NOT become thinking merely because another Provider uses the same title or a later thought arrives

#### Scenario: Tool update settles after a thought or parent update

- **WHEN** a real tool and a thought or parent activity receive interleaved updates, including failure, interruption, or terminal settlement
- **THEN** each Part SHALL retain its own stable identity, parent reference when provided, latest observed status, and available details
- **AND** history replay SHALL preserve tool and failure fields actually supplied by the Agent, without treating thought retirement as tool removal or filling missing fields from local storage

#### Scenario: Existing Session data requires an explicit offline copy upgrade

- **WHEN** a Project has a recognized older durable governance schema or format-ledger contract
- **THEN** normal runtime opening SHALL reject that version without silently migrating or falling back to another store
- **AND** the unified explicit Project collection maintenance operation MAY convert a backed-up source into the current format using an exact source identity, stopped-writer lease, ordered plan and recoverable publication, while preserving the source backup and independently retained governance facts
- **AND** historical missing tool data SHALL stay unknown; wrong ownership, active writers, unsafe SQLite paths or a changed source SHALL reject publication without replacing the active collection; committed WAL content SHALL be preserved in the consistent backup

#### Scenario: 原生失败与缺少终态分别保留
- **WHEN** Provider 明确报告工具 failed，或连接中断导致另一个工具没有可证明的终态
- **THEN** 同一工具在实时与 Provider 实际重放后 SHALL 保留明确失败与未完成的区别、原身份及诊断，SHALL NOT 将两者不可逆地合并为同一事实
- **AND** UI 的简化图标与文字 SHALL 不改写原始状态；一次工具失败 SHALL 不自动结算 Core Turn，也不删除后续真实执行

### Requirement: Provider context compaction retains an explicit conversation boundary

Host SHALL recognize supported structured compaction metadata only at its owning Provider boundary, normalize it as `activityKind=contextCompaction` on the existing tool Part, and retain its ID and observed status in the live projection and in history actually replayed by the Agent; SDable SHALL NOT persist compaction body checkpoints. Installed Codex and Claude ACP metadata version 1 is supported. A title, ordinary `kind=think`, unsupported metadata version, or another Provider’s unverified private metadata SHALL NOT establish compaction. Omitted metadata SHALL preserve an already known category. This display category SHALL NOT trigger compaction or alter Turn, permission, Project or Change authority.

#### Scenario: Structured compaction starts and settles on the same Part
- **WHEN** supported Codex or Claude ACP sends `tool_call` or `tool_call_update` with `_meta.contextCompaction.version=1`
- **THEN** Host SHALL retain one compaction Part under the reported toolCallId and the actual running, complete or incomplete status
- **AND** an update without metadata SHALL retain its known category; a completed-only or history-replay update SHALL establish the same category without manufacturing a prior running event

#### Scenario: Missing terminal event does not invent success
- **WHEN** a recognized compaction remains `in_progress` when its ACP prompt ends normally
- **THEN** Host SHALL settle that Part as incomplete while retaining its ID, category, and diagnostics; an ordinary running tool SHALL retain its existing Turn settlement behavior

#### Scenario: Compaction is a visible localized boundary
- **WHEN** a recognized compaction appears in live output or Agent-provided history between messages, reasoning or tools
- **THEN** Assistant SHALL display one compact compression icon and localized activity title: a current running activity uses 正在压缩上下文 / Compacting context, an observed completed activity uses 上下文已压缩 / Context compacted, and an incomplete or non-current unterminated activity uses the neutral 上下文压缩 / Context compaction
- **AND** incomplete SHALL NOT alone produce a failure or blocking badge, imply successful compaction, or classify the containing Assistant message as failed
- **AND** the boundary SHALL remain separate from neighboring tool groups and the final-answer process fold in observed order; after reload this applies only when the Agent actually replays the identifying fields
- **AND** source metadata without an automatic/manual distinction SHALL NOT be rendered as automatic; running feedback SHALL follow the existing current-Part rule, with static terminal and reduced-motion presentation

#### Scenario: Interrupted compaction and diagnostics survive recovery
- **WHEN** compaction fails, its running Turn is interrupted, or restart settles unfinished work
- **THEN** the existing Part SHALL retain the compaction category, incomplete status and available diagnostic content in accessible details, without an incomplete or generic failure label derived only from the Part status
- **AND** an actual current Turn failure, pending interaction, paused nonempty queue or execution blocker SHALL remain independently visible through its existing authority-backed surface
- **AND** live and successfully replayed history SHALL preserve the observed semantics; missing Agent history SHALL be reported as unavailable; a later independent Turn SHALL NOT animate the previous compaction or infer its completion

#### Scenario: Unknown and historical activity remains truthful
- **WHEN** the extension is missing, malformed, an unsupported version, or supplied by a Provider without verified support
- **THEN** the ordinary tool facts SHALL remain available without being promoted to compaction or discarding diagnostics
- **AND** an old title such as Compact conversation SHALL NOT be retroactively classified

#### Scenario: Session payload expansion uses explicit versioned maintenance
- **WHEN** the in-memory Provider projection gains another display-only activity enum value
- **THEN** the display-only expansion SHALL NOT require a Session storage upgrade; any independent change to durable governance data SHALL use the registered versioned maintenance flow
- **AND** normal runtime SHALL reject older or future versions according to storage-compatibility; only the existing stopped-writer, backed-up Project collection maintenance flow MAY publish the conversion

### Requirement: Reasoning channels require observed protocol facts

The common projection SHALL create a visible Reasoning Part only when ACP supplies a structured reasoning fact such as `agent_thought_chunk`. It SHALL NOT infer reasoning from prose, title, language, model name, endpoint or Connector version. 已验证公开推理摘要遵循 render-reasoning-summary-as-activity 的原位活动标题及共享活动折叠规则；raw 或未知类别继续使用既有活动和详情折叠。

#### Scenario: Structured reasoning is normalized once

- **WHEN** any ACP Provider sends nonempty `agent_thought_chunk` updates followed by completion, failure or interruption
- **THEN** the Host SHALL retain one Reasoning Part identity with the observed status and visible text
- **AND** the common projection SHALL use the same activity rules for the verified reasoning channel and its readable content for that Provider as for every other Provider

#### Scenario: Unsupported reasoning shape remains ordinary prose

- **WHEN** an endpoint returns reasoning-like text as ordinary `agent_message_chunk`, or supplies only a signature without visible reasoning content
- **THEN** the common projection SHALL treat the ordinary text as assistant prose and SHALL NOT create a Reasoning row or fabricate a title from text
- **AND** no empty visible Reasoning row SHALL be created for the signature-only case

#### Scenario: 同一原生 item 的 summary 与 raw 分别保留
- **WHEN** 一个原生 reasoning item 同时提供非空 summary 与 raw，无论来自流式、完成事件或历史回放
- **THEN** Host SHALL 保留两个独立 Reasoning Part，保留同一原生 item 身份，各自正文、类别和状态 SHALL 不相互混入或覆盖
- **AND** 每个通道的后续更新 SHALL 接续其稳定 Part，公开摘要 SHALL 独立可见，raw SHALL 保持折叠详情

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

Its visible text SHALL stay in the auxiliary activity and SHALL NOT enter assistant answer text or copied answer content. Empty or signature-only Reasoning SHALL NOT create a visible historical row.

Adjacent raw or unknown Reasoning and tool-call Parts SHALL enter one expandable activity group in observed order. A group containing tool calls SHALL use the observed tool action as its cover; a reasoning-only group SHALL use the static category title. The rules SHALL apply equally live, after history replay, after failure or interruption, and across every Provider that supplies the same structured facts. Grouping and titles SHALL NOT alter Part identity, status, content, governance authority or Turn lifecycle.

#### Scenario: 公开摘要按普通输出铺开

- **WHEN** a Codex or other verified Provider supplies a nonempty `summary` reasoning channel
- **THEN** the common projection SHALL render it as visible assistant output in observed order, default expanded, using the shared Markdown renderer and a muted italic style
- **AND** it SHALL NOT display the static “思考记录 / Reasoning record” activity title, join an adjacent tool activity group, or become that group's cover
- **AND** its text SHALL remain outside assistant answer text and copied answer content

#### Scenario: Adjacent tools use the common reasoning group

- **WHEN** a raw or unknown Reasoning Part is adjacent to one or more tool-call Parts in the same assistant message
- **THEN** they SHALL enter one expandable group in observed order with stable identities
- **AND** a group containing tool calls SHALL use the actual tool action as its cover; a reasoning-only group SHALL use the static category title
- **AND** tool arguments, results, failure diagnostics and Reasoning text SHALL remain unchanged

#### Scenario: Chat activities share compact vertical spacing

- **WHEN** Human reads adjacent activity blocks in a chat message or its expanded process, including single tools, MCP calls, grouped activity, approval reviews, context compaction or public Reasoning
- **THEN** top-level activity blocks SHALL share the same compact vertical spacing regardless of grouping, tool name, Provider or activity kind
- **AND** a recognized automatic approval review SHALL join adjacent activities in observed order unless its structured native review status is `denied`, in which case it SHALL occupy its own row. Live verdict updates and replay of the same facts SHALL produce the same grouping and preserve access to the observed status and details.
- **AND** public Reasoning SHALL use the shared disclosure only when body content is available
- **AND** unavailable or private content SHALL NOT be inferred; diagnostics remain available through the existing detail controls

### Requirement: Reasoning replay retains exact Part and channel identity

通道事实 SHALL 在实时投影保留；Agent 历史重放同一事实，或既有持久类别可按精确原生身份唯一恢复时，历史、分页与重启 SHALL 保留同一类别和 Part ID。既无重放 channel 又无持久类别依据时 SHALL 保持未知，SHALL NOT 从正文猜测回填。正文所有权及类别只读恢复 SHALL 遵循「活动类别按精确原生身份保存与恢复」。

#### Scenario: Reasoning disclosure survives history and interruption

- **WHEN** a Turn with Reasoning is viewed live, reloaded from Agent history, expanded or collapsed, and then settled as completed, failed, interrupted or unknown
- **THEN** the same Part identities, order, status, category title, disclosure choice where supported, and visible text SHALL be restored
- **AND** incomplete SHALL NOT alone become failure, blocking or success

#### Scenario: 类别晚到与空文本更新保持阅读身份
- **WHEN** 未知类别的 Reasoning 已有正文，随后收到可唯一关联的 summary/raw 类别，包括不带新增文本的更新
- **THEN** Host SHALL 在原 Part ID 上补充类别并同步实时视图、终态缓存及历史分页缓存，SHALL NOT 复制正文或重新创建阅读条目
- **AND** 后续省略 channel 且只有一个候选 Part 时 SHALL 接续该 Part 并保留类别

#### Scenario: 分节与完成重放不重复正文
- **WHEN** Provider 发送分节通知、多个文本 delta、重复完整内容的完成事件，随后重读该原生 item
- **THEN** 流式展示 SHALL 按已接收的正文增量顺序保留每个通道的可见文本，显式分节形成段落；完成重复的已观察前缀 SHALL 不重复追加，尚未观察且可证明归属的对应内容 SHALL 不遗漏，SHALL NOT 以完成后的分节组织重排或覆盖已发布正文
- **AND** 原生历史 SHALL 按其实际保存的正文与块顺序回放同一通道；未保存直播增量交错时 SHALL NOT 倒造该交错，也 SHALL NOT 为使直播与历史字节同形而改写已观察内容
- **AND** 仅分节或签名而没有非空正文 SHALL 不创建可见空行；实时与完整回放 SHALL 使用同一通道解释

#### Scenario: 原生 item 完成保留已拆分通道
- **WHEN** 已验证的 Provider 为同一原生 reasoning item 提供适用于整个 item 的完成事实，且该 item 已形成 summary/raw Part
- **THEN** Host SHALL 将该完成事实应用到其精确关联的已有通道 Part，保留各自 Part ID、类别与正文，不创建第三个未知类别 Part 或再次追加正文
- **AND** 完成通知不带新增文本时 SHALL 仍到达实时与终态投影；适用范围无法证明时 SHALL NOT 根据未经验证的本地 ID 形状、最近位置或 Turn 结算猜测完成
