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

聊天执行用时与完成时刻 SHALL 消费精确关联的 Provider 原生时间事实。

Core 接纳、派发和结算时间 SHALL 仅承担治理、恢复与审计，不作为聊天执行用时的回退来源。运行中的 Turn 状态与累计用时 SHALL 并列呈现在同一常驻时间 block：累计用时固定在左侧，运行状态位于右侧；状态 SHALL NOT 替换、隐藏或移动用时，用时 SHALL NOT 替换、隐藏或移动状态。时间 block 出现统一过程块时 SHALL 成为过程折叠标题，SHALL NOT 产生第二处用时。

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

## ADDED Requirements

### Requirement: 当前轮次错误在对话中就地呈现且可关闭

当已建立 Session 的对话底部显示某一 Turn 的失败或结果未知诊断时，界面 SHALL 提供无需展开详情即可操作的关闭按钮。关闭 SHALL 表示 Human 已知晓该轮次提示，并立即撤下该错误卡。关闭 SHALL NOT 等待错误恢复、弹出二次确认或发起重试。

系统 SHALL 在本机应用配置范围内按原 Project、Session 和 Turn 身份记住关闭选择。相同轮次的重新读取、诊断补充、界面刷新、会话切换返回及应用重启 SHALL NOT 重新展示已关闭的底部错误卡。不同轮次或不同 Session 的错误 SHALL 独立展示，即使文案相同。关闭选择 SHALL NOT 根据错误文字、错误码、数组位置或当前最新轮次推测归属；原诊断没有 errorId 时，已存在的 Turn 身份仍 SHALL 支持关闭。

关闭 SHALL 只改变展示偏好，SHALL NOT 删除或修改 Core Turn、原错误、原 outcome、队列及执行回执。错误提示 SHALL 在对话中就地呈现，会话操作区 SHALL NOT 提供独立的错误历史入口。工具原始输出、权限、问答和治理操作 SHALL 继续遵循各自合约。

#### Scenario: 关闭已经恢复可用会话中的旧结果未知提示

- **WHEN** 对话底部显示一个终态 Turn 的结果未知错误，Human 点击关闭，即使该诊断只有原始字符串且 errorId 为空
- **THEN** 该轮次的底部错误卡 SHALL 立即消失，Human SHALL 能按当前会话准入规则继续使用对话
- **AND** 原 Turn 的 unknown outcome、诊断、结束事实和已有历史 SHALL 保持原样；关闭 SHALL NOT 代表旧请求已成功、已取消或可以自动重放

#### Scenario: 同一轮次重新出现时保持关闭选择

- **WHEN** Human 已关闭某轮次错误，随后发生同一轮次的快照回读、诊断补充、历史分页、语言切换、界面刷新、切换会话后返回或同一本机应用配置下的应用重启
- **THEN** 系统 SHALL 恢复同一关闭选择，并 SHALL NOT 重新展示该轮次的底部错误卡
- **AND** 原诊断的读取及补充 SHALL 保留，后续成功对话 SHALL NOT 删除旧诊断或清除该关闭选择

#### Scenario: 新错误与其他会话不受旧关闭选择影响

- **WHEN** 同一 Session 的新 Turn 失败或结果未知，或者另一个 Session 出现具有相同错误文字的 Turn
- **THEN** 新轮次或另一 Session 的错误提示 SHALL 按既有展示条件出现
- **AND** 关闭其中一个提示 SHALL NOT 关闭其他轮次或其他 Session 的提示，SHALL NOT 将某个错误码或文案加入永久屏蔽规则

#### Scenario: 当前错误在对话就地呈现

- **WHEN** 当前 Turn 失败或结果未知，即使历史正文不可用
- **THEN** 对话底部 SHALL 按既有条件显示原诊断并支持复制；会话操作区 SHALL 不提供单独的错误历史阅读或读取重试入口
- **AND** 错误卡关闭后 SHALL 不出现替代入口；原 Turn 与对应操作的恢复入口仍按各自合约保留

#### Scenario: 关闭提示不解除实际阻塞

- **WHEN** Human 关闭错误卡，而当前仍有暂停队列、待处理交互或其他由既有权威明确报告的操作阻塞
- **THEN** 原准入、禁用条件和恢复动作 SHALL 保持不变，Human SHALL 仍能从对应操作入口取得原因及适用的下一步
- **AND** 关闭 SHALL NOT 恢复队列、提交许可或问答、重新派发 Turn、改变连接状态或宣称处理完成

#### Scenario: 关闭记忆保存失败

- **WHEN** 本机展示偏好写入失败，或重新打开时无法读取已保存的关闭记录
- **THEN** 系统 SHALL 明确报告关闭记忆未保存或不可读取，SHALL NOT 宣称跨刷新或重启的关闭记忆已经生效
- **AND** 当前界面已经执行的关闭 SHALL 在本次显示状态内保持；原诊断及会话准入 SHALL 不受影响，SHALL NOT 因保存失败自动循环重试或清空原存储

#### Scenario: 键盘关闭不影响正在编辑的消息

- **WHEN** Human 使用键盘或指针操作错误卡的关闭按钮，且 Composer 已有草稿或附件
- **THEN** 关闭按钮 SHALL 具有可读的无障碍名称和可见键盘焦点，关闭后焦点 SHALL 落在仍存在的合理操作位置
- **AND** 草稿、附件、当前会话选择及消息顺序 SHALL 保持不变，原有诊断复制入口 SHALL 在关闭前可直接操作

### Requirement: 方案与子会话视图按 Session 保持生命周期

系统 SHALL 以统一会话视图契约承载会话操作区中的方案与子会话阅读界面。每个视图 SHALL 封装自身入口、内容、阅读状态以及既有数据读取和操作接线；会话容器 SHALL 根据组解析结果统一装配、排列并隔离不同 Project/Session 的实例。视图的业务事实、写入资格及未完成操作 SHALL 保持原 owner，SHALL NOT 因引入视图而新增持久业务副本。

视图实例 SHALL 随当前会话容器保持，跨 Agent Turn 稳定；弹窗和浮层按需打开。关闭内容 SHALL 只改变阅读状态，视图自身的读取占用 SHALL 沿现有 owner 规则释放。视图未打开时，入口所需的材料可用性更新 SHALL 继续按原读取契约执行；SHALL NOT 为挂载视图启动 Agent、Preview 或业务写入。

#### Scenario: Turn 结束后阅读入口保持

- **WHEN** 一个适用会话中的 Agent Turn 结束、工具传输关闭或当前没有活动 Turn
- **THEN** 该会话仍合法的方案及子会话阅读入口 SHALL 按各自事实保留，既有阅读身份与有效选择不因工具列表清空而重置
- **AND** 视图存续 SHALL NOT 持有已结束 Turn 的执行许可、延长 Preview 控制连接或重建 Provider 会话

#### Scenario: 切换会话隔离迟到结果

- **WHEN** Human 从会话 A 切到会话 B，而 A 的视图读取、保存结果或后台更新随后到达
- **THEN** 结果 SHALL 仍由 A 的原 owner 结算，B 的入口、内容、阅读选择、草稿和错误 SHALL 不受污染
- **AND** 切回 A 时 SHALL 按既有读取与恢复规则取得 A 的真实结果，不重放命令；旧浮层 SHALL 不在 B 自动打开

#### Scenario: 关闭视图时操作仍在进行

- **WHEN** 方案保存或其他已接纳业务操作尚未结算，Human 关闭阅读面、切换视图或离开会话容器
- **THEN** 原 owner SHALL 继续结算并保存真实结果，关闭行为 SHALL NOT 将操作标为成功、取消或失去归属
- **AND** 再次读取 SHALL 展示原操作的真实进度、失败或结果，SHALL NOT 为恢复界面重新提交同一操作

#### Scenario: 方案与子会话保持各自业务行为

- **WHEN** Human 分别从统一操作区查看方案和子会话
- **THEN** 方案 SHALL 保持精确版本与专用确认；子会话 SHALL 保持真实来源、独立轮次结果、只读详情和返回父会话现场
- **AND** 查看或关闭任一视图 SHALL NOT 回答权限、提交问答、启动子任务、改变消息发送目标或产生业务授权；既有 Dialog 与无全屏遮罩面板形态 SHALL 保持

#### Scenario: 视图读取失败并恢复

- **WHEN** 一个视图的读取失败，随后 Human 显式重试或现有失效对账恢复
- **THEN** 该视图 SHALL 保留已有合法内容和真实错误，只更新相同范围的有效结果；其他视图 SHALL 不因该读取失败丢失业务事实
- **AND** 失败 SHALL 与真实空态区分，恢复 SHALL 不自动打开阅读面、抢焦点、触发业务探测或重放修改命令

#### Scenario: 统一入口保持可访问性

- **WHEN** Human 使用键盘、窄窗口、明暗主题或调整字号操作会话视图
- **THEN** 入口 SHALL 保持稳定顺序、明确名称与可见焦点，阅读内容和关闭操作 SHALL 可达；关闭后按既有规则恢复焦点
- **AND** 未打开的阅读面不占正文布局高度，不生成重复入口或第二套确认区，归档等容器命令的资格和行为保持

## REMOVED Requirements

### Requirement: Human 可以关闭对话底部的轮次错误提示

**Reason**: 旧要求包含独立错误历史的读取、复制和重试，随该视图移除。
**Migration**: 就地错误卡及关闭语义由「当前轮次错误在对话中就地呈现且可关闭」承接。

### Requirement: 会话视图统一承载交互并按 Session 保持生命周期

**Reason**: 旧要求描述三个会话视图，其中独立错误历史已经移除。
**Migration**: 剩余视图和生命周期场景由「方案与子会话视图按 Session 保持生命周期」承接。
