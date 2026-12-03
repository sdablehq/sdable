## MODIFIED Requirements

### Requirement: 同帧实时更新合并保留最终事实

当系统在同一显示帧内合并已接纳更新后统一发布时，合并结果 SHALL 与按到达顺序逐条应用的结果一致：每条消息的最终正文、Part 身份与顺序、状态、替换与截短、终态、Steering、治理事实和未加载状态 SHALL 保持不变。除新的 Assistant 正文 Part 首次出现非空正文外，系统 SHALL NOT 为同一帧内的每条更新分别执行展示发布；合并 SHALL NOT 丢弃终态、替换、截短、错误或治理事实，SHALL NOT 改变 Provider、Core 或 Turn 的生命周期、更新载荷或持久事实。

#### Scenario: 一帧内的多次追加

- **WHEN** 同一帧内到达同一消息的多次文字追加或 Part 更新，且均不属于新正文 Part 的首个有效增量
- **THEN** 系统 SHALL 将该帧的已接纳更新合并为一次展示发布，最终状态 SHALL 与逐条应用一致
- **AND** 中间帧的合并 SHALL NOT 丢失任何最终内容、顺序或状态

#### Scenario: 合并窗口包含终态或替换

- **WHEN** 同一合并窗口包含终态、替换、截短或错误更新
- **THEN** 这些事实 SHALL 全部进入最终显示，SHALL NOT 被后续追加覆盖或丢弃
- **AND** 消息身份、错误诊断、Steering 位置和治理入口 SHALL 保持

#### Scenario: 阅读历史或输入时

- **WHEN** Human 正在阅读更早窗口或在输入区输入，而当前 Turn 继续输出
- **THEN** 阅读位置和输入状态 SHALL 保持，后台更新 SHALL NOT 强制改变跟随位置
- **AND** 停止、发送和 Steering 的既有资格与反馈 SHALL 不因合并或增量渲染改变

#### Scenario: 新正文 Part 的首个增量到达

- **WHEN** 有效流式更新首次为当前 Session 的一个正文 Part 提供非空文字
- **THEN** 展示 SHALL 通过原有增量消费者尽快提交该更新，且与已排队更新保持顺序
- **AND** 已出现正文的 Part 的后续增量仍可合批，旧代次或旧 revision 不得重新写入正文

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

聊天执行用时与完成时刻 SHALL 优先消费精确关联的 Provider 原生时间事实；缺失时的 Sdable 时间展示 SHALL 遵循 restore-shared-turn-feedback 的同一 Requirement。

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
- **AND** 顶端常驻时间 block SHALL 保留并冻结为 Provider 明确报告的完整耗时；未报告原生耗时且有同轮有效原生起止时间时按该原生时间计算；否则沿用 Sdable 时间展示，SHALL NOT 另建重复时长
- **AND** failed、interrupted 和 unknown 终态在具有可验证原生结束时间时 SHALL 同样保留该时刻；缺少或无效时间的历史记录 SHALL NOT 猜测或显示伪造时刻

#### Scenario: 历史逐轮时间不形成底部孤立计时
- **WHEN** Human 重载、补页或重新挂载包含多个可验证原生 Turn 的对话窗口
- **THEN** 每轮已加载输出 SHALL 在其首个输出区域上方展示唯一的原生用时及与正文之间的分隔线，SHALL NOT 只保留最后一轮或统一追加到聊天末尾
- **AND** 分段与折叠 SHALL 不复制同轮时间；原生时间或身份缺失时 SHALL 不补造原生数值，且不产生无所属输出的终态计时

#### Scenario: 原生时间缺失与运行估算
- **WHEN** Provider 未提供某轮时间、只提供耗时，或运行中只提供开始时间
- **THEN** 界面 SHALL 仅展示可证明的字段；没有可验证的原生或 Core 开始时间时 SHALL 不伪造动态计时，没有完成时间时 SHALL 不由本机接收时刻补造完成时刻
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
- **AND** 有有效原生用时时 SHALL 使用该事实；缺少或无效时 SHALL 使用既有未知用时文案，不借 Core 时间补造数值

### Requirement: 消息复制等待关联 Core Turn 终态

消息复制资格 SHALL 继续消费关联 Core Turn 的持久终态，不从文本结束、原生时间或工具完成推断 Core Turn 完成。

#### Scenario: 复制等待关联 Turn 终态
- **WHEN** Assistant 消息的关联 Turn 尚未进入 terminal 或尚未取得其持久事实
- **THEN** 消息复制按钮 SHALL 不显示，即使文本或工具已经完成
- **AND** Turn 进入 terminal 后 SHALL 显示复制按钮；新的 Turn SHALL NOT 隐藏已终结历史消息的复制按钮

### Requirement: 聊天输入输出与交互按稳定条目进入时间线

同一打开 Session 的普通输入、Assistant 输出及 Human 交互 SHALL 按真实来源身份和可验证顺序形成稳定展示条目。新 Turn 的起始用户条目 SHALL 在实际提交发起时建立，SHALL 位于该 Turn 的 Assistant 输出、时间 block 与 blocker 之前；Assistant 事件先到 SHALL NOT 越过、替换或移动该条目。展示 SHALL 随起始输入确定同轮时间区的位置，并在正式回执、状态、正文和折叠更新时原位填充；展示身份 SHALL 复用既有 Session 与提交／Turn 身份。运行中追加在 Steering 可用时 SHALL 立即作为所属 Turn 内的普通用户条目进入聊天流，在 Host 确认前 SHALL 显示待确认状态并归入当前 Turn 的可见输出边界，确认后其精确位置由已记录的 Steering 边界确定；不可用时 SHALL 在 Core 将其持久写入 Transcript 为 user-message 时建立展示位置，并按当时时间线末尾与 Core 顺序插入。Steering 条目 SHALL NOT 被当作新 Turn 的起始输入，SHALL NOT 创建新 Turn 或第二处时间 block。接纳、排队、准备、派发、Steering、失败及正式正文到达 SHALL 更新同一条目，不因状态推进将输入搬到新回复之后。未成为 Turn 输入且未进入 Steering 的本地提交 SHALL NOT 作为 `sequence` 为零的时间线事件参与排序。展示位置 SHALL NOT 被解释为 Agent 已收到输入或已经据此生成前面的输出。真实撤回、删除、替换、截短及历史失效 SHALL 沿所属既有契约处理，不冻结合法变化。

#### Scenario: 流式输出中提交普通输入

- **WHEN** Human 在已有流式输出的 Session 提交普通输入，随后原输出继续追加且接纳回执延迟
- **THEN** Steering 可用时，该输入 SHALL 立即在聊天流建立同一身份的 Steering 条目并显示真实状态；不可用时 SHALL 先保持在 Composer 队列并可读，在当前 Turn 结算且该输入成为 Turn 输入后，界面 SHALL 在时间线末尾建立一次气泡，并从队列移除
- **AND** 空闲发送或 Draft 首条 SHALL 立即建立时间线条目并原位更新，不等待队列发布
- **AND** 本地准入拒绝或仅编辑草稿 SHALL 不建立已提交条目

#### Scenario: 空闲发送不被先到的 Assistant 事件移动

- **WHEN** 空闲发送或 Draft 首条已在时间线建立条目，而对应 Turn 的 Assistant 事件先于 Core 的 user-message 回显到达
- **THEN** 该用户条目 SHALL 保持其建立位置与身份；Assistant 事件、时间 block 与 blocker SHALL 按所属 Turn 的 Core 顺序排在其后
- **AND** 时间线 SHALL NOT 出现用户气泡被 Assistant 内容或状态行越过的中间状态

#### Scenario: 运行中默认 Steering 不产生第二 Turn

- **WHEN** Turn 运行中且 Steering 可用，Human 发送普通输入，随后 Assistant 继续输出
- **THEN** 该输入 SHALL 立即作为所属 Turn 内的普通用户条目进入聊天流，并在收到 injected 后按已记录的 Steering 边界定位；后续 Assistant 输出 SHALL 在其后继续
- **AND** 该条目 SHALL NOT 创建新 Turn、第二处时间 block、队列副本或后置的第二个用户气泡

#### Scenario: 队列回退只在发布时进入时间线一次

- **WHEN** Turn 运行中 Steering 不可用，Human 发送普通输入，队列快照、接纳回执与 Transcript 正文以不同顺序到达
- **THEN** 成为 Turn 输入前 SHALL 只在 Composer 队列展示同一内容；Core 持久写入 user-message 后 SHALL 在时间线建立一次气泡并移除队列副本
- **AND** 迟到回执、重复快照或已发布正文 SHALL NOT 建立第二个条目或新的时间线占位

#### Scenario: 时间 block 与 blocker 不越过新 Turn 的起始输入

- **WHEN** 新 Turn 的运行状态、时间 block 或 blocker 到达，同时存在刚建立的该 Turn 起始用户条目
- **THEN** 这些状态 SHALL 位于该用户条目之后，SHALL NOT 渲染在该条目之前
- **AND** Steering 条目属于已运行 Turn 内部，其上方保留该 Turn 的时间 block 是正确顺序；状态出现、更新或撤下 SHALL NOT 改变用户条目的位置、身份或正文

#### Scenario: 失败和来源切换

- **WHEN** 提交明确失败、结果未知或所在 Session 被切走，随后旧回执到达
- **THEN** 原条目 SHALL 保留适用诊断；结果未知 SHALL 沿原身份核对而不自动重发，晚回执 SHALL 只更新来源 Session
- **AND** 切回保留视图 SHALL 复用有效身份与阅读状态；冷启动 SHALL 只根据已有权威事实恢复，不伪造未持久接纳的临时输入

### Requirement: 普通执行等待不冒充历史恢复
系统 SHALL 按当前操作真实来源展示等待。提交后的准备与派发后的等待 SHALL 在同一 Turn 时间区右侧顺序呈现，每次最多一项。短暂的内部步骤 SHALL 合并到准备；连接确实进行且持续时 MAY 具体说明。状态 SHALL 使用所属 Agent 的目录身份和共用本地化文案；Provider 专用事实 SHALL 先映射为共享展示参数。没有可验证的原生或 Core 开始时间时 SHALL 不补造用时。只有实际首次读取或显式恢复历史且没有适用内容窗口时 SHALL 展示历史恢复提示；空正文、notStarted、Turn 结束或普通投影更新 SHALL 不单独被解释为正在恢复历史。现有仍有效内容 SHALL 保持可读。

#### Scenario: 正常执行尚未到达正文
- **WHEN** Human 发送首条或后续输入，已有真实执行或连接准备事实而正文尚未到达
- **THEN** 界面 SHALL 在同轮时间区右侧展示适用等待，不出现独立“尚未开始记录会话”或“正在从Agent恢复上下文”的误导性暂态块
- **AND** 本轮首条有效正文、工具活动或交互实际呈现后，或收到实际终态后，SHALL 撤下首段等待，不重置正文或以文字结束推断 Core 已结算

#### Scenario: 读取结果被丢弃或读取受拒绝
- **WHEN** 合法历史读取因请求被替代、身份或代次变化而拒收结果，或返回准入拒绝或错误
- **THEN** 当前仍有效窗口 SHALL 保持可读，等待 SHALL 随所属请求真实结束而结算；没有可显示内容时 SHALL 展示实际等待、取消或失败原因，不永久保持无所属在途请求的恢复提示
- **AND** 旧请求的结束 SHALL 不撤销新请求等待，也不覆盖新会话内容；切换会话 SHALL 不是解除旧等待的必要操作

### Requirement: 交互在弹窗与 Blocker 之间保留持久身份

modal 和 blocker SHALL 是同一 interactionId 的呈现。普通异步问题 SHALL 用多个上下叠加的 modal，关闭、跳过和 Escape 只收起且可重新打开，modal SHALL 不提供仅处理；原 Turn 结束或被中断后，持久异步 Modal SHALL 保留可答且不转 blocker，Agent 直接提交 deferred 请求 SHALL 立即为 blocker。blocker SHALL 逐条折叠展开且保留来源；旧 blocker SHALL 不因新 Turn 变 modal。通用 Schema 与专用业务 handler SHALL 共享交互内容、输入和处理契约，并按普通交互与专用业务各自语义复用既有视觉规则；各容器的位置、尺寸与焦点 SHALL 归原 owner，不共享整个 Composer shell。原生权限仍按执行过期。可操作的会话待处理请求 SHALL 在 Composer 上方使用同一请求身份提供处理。具有可验证来源且来源已加载的请求 SHALL 在原条目显示简洁状态，处理后在原位更新；尚未加载来源时操作 SHALL 仍可达。已保存回答、专用方案操作与不可定位记录 SHALL 沿现有契约呈现。

modal 保留原即时动作、全展开且无仅处理；原生 Permission 保留 optionId 和原 live callback，不增加延迟授权或仅处理。

#### Scenario: 连续问题叠加并转 blocker

- **WHEN** Agent 在一轮中顺序提出多个问题后结束 Turn
- **THEN** modal SHALL 全展开并使用各自稳定身份，原 Turn 仍有效时 SHALL 逐条展示；结束或中断后持久异步 Modal SHALL 保留可答，重读 SHALL 恢复同一请求

#### Scenario: 新 Turn 不改变旧 blocker

- **WHEN** 来源 Session 开始新 Turn 或 Human 展开其中一个 blocker
- **THEN** 旧记录 SHALL 保持 blocker；仅目标条目的折叠状态改变，不清空其他问题或改变其结果

#### Scenario: 普通请求转 blocker 不升级为业务确认
- **WHEN** Questions、Form 或 URL 以普通 Modal 或已声明的工作流 blocker 呈现
- **THEN** 系统 SHALL 保留问题、字段、真实 URL、答案、必要动作和实际错误，以中性交互呈现，不增加通用治理说明或品牌能力卡
- **AND** Definition Revision、Human blocker 与原生权限 SHALL 继续沿各自已有 handler 和确认边界处理，普通答案不得代替它们

#### Scenario: 有来源时原位显示状态并从 Composer 处理

- **WHEN** 当前 Session 中出现可操作的请求，且来源 Part 已加载，随后 Human 处理该请求
- **THEN** 阅读区 SHALL 在来源 Part 后以同一身份显示待处理状态及实际结果，Composer 上方 SHALL 使用同一请求处理且完成后移除控件
- **AND** 来源 Part 未加载时，Composer 操作 SHALL 仍可达，阅读区 SHALL 不伪造位置

#### Scenario: 正文增量局部更新时保留已定位交互

- **WHEN** 已定位的交互 pill 所属请求及来源身份均未改变，正文继续流式增长
- **THEN** 展示 SHALL 复用已验证的锚点，不重新查找历史 Turn、消息或 Part
- **AND** 请求来源变化或历史分页补齐来源时 SHALL 更新对应的定位；位置缺失或不唯一时不猜测归属

### Requirement: 同一交互的多处展示隔离并保留本地输入

同一交互在多个表面同时挂载及定时刷新时 SHALL 保持原生输入分组独立；Questions 在多个请求/同时挂载表面中的选择 SHALL 保持独立，不因相同 question id 互相取消选择；不新增领域身份。同一有效 Modal 在多个表面呈现时，同一 requestId 的已填答案/草稿 SHALL 在最近 UI owner 保留，不新增持久状态或跨 Session 缓存。普通刷新 SHALL NOT 重播入场动画。

#### Scenario: 双表面轮询不争抢输入

- **WHEN** 同一 interaction 同时在可见与隐藏表面挂载，或多条 Questions 都使用 question id q1，并发生普通投影刷新/轮询
- **THEN** 原生 radio 分组 SHALL 按 DOM 实例/问题隔离，各自输入与展开保持稳定，不互相取消选择、不重复挂载或抢焦点
- **AND** Runtime 每次进入仅高亮两次，普通数据刷新不重播，reduced-motion 时不闪烁

#### Scenario: modal 转 blocker 保留编辑现场

- **WHEN** Human 已填写问题或表单且同一有效请求在多个表面呈现
- **THEN** 本地答案/草稿 SHALL 保留，后续处理提交同一已校验内容；不同 Session 不泄漏草稿
- **AND** 多个 modal 初次出现 SHALL 不夺取正在编辑的输入焦点，隐藏消费者不抢焦点或滚动

## ADDED Requirements

### Requirement: 队列展示仅传递必要字段

Host SHALL 只投影编辑、接纳状态与时间线交接所需的字段；原始接纳材料、指纹与内部 Prompt SHALL 不进入展示传输

#### Scenario: 队列展示仅读取必要字段

- **WHEN** WebView 读取队列快照或接收队列更新
- **THEN** Host SHALL 只投影编辑、接纳状态与时间线交接所需的字段；原始接纳材料、指纹与内部 Prompt SHALL 不进入展示传输
- **AND** 一次队列变更 SHALL 不重复发送同一 Steering 可用性；只有可用性变化时 MAY 单独发布
