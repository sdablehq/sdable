## MODIFIED Requirements

### Requirement: 活动摘要投影实际工具动作并保留真实阻塞

系统 SHALL 让活动摘要投影已观察的 Provider 材料，并将当前工作阻塞与过程活动事实分开呈现。公开 reasoning summary SHALL 按 `agent-activity-presentation` 的「Structured reasoning follows its observed channel in the timeline」参与相邻普通活动分组，当前运行摘要的原位提示作为该组的活动状态，结束后工具封面由实际工具动作决定；普通工具活动组 SHALL 使用已观察的工具动作作为封面，raw Reasoning MAY 按同一 Requirement 参与该组。Provider 专有分组与 Custom 标准 ACP 呈现遵循 `agent-activity-presentation` 的「Agent conversation presentation projects Provider facts without replacing Sdable authority」Requirement。

#### Scenario: 活动摘要优先展示当前状态、异常与已观察工具动作
- **WHEN** 一个 Provider 活动组包含 raw Reasoning、普通 Tool 与不同的 Part 状态
- **THEN** 封面 SHALL 使用该活动组已观察的最新工具动作；已结束的公开 reasoning summary SHALL 不进入该组封面；仅凭 incomplete SHALL NOT 添加异常标记或优先展示旧失败；选择封面 SHALL NOT 删除实际工具详情或重写原状态
- **AND** 工具动作分类 SHALL 使用保留的 kind 或明确工具身份，不从思考文本、title 或命令字符串推断文件已修改；MCP 集成身份仅由结构化身份确认，未知身份仍展示通用工具
- **AND** 展开明细 SHALL 保留真实工具、raw 思考内容及其原始状态；公开 reasoning summary 正文按共享活动和整轮过程规则收起；临时思考提示 MAY 不使用运行或完成状态点，但 SHALL NOT 删除内容或失败
- **AND** 展开的工具活动组 SHALL 在摘要下方以左侧细线和缩进标明明细范围。工具标题行使用对应活动图标和副消息文字色，长标题在可用宽度内单行省略，完整工具详情仍可展开阅读。

#### Scenario: 当前阻塞独立于过程活动状态
- **WHEN** 当前 Session 的工作因最新关联 Turn 失败、已中断或结果未知、待处理 Human 交互、带未决消息的暂停队列或精确关联执行 blocker 而停住
- **THEN** 界面 SHALL 复用已有 Turn 终态、错误、交互、队列与执行表面明确展示原因及适用的下一步；已中断提示 SHALL 仅投影当前 Session 最新的持久 Turn，并在新 Turn 开始后撤下；单项活动、合成活动组及 Assistant 消息 SHALL NOT 仅凭 Part incomplete 被归类为当前阻塞
- **AND** 历史读取不可用、活动过程收起或非阻塞活动无标记 SHALL NOT 改变实际阻塞的操作状态及适用恢复动作的可达性；轮次错误提示的适用条件、关闭选择及关闭后的呈现 SHALL 遵循「当前轮次错误在对话中就地呈现且可关闭」；公开摘要展示和过程开合 SHALL NOT 改变这些条件或选择，不新增阻塞生命周期或从 Agent 文本推断需要 Human 的事实

#### Scenario: 过程失败及后续执行不重写历史
- **WHEN** 某次工具调用失败后 Agent 仍继续处理、后续调用成功，或重新读取缺少活动终态的历史
- **THEN** 普通活动 SHALL 不追加未完成、失败或阻塞标签，实际输入、结果、原始状态及诊断复制 SHALL 在详情保留
- **AND** 正在运行的活动 SHALL 继续依据当前 Part 投影，历史 incomplete SHALL NOT 压制当前运行提示；后续输出 SHALL NOT 把旧失败改为成功或声明已恢复
- **AND** 新 Turn 与当前 Session 的既有身份和状态 SHALL 决定当前反馈，旧活动或旧 Turn 的异常 SHALL NOT 单独建立当前阻塞

### Requirement: 聊天用时与完成时刻按所属轮次呈现

聊天执行用时与完成时刻 SHALL 消费精确关联的 Provider 原生时间事实。

可与起始输入或输出精确关联的持久 Core Turn SHALL 在原生时间缺失时按同轮有效接纳及结算事实显示整轮时间；Core 时间 SHALL NOT 用于推断单个 Provider 原生轮次的时间。运行中的 Turn 状态与累计用时 SHALL 并列呈现在同一常驻时间 block：累计用时固定在左侧，运行状态位于右侧；状态 SHALL NOT 替换、隐藏或移动用时，用时 SHALL NOT 替换、隐藏或移动状态。时间 block 所属输出区域出现过程块时 SHALL 复用为该区域的过程折叠标题；Steering 或已验证治理边界导致其他展示区域拥有过程控制时 SHALL NOT 复制该轮原生用时。

在拥有原生时间展示资格的输出区域，过程控制 SHALL 复用既有顶端时间 block，SHALL NOT 复制、移动或移除它；其他因既有 Steering 或治理边界隔离的区域可使用既有过程控制但 SHALL NOT 再显示同轮用时。

#### Scenario: 运行用时固定在输出顶端
- **WHEN** 当前 Session 正在执行 Turn 且已取得精确关联的 Provider 原生开始时间
- **THEN** Assistant 输出 SHALL 持续展示唯一一处累计用时：一个常驻时间 block 位于输出顶端、分隔线上方并左对齐；没有统一过程块时它是静态时间行，出现统一过程块后同一 block 成为过程折叠标题；该 block SHALL NOT 被移除、复制或移动到另一行；首条输出前 SHALL 在待输出位置展示
- **AND** 该累计用时 SHALL 固定在 block 左侧；运行状态 SHALL 位于其右侧；状态出现、更新或撤下 SHALL NOT 移动、隐藏或替换左侧累计用时
- **AND** 在运行状态尚未因正文或终态撤下前，该累计用时 SHALL 与同一 Turn 的稳定运行状态并列展示；状态 SHALL NOT 替换或隐藏用时，用时 SHALL NOT 替换或隐藏状态
- **AND** 正文或终态到达后，当前运行状态 SHALL 立即撤下。后续新公开摘要按原位活动状态规则展示。累计用时 SHALL 保留在同一 block，取得原生终态耗时时显示原生完整用时，SHALL NOT 因为状态撤下而移动或消失
- **AND** 用时 SHALL 按整秒显示，60 秒前为 `59s`，60 秒起为 `1m 0s`，3600 秒起为 `1h 0m 0s`；切换 Turn 或 Session SHALL NOT 沿用旧计时

#### Scenario: 终态完成时刻持续可读
- **WHEN** 关联 Turn 已进入 Core terminal，且 Provider 原生完成时间可用
- **THEN** 对应 Assistant 消息 SHALL 在底部复制按钮旁直接展示 Provider 原生完成时间的本地完成时刻：本地日期为今天时显示 `HH:mm`，昨天及更早显示本地化的月日及 `HH:mm`，均不显示秒和年份，不依赖 hover；刷新、历史分页和新 Turn 开始后仍可见
- **AND** 顶端常驻时间 block SHALL 保留并冻结为 Provider 明确报告的完整耗时；仅在未报告耗时且提供同轮有效起止时间时按该原生时间计算，SHALL NOT 在终态移除或改用另一处重复时长
- **AND** failed、interrupted 和 unknown 终态在具有可验证原生结束时间时 SHALL 同样保留该时刻；缺少或无效时间的历史记录 SHALL NOT 猜测或显示伪造时刻

#### Scenario: 历史逐轮时间不形成底部孤立计时
- **WHEN** Human 重载、补页或重新挂载包含多个可验证原生 Turn 的对话窗口
- **THEN** 每轮已加载输出 SHALL 在其首个输出区域上方展示唯一的原生用时及与正文之间的分隔线，SHALL NOT 只保留最后一轮或统一追加到聊天末尾
- **AND** 分段与折叠 SHALL 不复制同轮时间；原生时间或身份缺失时 SHALL 不补造原生数值，也不产生无所属输出的终态计时

#### Scenario: 原生时间缺失与运行估算
- **WHEN** Provider 未提供某轮时间、只提供耗时，或运行中只提供开始时间
- **THEN** 界面 SHALL 仅展示可证明的字段；没有开始时间时 SHALL 不伪造动态计时，没有完成时间时 SHALL 不由本机接收时刻补造完成时刻
- **AND** 有原生开始时间时运行中的累计值 SHALL 仅是展示估算；取得明确原生耗时后 SHALL 以该结果结算，SHALL NOT 从 API 单独耗时或各工具耗时相加冒充整轮耗时

#### Scenario: 过程折叠后流式输出只有一处用时

- **WHEN** final-answer output begins and creates the common process block while its Turn is still running
- **THEN** the single top elapsed-time block SHALL remain and, when its owning region has a process projection, become that region's process control title without rendering a second elapsed-time block
- **AND** expansion, collapse and later final-answer text SHALL preserve this rule; after Turn settlement the block SHALL use the persistent duration when valid
- **AND** a Turn with no explicit final answer or expandable process SHALL retain its own top time block

#### Scenario: 过程折叠标题展示关联 Turn 用时

- **WHEN** 拥有原生时间展示资格的区域 displays the common process projection
- **THEN** its title SHALL reuse the same permanent time block: elapsed time on the left, running status on the right when present, disclosure arrow at the end, and a divider below the full block
- **AND** time SHALL use the existing whole-second format and the associated Turn's running or valid persisted duration; missing valid time SHALL display an unknown-duration label without guessing
- **AND** the title SHALL NOT render a second time block, duplicate the time or move it when status changes

#### Scenario: 摘要先到仍保持顶端唯一时间
- **WHEN** 本轮公开摘要先于可收起过程项到达，随后非空 finalAnswer 建立过程折叠，或 Human 开合该过程
- **THEN** 唯一时间 block SHALL 始终在该原生轮次首个输出区域顶端；该区域存在过程控制时复用该 block，SHALL NOT 移到摘要下方；其他展示区域的过程控制 SHALL NOT 新增第二处同轮时间
- **AND** 有有效原生用时时 SHALL 使用该事实；缺少或无效时 SHALL 采用共享时间栏的同轮 Core 整轮用时；无有效 Core 用时时 SHALL 使用既有未知用时文案

#### Scenario: 共享时间栏按 Turn 身份定位

- **WHEN** 聊天投影可核对同一持久 Core Turn 的起始输入或 Assistant 输出
- **THEN** 用时和运行状态 SHALL 依据该 Turn 与精确关联的 Provider 事实；起始输入已加载时，共享时间栏 SHALL 在该输入后定位，不按消息类型或来源决定资格
- **AND** 起始输入的类型和来源 SHALL 只决定该条气泡的呈现；气泡与时间栏之间及时间栏与输出之间 SHALL 使用统一的 Turn 布局间距
- **AND** 起始输入不在当前历史窗口时，时间栏 SHALL 在同轮输出顶端显示；当前轮仍在等待输出时 SHALL 使用既有待输出位置
- **AND** Steering 及交互回执 SHALL NOT 成为新时间栏的起点；同轮有效原生时间优先，缺失时使用有效 Core 接纳及结算事实；没有可核对的 Turn 时间 SHALL 不补造数值
- **AND** 流式输出、状态撤下及重新加载相同事实 SHALL 不复制时间栏；Core 结算时刻仅在同轮有输出、已结算且缺少有效原生完成时刻时显示一次

### Requirement: 过程说明按消息阶段折叠并保留展开选择

Only a nonempty `finalAnswer` SHALL establish the final-answer transition. Before it, the common projection SHALL keep commentary, ordinary Tool activity, and raw Reasoning visible and streaming. On the first nonempty finalAnswer in a provable presentation region, prior commentary, ordinary Tool activity and raw Reasoning in that same region SHALL enter one default-collapsed process projection in original order. 既有 Steering 及明确隔离的治理边界 SHALL 保持独立；一个区域的 finalAnswer SHALL NOT 将另一独立区域的过程收起或重新合并到其前方。普通只读附加内容仅改变展示分段时 SHALL 保留原区域归属与展开选择。 首个非空 finalAnswer 前的可见公开摘要 SHALL 随所在活动组参与同一区域的过程折叠。 Unknown content, invalid or incomplete text, Plan, ActionExecution, human interactions, Definition Review and governed results SHALL remain outside the block. If the Turn fails, stops or has an unknown outcome and the projection contains a finalAnswer, the successful process fold SHALL NOT be presented; the full observed process SHALL remain recoverable. Failure diagnostics SHALL follow the applicable turn-error and operation contracts, including the existing dismissal choice; process disclosure SHALL NOT change their applicability or the availability of applicable recovery actions.

#### Scenario: 最终答复开始时整轮过程统一收起

- **WHEN** the Assistant message first contains a nonempty `finalAnswer` text Part, including while that Part is still streaming
- **THEN** the UI SHALL place prior explicitly marked `commentary`, ordinary Tool activity and raw Reasoning in the same provable presentation region into one default-collapsed process projection
- **AND** 公开摘要正文 SHALL 随所属活动组进入同一区域的过程控制，按原位顺序恢复
- **AND** 同一区域内应收起的过程项 SHALL 在原位置受同一个过程展开选择控制；交错的过程项 SHALL NOT 搬移为改变观察顺序的连续容器，也 SHALL NOT 跨 Steering 或既有隔离边界聚合。拥有原生用时的顶端 block SHALL 复用为所属区域的控制标题，其他区域 SHALL 不复制同轮用时；未知及治理内容 SHALL 保持可见，最终答复继续流式输出
- **AND** before the first final-answer segment, process content SHALL remain expanded; an empty phase marker or absent final answer SHALL not collapse, infer Turn completion or expose copy early

#### Scenario: 公开摘要不随过程块收起

- **WHEN** the first nonempty finalAnswer arrives and prior process content forms the default-collapsed process block
- **THEN** 公开摘要正文 SHALL 随所属活动组受同一区域的折叠控制，仅标题不产生独立行
- **AND** 过程开合、后续流式追加和失败恢复 SHALL NOT 复制、移动或丢失摘要正文；展开后所有已观察材料 SHALL 恢复原相对顺序，raw 详情保持自身既有展开规则
- **AND** 过程开合 SHALL NOT 改变轮次错误提示的适用条件、既有关闭选择或对应操作恢复动作的可用性；错误提示的呈现 SHALL 继续遵循其所属合约

#### Scenario: 最终答复中断后恢复完整过程

- **WHEN** a Turn that has begun `finalAnswer` settles as failed, stopped or unknown, or its Assistant message is marked interrupted
- **THEN** the UI SHALL NOT use the successful conclusion process fold and SHALL show the full observed commentary, Tool activity, raw Reasoning and public reasoning body through their existing activity disclosures
- **AND** failure diagnostics SHALL continue to follow their owning contracts and existing dismissal choice; restoring the process SHALL NOT redisplay a dismissed turn-error card or suppress diagnostics and recovery actions that remain applicable
- **AND** partially arrived Definition Review MAY remain readable as incomplete material but SHALL NOT become confirmable; refresh and pagination SHALL produce the same result from actually replayed facts

#### Scenario: 过程展开选择在结论流式更新期间保持

- **WHEN** Human expands or collapses the process block and the same final answer later appends text, adds Parts or the Turn settles
- **THEN** the UI SHALL preserve the disclosure choice for the same provable region without creating a duplicate local process projection; content after the final answer SHALL remain outside
- **AND** 普通分段变化 SHALL 不重置原选择；Steering 或明确隔离边界后的区域 SHALL 保持其既有独立选择，不继承另一独立区域的最终答复折叠
- **AND** 同一打开视图的 refresh 或 history pagination SHALL 保留相同可验证区域的已有选择；重新打开或重启仅在重放相同 normalized phase 和边界时推导同一默认展示，不要求持久化阅读偏好；a new Turn SHALL NOT mix or change an earlier block

#### Scenario: 未知阶段和异常内容不被隐藏

- **WHEN** a phase is missing, invalid, conflicting for the same message, or absent from historical replay
- **THEN** unknown content SHALL remain visible and the UI SHALL NOT infer a final answer from text position, Turn outcome, model or Provider name
- **AND** malformed or conflicting known phases SHALL produce an explicit protocol diagnostic and fail the current Turn closed

#### Scenario: 治理内容始终独立可见

- **WHEN** the process projection contains a Definition Review marker, or the timeline contains a Human approval interaction, ActionExecution or Plan node
- **THEN** those items and diagnostics SHALL NOT be hidden by the process block
- **AND** MCP calls not associated with a Plan SHALL participate in ordinary activity according to their observed facts; historical incomplete states SHALL NOT alone suppress process folding or erase expandable failures
- **AND** Plan-contained non-running tools SHALL use neutral activity detail without treating incomplete as a current blocker; real interactions and execution blockers SHALL remain independently visible
- **AND** incomplete text and content after the final answer SHALL remain visible
- **AND** 治理材料的聊天原位展示 SHALL 继续要求已验证的 Part 归属；没有归属时 SHALL 仅从固定领域入口或既有独立历史入口读取，SHALL NOT 为保证可达而在摘要旁、Turn 末尾或消息底部补造锚点；后续恢复归属时只在原位呈现一次

#### Scenario: 摘要追加与过程折叠遵守 Steering 边界
- **WHEN** 同一 Turn 的公开摘要 Part 已发布前缀 A，成功 Steering S 固定该输出边界，随后同一 Part 追加 B，或其前后继续出现工具、raw、commentary 与 finalAnswer
- **THEN** 界面 SHALL 保持 A、S、B 的顺序及各段可读正文。仅从 Part 原始开始位置拆分标题，续段 SHALL NOT 把正文开头的新格式当成原始标题。A 与 B SHALL 以协议实际收到的正文增量顺序确定，后来的分节组织 SHALL NOT 重排已经发布的 A；类别晚到、无文本完成通知、过程开合及 Turn 结算 SHALL NOT 扩大 S 之前的已发布前缀或隐藏 S
- **AND** 原区域内摘要与过程交错 SHALL 保持原位；Steering 后的独立区域 SHALL 按其自身已验证 phase 决定折叠，不将新输出并回 S 之前
- **AND** 已有工具的状态和结果在原条目更新，展示分段不新增 Turn、不改变终态资格、不重复同轮计时与复制入口
- **AND** 历史、分页和重启 SHALL 仅在有可验证边界时恢复该顺序；缺少依据时保留读取状态和诊断，不从摘要正文、时间或类别推断 Steering 位置
