## MODIFIED Requirements

### Requirement: 受治理结果在对应终态 Turn 提供导航

系统 SHALL 从精确 Session/Turn/ActionExecution/ChangeRuntime 生成 Ready 导航；blocker SHALL 从同一持久交互及 sourceSessionId 生成，不依赖原 Turn 存活，不由 Assistant 文本或工具名推断。Ready 点击 SHALL 仅导航关联 Change，blocker 可逐条处理及按来源接续。

#### Scenario: 当前执行形成 Ready 或需要输入

- **WHEN** ImplementChange 形成当前精确 Candidate 的 Ready，或持久交互转为 blocker
- **THEN** 结果面 SHALL 显示对应结果、实际阻断原因及前往验收或处理入口
- **AND** Ready 或结果导航点击 SHALL NOT 执行 Accept、重试或其他领域写入；独立交互处理按钮 SHALL 按逐条处理契约执行

#### Scenario: 执行结果尚未成立或已过期

- **WHEN** Ready 关联 Turn 未结算、ActionExecution 属于其他 Session、Attempt 或 Candidate 已变化，或执行已被替换
- **THEN** 界面 SHALL NOT 展示该旧 Ready 结果为当前可验收事实；未处理交互 SHALL 仍按自身身份保留，不因执行替换消失

#### Scenario: Blocker 分区展示说明与决策

- **WHEN** Human 在 detail 或 assistant-card 查看当前 blocker
- **THEN** 两处 SHALL 使用共享结构并保留说明的 Markdown 结构；Detail 当前阻塞的分区标题为“说明”和“决策”，终态 Turn 卡保留“阻塞说明”和“决策”
- **AND** detail 和 blocker 卡 SHALL 共用逐条交互输入/校验与仅处理、处理并继续边界；Ready 结果导航 SHALL 不提交领域动作
- **AND** 历史 blocker 记录 SHALL 分别展示原说明和已记录决策；缺失的说明 SHALL NOT 生成空占位

#### Scenario: 新建和复用执行的 blocker 回到真实来源

- **WHEN** worker 在新建、续跑或跨 Session 复用的执行中正式报告 Human blocker
- **THEN** Host SHALL 持久保留真实 sourceSessionId 和可选报告 Turn 审计关联；聊天与运行 Tab SHALL 显示同一交互，旧 receipt 创建者 SHALL NOT 被当作实际提出者
- **AND** 报告 Turn 正常 completed SHALL 不清除未处理交互，处理 SHALL 按交互身份执行

#### Scenario: 历史缺少结果来源

- **WHEN** 历史交互没有可证明的来源 Session 或 Turn
- **THEN** 运行 Tab SHALL 保留合法处理入口；聊天不按初始 owner、最后消息或时间推测来源
- **AND** 既有说明与决策历史 SHALL 不丢失，不回填猜测来源

#### Scenario: Human 处理后旧卡不再是当前 blocker

- **WHEN** Human 逐条处理交互
- **THEN** 聊天和运行 Tab SHALL 同步投影同一处理结果；已处理项只作历史，不展示其他交互的新问题

### Requirement: 当前与历史 Blocker 按事项独立展开和阅读

Detail 当前待处理区、来源 Session 的 blocker 卡及历史结果 SHALL 逐条读取同一持久交互并按 kind 使用共享 renderer。仅 report_blocker 来源的事项 SHALL 使用 title、explanation 和 human_action 结构并保留 Markdown；Questions、Form、Url 与 DefinitionRevision SHALL 保留各自 Schema、业务引用与处理 handler，不退化为文字 blocker。 The shared blocker section SHALL show per-item collapse and process-only/process-and-continue actions; source Session identity SHALL remain durable. Historical free-text records SHALL remain readable as recorded history. report_blocker 接口 SHALL 仅接纳其有界结构化列表；其他交互接口 SHALL 按其 kind Schema 接纳，不受旧文字列表限制。

持久 blocker SHALL 在原有说明/决策结构上逐条扩展。

Detail、聊天 blocker 卡及同一卡片的已处理历史、接续失败状态 SHALL NOT 展示独立来源元信息行，包括“来源 Session”“子 Agent”“未知来源”、来源会话标题或 ID 及“查看来源”入口。此展示删除 SHALL NOT 改变持久 sourceSessionId、来源 Turn 关联、Session 过滤、逐条处理或按真实来源接续；未知来源仍不可接续。Composer 中仍在等待回答的跨会话请求 SHALL 保留原来源标识。

逐条 blocker SHALL 复用统一尾随线条箭头，不使用浏览器默认前置三角。已处理的 report_blocker Human blocker SHALL 在重新进入或重挂载后默认折叠为单行标题与状态；折叠 MAY 隐藏说明与已保存决策摘要，但展开后 SHALL 可读。未处理、接续失败或读取失败的 blocker SHALL NOT 默认折叠；必要状态、错误、处理和接续重试操作 SHALL 在外层可用。轮询不得重置该 interactionId 的本地展开/输入状态；状态从可折叠变为错误时 MAY 自动展开，但 SHALL NOT 丢失已填写输入。

#### Scenario: 查看多个当前阻塞与历史决策

- **WHEN** a Change has multiple durable interactions from one or more source Sessions and Human later processes one
- **THEN** Detail and source Session history SHALL read the same identified ordered items before resolution, independently of Turn survival
- **AND** the historical decision SHALL show the processed original item next to its result; other items SHALL remain unchanged
- **AND** 运行页的持久 Questions、Form 和 URL blocker SHALL 在决议后原位折叠，并在重新进入后从持久记录回读原请求和结果。同一普通交互列表 SHALL 共用外框和分隔线，按来源 Turn 开始时间倒序，时间相同且来源相同时使用持久顺序。接续失败时 SHALL 保持错误和仅重试接续入口可见，恢复后 SHALL 保留折叠历史。普通 Modal 和原生权限不进入阻塞历史。

#### Scenario: 查看既有文本记录

- **WHEN** a historical blocker receipt contains only a free-text reason
- **THEN** its recorded reason SHALL remain readable without inventing structured items

#### Scenario: 进入运行页签查看当前阻塞

- **WHEN** Human 进入含当前待处理项的运行页签
- **THEN** 待处理区 SHALL 在“阻塞”外框中逐项呈现事项标题及“说明”“决策”分区，复用本 Requirement 的共享阅读层级：事项标题高于正文字号，内部以留白划分，仅不同事项之间保留边界分隔；SHALL NOT 重复显示“需要关注”大标题
- **AND** 待处理区 SHALL 在每次进入该页签时以背景高亮闪烁两次；偏好减少动态效果时 SHALL 停止闪烁，普通数据更新 SHALL NOT 重播
- **AND** 决策输入 SHALL 保留简短的无障碍名称与逐条交互 CAS 及专用业务确认边界，SHALL NOT 显示“处理结果或你的决策”及“确认待处理项已解决后，才可再次运行。这不会接纳证明、修改冻结要求或接受 Change。”说明文案

#### Scenario: 已决策 blocker 再次进入默认折叠

- **WHEN** 一个 Human blocker 已被处理且没有接续错误或读取错误，Human 重新进入 Change 或重新加载 Session
- **THEN** 该卡 SHALL 默认显示为单行事项标题与右对齐状态
- **AND** 展开后 SHALL 可读原说明、Human 操作与已保存决策；其他未处理项 SHALL 保持展开且不改变

#### Scenario: 失败或未处理项不被折叠隐藏

- **WHEN** blocker 尚未处理、接续失败或读取失败
- **THEN** 该卡 SHALL NOT 默认折叠；错误、重试入口和必要处理控件 SHALL 保持可见
- **AND** 接续或读取失败 SHALL NOT 被显示为普通完成状态

#### Scenario: Blocker 不重复展示来源元信息

- **WHEN** Human 在运行页或聊天阅读区查看待处理、已处理或接续失败的 blocker
- **THEN** 视图 SHALL 保留事项标题、说明、决策、实际状态及处理反馈，SHALL NOT 展示来源标签、会话标题、会话 ID 或“查看来源”入口
- **AND** Session 过滤与处理、继续、仅重试接续 SHALL 继续使用同一持久交互的真实身份；未知来源可处理但不可接续，失败后保留原草稿与结果
- **AND** Composer 中仍在等待回答的跨会话请求 SHALL 保留原来源标识，不受 blocker 来源行删除影响

#### Scenario: 多个 Blocker 的事项与内部层级清晰

- **WHEN** Human 在运行页或聊天阅读区查看多个当前 blocker 或同一卡片的处理历史
- **THEN** 事项标题 SHALL 使用比正文高一级的共享语义字号、较强字重与正文主色；“说明”“决策”标签 SHALL 使用正文字号与较弱强调，标题及两个分区之间 SHALL 以留白划分，不显示内部横线或新增嵌套卡片
- **AND** 运行页不同事项之间 SHALL 使用横贯可用宽度的单条细线与大于内部间距的条目留白，聊天 SHALL 复用既有卡片轮廓与卡片间距表达相同边界
- **AND** 运行页 blocker 标题 SHALL 在可用宽度不足时单行显示省略号，悬停 SHALL 可读完整标题；有来源时间和状态时 SHALL 保持可见，标题 SHALL 不撑宽阻塞区。聊天阅读区的事项标题 SHALL 在窄窗口自动换行。明暗主题和外观字号变化后 SHALL 保持上述层级及可达处理入口

#### Scenario: 进入运行页签查看当前待处理交互

- **WHEN** Human 进入含当前待处理项的运行页签
- **THEN** 待处理区 SHALL 在“阻塞”外框中逐项呈现事项标题及“说明”“决策”分区，复用本 Requirement 的共享阅读层级：事项标题高于正文字号，内部以留白划分，仅不同事项之间保留边界分隔；SHALL NOT 重复显示“需要关注”大标题
- **AND** 待处理区 SHALL 在每次进入该页签时以背景高亮闪烁两次；偏好减少动态效果时 SHALL 停止闪烁，普通数据更新 SHALL NOT 重播
- **AND** 各 kind 的交互输入 SHALL 保留简短的无障碍名称与统一 Schema/业务处理边界，SHALL NOT 显示“处理结果或你的决策”及“确认待处理项已解决后，才可再次运行。这不会接纳证明、修改冻结要求或接受 Change。”说明文案

### Requirement: 交互处理与按来源接续保持各自结果

HumanBlocker、Questions、Form 与 Url 的肯定处理 SHALL 直接提供“处理”和“处理并继续”按钮，分别提交同一已校验 response 与 continue=false/true，不先选择处理方式再保存。Form/Url 保留 accept/decline/cancel，Questions 保留完整答案/skip，ignore 仍为未答。未知来源可处理但不得猜测来源接续；处理成功接续失败只重试接续，不重放处理。已处理历史及接续失败面 SHALL 保留原说明、已保存答案/业务结果，历史不可编辑；来源身份 SHALL 继续由同一持久交互保留。

DefinitionRevision 的专用确认 SHALL 只保存并应用精确提案。各呈现入口 SHALL 仅提供确认采纳、拒绝及忽略。Host SHALL 拒绝 DefinitionRevision 的显式接续请求，包括仅重试接续。WorkRound 是否继续 SHALL 由 Coordinator 依据已保存的业务事实决定。

无论在聊天流、Composer modal 或 blocker 处理，结果 SHALL 属于同一原交互并在可验证原锚点以用户响应气泡直接可读；忽略和取消 SHALL 不生成独立结果消息。

#### Scenario: 直接处理与业务决定保持精确

- **WHEN** Human 对不同 kind 的 blocker 提交肯定、拒绝或忽略
- **THEN** 直接处理按钮 SHALL 提交该 kind 的同一已校验结果和明确接续布尔值；DefinitionRevision 使用专用处理且不提交接续，原生许可不得走此路径
- **AND** 处理成功后仅接续失败 SHALL 保留原说明和答案，仅重试接续；未知来源 SHALL 不可猜测接续

#### Scenario: 操作结果与恢复可读

- **WHEN** 仅处理成功或处理成功而接续失败
- **THEN** 界面 SHALL 在原交互详情保留答案/业务动作结果；排队和派发 SHALL 使用统一消息队列的事实，失败 SHALL 提供真实错误与仅重试接续入口；切换页面 SHALL 不回答或重置请求

#### Scenario: 接续状态只表达已观察事实

- **WHEN** 处理已记录且接续返回 commandId、可空 turnId 或错误
- **THEN** 界面 SHALL NOT 显示“接续已受理”“接续已接收”或独立的接续成功状态行；排队和派发 SHALL 仅由统一队列表达，不声称 Agent 已使用答案
- **AND** 消费未知 SHALL 保持未知，接续失败只重试接续，来源导航不提交动作

### Requirement: Definition 修订按明确变更展示字段与阶段影响

DefinitionRevision 的共享内容 SHALL 展示这次明确提议修改的字段、修改前后的值及 Host／Core 确定的实际影响；未提供的字段 SHALL 标明保持不变，不渲染为空内容或要求 Human 补齐。仅标题变化 SHALL 明示 Change 状态保持不变；Description 或 OpenSpec 变化 SHALL 展示 Core 确定的阶段影响：Draft 采纳后保持 Draft，Running 保持 Running，Ready 的实际定义变化使旧 Ready 失效为 Running。Draft 的当前值 SHALL 表达为已保存内容，不伪装成已冻结内容。文档提供时 SHALL 复用既有完整文档阅读方式。Detail、来源 Session 的 modal／blocker 与历史结果 SHALL 使用同一精确提案和结果，不由各组件另算状态影响。

DefinitionRevision 文档 SHALL 沿用既有 Definition Markdown/Spec 阅读语义，保持完整结构与可读性，不退化为原始文本输出或接回旧审批入口。

Human 在 Draft、Running、Ready 审阅可采纳的 DefinitionRevision 时，专用确认内容 SHALL 在同一阅读面展示明确提供字段的修改前后值、未提供字段的保留含义和实际影响。Description 提供时 SHALL 展示原描述与拟采纳描述；documents 提供时 SHALL 展示完整 Proposal、Design、Specs、Tasks。描述没有变化时 SHALL 清楚表达未变化。已有手工保存且不同的待处理描述 SHALL 另行标明为待处理编辑，不混同为当前已生效内容或本次拟采纳内容。关键影响 SHALL 引自同一提案的 Proposal 与 Spec 差量，完整原文 SHALL 可直接展开阅读，摘要 SHALL NOT 成为第二份行为权威。可采纳内容及其比较基础 SHALL 来自同一精确版本的权威读取；SHALL NOT 用前端草稿、聊天摘要或后来的当前值冒充提案基础。

上述内容 SHALL 由聊天专用交互、来源 Session 的 blocker 和 Change 当前处理入口共享。

历史及过期提案 SHALL 保留真实内容和结果，不伪装成当前可确认提案；不能读取精确比较基础时 SHALL 明确标注，不猜造修改前内容。

#### Scenario: 审阅仅标题变化的提案

- **WHEN** Human 在 Detail 或来源 Session 查看仅标题变化的修订
- **THEN** 共享内容 SHALL 展示旧标题、新标题，并说明 Description、OpenSpec 和 Change 状态保持不变
- **AND** SHALL 沿用确认采纳、拒绝和忽略，不显示文档缺失、空方案或要求补齐正文

#### Scenario: 在同一界面审阅组合修改

- **WHEN** Human 查看包含 Description 或 OpenSpec 变化且可能同时修改标题的提案
- **THEN** 共享内容 SHALL 展示所有明确修改、未修改字段的保留说明和实际状态影响，文档 SHALL 可完整阅读
- **AND** 一次专用确认 SHALL 绑定这份精确提案；展示文本、普通聊天或字段选择 SHALL 不成为确认

#### Scenario: 标题修订处理后的结果与历史

- **WHEN** 标题修订处理成功、被拒绝或处理响应失败后 Human 刷新、切换会话或重新打开应用
- **THEN** Detail 与来源 Session SHALL 从同一持久事实展示实际标题和原交互结果；只有成功确认 SHALL 展示已修改
- **AND** 旧接续失败 MAY 作为历史诊断呈现，SHALL NOT 提供重试接续

#### Scenario: Draft 审阅与运行阶段共享修订内容

- **WHEN** Human 在 Draft 的方案入口、来源 Session 交互或 Change 当前处理入口打开同一修订
- **THEN** 各入口 SHALL 与 Running／Ready 共用明确修改、修改前后值、省略含义、完整可选文档及实际影响的阅读内容，并绑定同一精确 proposal
- **AND** 一次专用确认 SHALL 采纳这份提案；缺少文档的合法部分修订 SHALL 不显示空方案错误或要求补文档

#### Scenario: Draft 采纳与继续讨论不启动实施

- **WHEN** Human 确认 Draft 修订
- **THEN** 界面 SHALL 显示原修订的实际处理结果；采纳 SHALL NOT 向来源讨论入队，也 SHALL NOT 创建 Attempt；后续实施仍须独立 Approve & Run

#### Scenario: 审阅包含新描述的完整修订

- **WHEN** Agent 提交包含新 Description 的有效完整修订，Human 在聊天交互、blocker 或 Change 当前处理入口审阅
- **THEN** 各入口 SHALL 展示同一精确提案的当前描述、拟采纳描述、关键影响及完整四类文档
- **AND** Human SHALL 能在该入口直接进行既有专用确认，无需先去详情编辑并保存描述

#### Scenario: 审阅已有待处理编辑的不同提案

- **WHEN** 当前仍有 Human 保存的待处理描述，且它与 Agent 提案的 Description 不同
- **THEN** 界面 SHALL 清楚区分当前已生效描述、待处理编辑及本次拟采纳描述
- **AND** 确认操作 SHALL 指向本次展示的完整提案，SHALL NOT 从任一描述块单独采纳或拼接另一份内容

#### Scenario: 过期提案不得显示为当前可采纳修改

- **WHEN** 提案被替代、基础发生变化或只能读取历史提案
- **THEN** 界面 SHALL 保留已知提案与真实处理结果并标明当前不可采纳，SHALL NOT 以最新描述冒充原比较基础
- **AND** 操作边界 SHALL 拒绝迟到确认；比较基础不可读取时 SHALL 明确表达不可用

#### Scenario: 描述未变化时仍能审阅完整方案

- **WHEN** 有效完整修订的 Description 与其准备基础中的已生效描述相同
- **THEN** 专用审阅面 SHALL 明确显示描述未变化，并保留该提案的关键影响与完整 Proposal、Design、Specs、Tasks
- **AND** 专用确认 SHALL 仍绑定同一完整提案，不把描述未变化解释为方案已确认
