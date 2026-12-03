## MODIFIED Requirements

### Requirement: 活动摘要投影实际工具动作并保留真实阻塞

系统 SHALL 让活动摘要投影已观察的 Provider 材料，并将当前工作阻塞与过程活动事实分开呈现；已验证公开推理摘要遵循 render-reasoning-summary-as-activity 的原位活动标题及共享活动折叠规则；工具活动组 SHALL 使用实际工具动作作为封面，展开明细 SHALL 保留各工具事实。Provider 专有分组与 Custom 标准 ACP 呈现遵循 agent-activity-presentation 的「Agent conversation presentation projects Provider facts without replacing Sdable authority」Requirement。

#### Scenario: 活动摘要优先展示当前状态、异常与已观察工具动作
- **WHEN** 一个 Provider 活动组包含 Reasoning、普通 Tool 与不同的 Part 状态
- **THEN** 封面 SHALL 使用已观察的工具动作，仅凭 incomplete SHALL NOT 添加异常标记或优先展示旧失败；选择封面 SHALL NOT 删除实际工具详情或重写原状态
- **AND** 工具动作分类 SHALL 使用保留的 kind 或明确工具身份，不从思考文本、title 或命令字符串推断文件已修改；MCP 集成身份仅由结构化身份确认，未知身份仍展示通用工具
- **AND** 展开明细 SHALL 保留真实工具、raw 思考内容及其原始状态；公开摘要使用原位活动状态及共享详情；临时思考提示 MAY 不使用运行或完成状态点，但 SHALL NOT 删除内容或失败

#### Scenario: 当前阻塞独立于过程活动状态
- **WHEN** 当前 Session 的工作因最新关联 Turn 失败、已中断或结果未知、待处理 Human 交互、带未决消息的暂停队列或精确关联执行 blocker 而停住
- **THEN** 界面 SHALL 复用已有 Turn 终态、错误、交互、队列与执行表面明确展示原因及适用的下一步；已中断提示 SHALL 仅投影当前 Session 最新的持久 Turn，并在新 Turn 开始后撤下；单项活动、合成活动组及 Assistant 消息 SHALL NOT 仅凭 Part incomplete 被归类为当前阻塞
- **AND** 阻塞原因及适用的下一步 SHALL 在历史读取不可用、活动过程收起或非阻塞活动无标记时仍可达；Human 关闭轮次错误卡后，实际阻塞的操作状态及恢复入口 SHALL 继续可达；不新增阻塞生命周期或从 Agent 文本推断需要 Human 的事实

#### Scenario: 过程失败及后续执行不重写历史
- **WHEN** 某次工具调用失败后 Agent 仍继续处理、后续调用成功，或重新读取缺少活动终态的历史
- **THEN** 普通活动 SHALL 不追加未完成、失败或阻塞标签，实际输入、结果、原始状态及诊断复制 SHALL 在详情保留
- **AND** 正在运行的活动 SHALL 继续依据当前 Part 投影，历史 incomplete SHALL NOT 压制当前运行提示；后续输出 SHALL NOT 把旧失败改为成功或声明已恢复
- **AND** 新 Turn 与当前 Session 的既有身份和状态 SHALL 决定当前反馈，旧活动或旧 Turn 的异常 SHALL NOT 单独建立当前阻塞

### Requirement: 聊天用时与完成时刻按所属轮次呈现

聊天执行用时与完成时刻 SHALL 优先消费精确关联的 Provider 原生时间事实；原生时间缺失且可核对同一 Core Turn 时 SHALL 使用同一持久 Core Turn 的有效接纳与结算时间。时间 block 和底部操作栏中的时间 SHALL 使用同一套格式，省略品牌前缀。

运行中的 Turn 状态与累计用时 SHALL 并列呈现在同一常驻时间 block：累计用时固定在左侧，运行状态位于右侧；状态 SHALL NOT 替换、隐藏或移动用时，用时 SHALL NOT 替换、隐藏或移动状态。时间 block 出现统一过程块时 SHALL 成为过程折叠标题，SHALL NOT 产生第二处用时。

在拥有原生时间展示资格的输出区域，过程控制 SHALL 复用既有顶端时间 block，SHALL NOT 复制、移动或移除它；其他因既有 Steering 或治理边界隔离的区域可使用既有过程控制但 SHALL NOT 再显示同轮用时。

#### Scenario: 运行用时固定在输出顶端
- **WHEN** 当前 Session 正在执行 Turn 且已取得精确关联的 Provider 原生开始时间
- **THEN** Assistant 输出 SHALL 持续展示唯一一处累计用时：一个常驻时间 block 位于输出顶端、分隔线上方并左对齐；没有统一过程块时它是静态时间行，出现统一过程块后同一 block 成为过程折叠标题；该 block SHALL NOT 被移除、复制或移动到另一行；首条输出前 SHALL 在待输出位置展示；无原生时间归属的通知先到时，首个确切关联的原生时钟 SHALL 仍在该位置填充
- **AND** 该累计用时 SHALL 固定在 block 左侧；运行状态 SHALL 位于其右侧；状态出现、更新或撤下 SHALL NOT 移动、隐藏或替换左侧累计用时
- **AND** 在运行状态尚未因有效输出实际呈现或终态撤下前，该累计用时 SHALL 与同一 Turn 的稳定运行状态并列展示；状态 SHALL NOT 替换或隐藏用时，用时 SHALL NOT 替换或隐藏状态
- **AND** 首条有效输出实际呈现或终态到达后，运行状态 SHALL 立即撤下；累计用时 SHALL 保留在同一 block，取得原生终态耗时时显示原生完整用时，SHALL NOT 因为状态撤下而移动或消失
- **AND** 用时 SHALL 按整秒显示，60 秒前为 `59s`，60 秒起为 `1m 0s`，3600 秒起为 `1h 0m 0s`；切换 Turn 或 Session SHALL NOT 沿用旧计时

#### Scenario: 终态完成时刻持续可读
- **WHEN** 关联 Turn 已进入 Core terminal，且 Provider 原生完成时间可用
- **THEN** 对应 Assistant 消息 SHALL 在底部复制按钮旁直接展示 Provider 原生完成时间的本地完成时刻：本地日期为今天时显示 `HH:mm`，昨天及更早显示本地化的月日及 `HH:mm`，均不显示秒和年份，不依赖 hover；刷新、历史分页和新 Turn 开始后仍可见
- **AND** 顶端常驻时间 block SHALL 保留并冻结为 Provider 明确报告的完整耗时；未报告原生耗时且有同轮有效原生起止时间时按该原生时间计算；可核对同一 Core Turn 且原生用时缺失时按同轮有效 Core 接纳与结算事实显示整轮用时，SHALL NOT 另建重复时长
- **AND** failed、interrupted 和 unknown 终态在具有可验证原生结束时间时 SHALL 同样保留该时刻；缺少或无效时间的历史记录 SHALL NOT 猜测或显示伪造时刻

#### Scenario: 历史逐轮时间不形成底部孤立计时
- **WHEN** Human 重载、补页或重新挂载包含多个可验证原生 Turn 的对话窗口
- **THEN** 每轮已加载输出 SHALL 在其首个输出区域上方展示唯一的原生用时及与正文之间的分隔线，SHALL NOT 只保留最后一轮或统一追加到聊天末尾
- **AND** 分段与折叠 SHALL 不复制同轮时间；原生时间或身份缺失时 SHALL 不补造原生数值，且不产生无所属输出的终态计时

#### Scenario: 原生时间缺失与运行估算
- **WHEN** Provider 未提供某轮时间、只提供耗时，或运行中只提供开始时间
- **THEN** 界面 SHALL 仅展示可证明的字段；运行中 SHALL 优先从本轮有效原生开始时刻累计，缺少时使用同轮有效 Core 接纳时刻；两个起点均不可验证时 SHALL 不伪造动态计时，没有完成时间时 SHALL 不由本机接收时刻补造完成时刻
- **AND** 从原生或 Core 开始时刻累计的运行中用值 SHALL 仅是展示估算；取得明确原生耗时后 SHALL 以该结果结算，SHALL NOT 从 API 单独耗时或各工具耗时相加冒充整轮耗时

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
- **AND** 有有效原生用时时 SHALL 使用该事实；运行中缺少有效原生开始时刻但同轮 Core 接纳时刻有效时 SHALL 从该接纳时刻累计；两个起点均不可用时 SHALL 使用既有未知用时文案，不补造数值

#### Scenario: 原生时间缺失时按接纳与结算展示

- **WHEN** 起始输入或输出可与同一持久 Core Turn 精确关联，Provider 未提供可用的时间事实
- **THEN** 运行中 SHALL 从 Core 接纳时刻显示 Sdable 累计用时，终态 SHALL 从有效接纳和结算时刻计算同一位置的耗时
- **AND** 有效 Core 结算时刻 SHALL 在该轮输出底部显示一次；不得把它作为 Provider 完成时刻或按 Part 重复
- **AND** 无可关联 Core 时间的历史 SHALL 不补造用时或完成时刻

#### Scenario: 共享时间栏按 Turn 身份定位

- **WHEN** 聊天投影可核对同一持久 Core Turn 的起始输入或 Assistant 输出
- **THEN** 用时和运行状态 SHALL 依据该 Turn 与精确关联的 Provider 事实；起始输入已加载时，共享时间栏 SHALL 在该输入后定位，不按消息类型或来源决定资格
- **AND** 起始输入的类型和来源 SHALL 只决定该条气泡的呈现；气泡与时间栏之间及时间栏与输出之间 SHALL 使用统一的 Turn 布局间距
- **AND** 起始输入不在当前历史窗口时，时间栏 SHALL 在同轮输出顶端显示；当前轮仍在等待输出时 SHALL 使用既有待输出位置
- **AND** Steering 及交互回执 SHALL NOT 成为新时间栏的起点；同轮有效原生时间优先，缺失时使用有效 Core 接纳及结算事实；没有可核对的 Turn 时间 SHALL 不补造数值
- **AND** 流式输出、状态撤下及重新加载相同事实 SHALL 不复制时间栏；Core 结算时刻仅在同轮有输出、已结算且缺少有效原生完成时刻时显示一次

#### Scenario: 保留可验证原生时间

- **WHEN** Provider 提供精确关联的原生起止时刻、原生耗时或整个 prompt 的可验证耗时
- **THEN** 已提供的字段 SHALL 优先展示，同一轮的原生用时和 Sdable 用时 SHALL 不叠加；原生完成时刻和 Sdable 结算时刻 SHALL 不重复
- **AND** 原生时间和不可验证的原生关联 SHALL 继续遵循现有分段及来源约束

#### Scenario: 起始输入与输出分隔线保持阅读间距

- **WHEN** 新轮起始输入后显示时间、等待状态或过程标题
- **THEN** 起始输入与时间区顶端 SHALL 留出正常消息间距，分隔线下方 SHALL 保持正文起始间距
- **AND** 时间区内容出现、撤下或变为过程标题 SHALL 不改变起始输入与输出的相对顺序

### Requirement: 消息复制等待关联 Core Turn 终态

消息复制资格 SHALL 继续消费关联 Core Turn 的持久终态，不从文本结束、原生时间或工具完成推断 Core Turn 完成。

#### Scenario: 复制等待关联 Turn 终态
- **WHEN** Assistant 消息的关联 Turn 尚未进入 terminal 或尚未取得其持久事实
- **THEN** 消息复制按钮 SHALL 不显示，即使文本或工具已经完成
- **AND** Turn 进入 terminal 后 SHALL 显示复制按钮；新的 Turn SHALL NOT 隐藏已终结历史消息的复制按钮
- **AND** Steering 或交互锚点将同一条 Assistant 消息分段时，每段 SHALL 保留可见的复制入口。每个入口 SHALL 读取同一条所属消息的完整正文；完成时刻 SHALL 继续只显示于其关联的输出位置。
