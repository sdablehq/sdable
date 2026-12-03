## MODIFIED Requirements

### Requirement: Discussion Rail 摘要呈现真实轮次状态

Change 工作空间 SHALL 通过 Discussion Rail 的 WorkRound 摘要和 Change 聊天工作区左侧的竖向 WorkRound 进度展示轮次；轮次状态 SHALL NOT 在详情 Tab、独立推进段或解释性文案中重复展开。

Discussion Rail 摘要 SHALL 使用同一权威 WorkRound 事实，但只呈现本地化的轮次文案和一个状态区，SHALL NOT 在状态区之外重复预期终态、结果说明或暂停/停止解释文字。

Discussion Rail SHALL 在对应 Change 分组展示该摘要。摘要 SHALL 是与该 Change 下无主 Session 行同高度、同可用行宽的可点击按钮，并与 Change 标题共用同一左线；摘要保持单行，待决 blocker 使用状态短文案；无主 Session 行 SHALL 保持既有左缩进。摘要 SHALL 由两个可见部分组成：本地化轮次文案和状态区，两者 SHALL 以「·」分隔。轮次文案 SHALL 是明文（例如「第 3 轮」或「Round 3」），SHALL NOT 使用徽章，也 SHALL NOT 只显示没有轮次含义的裸数字。状态区 SHALL 同时包含状态文案和状态图标；待决 blocker 的具体事项和并存的活动依照「WorkRound blocker 摘要直达具体事项」Requirement 投影；SHALL NOT 另设独立状态图标列，也 SHALL NOT 同时显示活动角色和终态结果。没有待决 blocker 时，状态 SHALL 按以下优先级从权威 WorkRound 事实投影：轮次正在工作时，显示职责对应的活动文案；否则显示已结算结果；否则显示 Human blocker 或暂停状态；没有可用事实时显示未知。工作态 SHALL 区分 worker 与 reviewer：worker 活动时显示「worker 工作中」，reviewer 活动时显示「reviewer 复核中」；SHALL NOT 将两者合并为单一 working/reviewing，也 SHALL NOT 使用「独立复核」作为工作态文案。状态图标 SHALL 在有待决 blocker 时显示 pause；其余情况 SHALL 在轮次正在工作时显示 loading，在轮次通过时显示 pass，在暂停时显示 pause，在停止时显示实心方块，在失败、拒绝、未提交、阻塞、被替代或未知结果时显示圆圈叉号。状态区 SHALL 向辅助技术暴露权威状态和原因；没有待决 blocker 时，可见文字 SHALL 只显示状态短标签。摘要 SHALL 在轮次正在工作期间使用 Sdable 青色淡底与左侧标记，非工作状态 SHALL 回到中性表面。摘要 SHALL 始终表达当前或最近轮次，SHALL NOT 展示历史/当前标签，也 SHALL NOT 在 Rail 中展开轮次历史。

#### Scenario: 摘要两段与状态
- **WHEN** Human 查看存在 WorkRound 的 Change 分组
- **THEN** 摘要 SHALL 只显示轮次文案和状态区两个可见部分，并使用「·」分隔
- **AND** 轮次文案 SHALL 显示「第 3 轮」或「Round 3」等本地化文案，SHALL NOT 使用徽章或裸数字
- **AND** 有待决 blocker 时，状态区 SHALL 显示待决状态或数量及并存活动，首项完整标题可通过悬停和辅助技术读取；其余状态按工作活动、已结算结果、暂停、未知的优先级投影
- **AND** 没有待决 blocker 时，worker 活动 SHALL 显示「worker 工作中」与 loading；reviewer 活动时 SHALL 显示「reviewer 复核中」与 loading；SHALL NOT 显示「独立复核」作为工作态
- **AND** 通过时 SHALL 显示 ready 与 pass；等待 Human blocker 或暂停时 SHALL 显示 blocking 或暂停与 pause；停止时 SHALL 显示对应状态与实心方块；失败、拒绝、未提交、阻塞、被替代或未知结果时 SHALL 显示对应状态与圆圈叉号
- **AND** 摘要 SHALL 与 Change 标题共用同一左线，无主 Session 行 SHALL 保持既有左缩进
- **AND** 工作态 SHALL 使用强调色淡底与左侧标记；非工作态 SHALL 回到中性表面
- **AND** 不使用颜色时，摘要 SHALL 仍能通过左线、状态文案和图标形状与无主 Session 行区分
- **AND** SHALL NOT 同时显示活动角色和终态结果，也 SHALL NOT 在状态区之外重复暂停原因或结果说明
- **AND** 状态区 SHALL 具有来自权威状态的 accessible name

#### Scenario: Stop 或 blocker 展示
- **WHEN** 自动化因 Stop、pause、无进展、显式 Review 失败或 Human-only 条件停止
- **THEN** 竖向进度 SHALL 展示真实停止原因、当前轮次和历史结果
- **AND** Rail 摘要 SHALL 在状态区显示对应状态，暂停或待决 Human blocker 使用 pause，停止使用实心方块，失败或已结算的阻塞结果使用圆圈叉号，SHALL NOT 显示 loading 或 pass
- **AND** SHALL NOT 在状态区之外以可见文字解释原因，也 SHALL NOT 显示为仍在自动推进或已 Ready

#### Scenario: 详情不再单开推进段
- **WHEN** Human 打开 Change 详情
- **THEN** Detail SHALL NOT 展示独立 WorkRound 控制、历史列表或作用范围说明
- **AND** 轮次信息 SHALL 只由 Discussion Rail 摘要和聊天竖向进度表达
- **AND** Change 活动、独立 Session 与旧 worker 命令拦截事实 SHALL NOT 因此被改写

### Requirement: 独立会话和轮次会话分别归属各自入口

独立 Session 与 Change 活动 SHALL 由 Discussion Rail 中真实 Session 行及其运行指示表达；SHALL NOT 另设说明段落、独立数量行或从 WorkRound 摘要推导其状态。属于当前或历史 WorkRound 的 worker/reviewer Session 及其嵌套子 Session SHALL NOT 在 Discussion Rail 中单独成行、作为可展开父节点或显示轮次/角色/当前/历史标签；其活动 SHALL 只通过 WorkRound 摘要的活动文案与状态图标隐约透出。已完成轮次的旧 worker Session SHALL 保留历史对话和普通 Human 对话能力，但 SHALL NOT 通过 Discussion Rail 的独立 Session 行恢复入口；其 ready/blocker 命令 SHALL 被呈现为已拦截，不提供新的当前轮次提交入口。独立 Session 不由 Coordinator 派任务，SHALL NOT 被显示为 WorkRound 角色；子 Session 随父 Session 计入，不重复计数。

#### Scenario: 查看主工作流与独立会话
- **WHEN** Change 存在当前 WorkRound 且 Discussion Rail 同时存在独立活跃 Session
- **THEN** Change 分组 SHALL 展示当前或最近轮次的「轮次 · 状态」两段摘要
- **AND** 独立 Session SHALL 以真实 Session 行及其运行指示出现
- **AND** 当前或历史 worker/reviewer Session SHALL NOT 作为独立行、父节点或派生嵌套出现
- **AND** SHALL NOT 以「推进当前 Change · <Change title>」作为轮次摘要

#### Scenario: 独立会话活跃不改变 WorkRound 阶段
- **WHEN** 独立 Session 有非终态 Turn，而主 WorkRound 处于等待或暂停
- **THEN** Rail 摘要 SHALL 保持主 WorkRound 的真实阶段和状态
- **AND** 独立 Session SHALL NOT 被显示为 WorkRound worker/reviewer

#### Scenario: 旧 worker 普通对话与命令拦截
- **WHEN** 用户通过既有会话访问路径打开已完成轮次的旧 worker Session
- **THEN** 页面 SHALL 显示历史并允许普通对话，但不提供当前 WorkRound 提交入口
- **AND** 其 ready/blocker 命令 SHALL 显示为被拦截，不改变当前轮次
- **AND** 聊天工作区 SHALL 在 Header 下方、聊天正文与轮次进度上方展示非阻断警告横幅，说明仍可普通对话、ready/blocker 命令不会推进当前轮次；当前 worker 和 Reviewer 对话 SHALL NOT 显示该横幅
- **AND** 该访问 SHALL NOT 恢复 worker/reviewer 的 Rail 行或前端派生关系

### Requirement: 聊天节点线按所属轮次历史呈现进度与结论

竖向进度 SHALL 从 WorkRound、Submission、Review、Ready 和自动推进控制事实投影，表达轮次序号、实际阶段或已结算结果，以及暂停/停止原因；SHALL NOT 由界面本地计时、聊天关键词、Session 标题或消息顺序推断。

Change 聊天工作区 SHALL 仅在可见的 worker 或 reviewer 会话中提供左侧竖向 WorkRound 进度，按真实轮次顺序区分当前轮次、已完成轮次、失败或停止结果，并表达当前轮次的 worker、submission、review 与结果阶段。该进度 SHALL 随权威 WorkRound 事实更新，SHALL NOT 维护第二份进度状态。无 WorkRound 时 SHALL 不展示轮次进度，不伪造空步骤。

轮次历史 SHALL 保留 worker、submission、review 结果、handoff 原因和时间，不新增持久通知 Store 或第二套任务状态。

#### Scenario: 查看历史轮次
- **WHEN** 同一 Attempt 已完成多个工作轮次
- **THEN** 聊天左侧竖向进度 SHALL 按顺序展示各轮 worker、submission、review、handoff 和停止原因
- **AND** Discussion Rail 摘要 SHALL 只表达当前或最近轮次的活动或结果，不重复展开完整历史
- **AND** 摘要 SHALL NOT 显示历史/当前标签，历史 worker/reviewer Session SHALL NOT 作为 Rail 行出现
- **AND** 当前活动轮次 SHALL 在竖向进度中唯一标识，历史 Session SHALL 不计入当前角色

#### Scenario: 聊天左侧竖向进度
- **WHEN** Human 打开该 Change 的 worker 或 reviewer 会话且轮次进度可见
- **THEN** 会话内容左侧 SHALL 展示竖向 WorkRound 进度，按真实顺序区分当前轮次阶段和已完成轮次结果
- **AND** 每轮首排 SHALL 展示本地化轮号及已有的结算标记，次排 SHALL 按 worker、submission、review、结果展示四格。常驻节点 SHALL NOT 展示未结算占位符、预期或流程说明
- **AND** 进度 SHALL NOT 由消息顺序、Session 标题、聊天关键词或本地计时推断
- **AND** 无 WorkRound 时 SHALL 不展示伪造步骤或空进度

#### Scenario: 可见轮次进度直接观察 Coordinator
- **WHEN** 讨论会话首次绑定为 worker 或 reviewer，或 Coordinator 提交该 Change 的可见轮次历史变化
- **THEN** Coordinator SHALL 发布已提交变化及对应 Project、Change，首次绑定 SHALL 同时识别对应 Session。已有快照的消费者按本次提交涉及的轮次 ID 更新，只有首次加载或恢复需要读取当前适用的轮次历史
- **AND** 仅可见的 worker 或 reviewer 轮次进度 SHALL 订阅该 Change 历史，普通会话、无关联 Change 的会话和隐藏进度 SHALL 不订阅或读取轮次历史
- **AND** Board 卡片通知和仅 Turn 活动的通知 SHALL 不触发该历史读取
- **AND** Coordinator SHALL 通过 worker 或 reviewer 的 Session 绑定索引判断所选 Session 的轮次归属；未命中 SHALL 直接返回，且不枚举该 Change 的其他轮次

#### Scenario: 复核结算并交接到下一轮
- **WHEN** Coordinator 提交角色绑定、轮次结算或交接变化
- **THEN** Coordinator SHALL 从同一个提交后发布入口通知 Rail 当前摘要和竖向进度所需的变化轮次 ID
- **AND** 上一轮 Reviewer 结算并启动下一轮 Worker 后，两处 SHALL 自动展示新的当前轮次，点击 Rail 摘要 SHALL 打开新 Worker Session
- **AND** 普通 Turn 活动差量 SHALL 仅更新匹配其轮次和角色会话身份的摘要，竖向进度隐藏时 SHALL 不读取轮次历史

#### Scenario: 当前轮次与 worker/reviewer 可读

- **WHEN** 当前轮次处于 worker 或 reviewer 阶段
- **THEN** 当前节点 SHALL 用 aria-current、非颜色形状/描边和常驻短标签保持可辨认
- **AND** 可访问名称 SHALL 包含轮次序号、当前角色或阶段和已有的结算结论；预期仅在打开详情时展示；reviewer SHALL NOT 被显示为 worker，也 SHALL NOT 从 Session 列表、标题或消息推断角色
- **AND** 阶段格 SHALL 按真实到达的阶段填充，当前未结算阶段 SHALL 以略厚的形状区分；仅推进开启时允许该格轻微明暗变化。暂停、停止、结算及减少动态效果时 SHALL 保持静止；worker 阶段 SHALL NOT 显示伪造的 submission/review 已达成

#### Scenario: 轮次结论节点

- **WHEN** 历史包含 ready、rejected、blocked、failed、stopped、incomplete、superseded 或未知 outcome 的已结算轮次
- **THEN** 每轮 SHALL 有一个节点，以不只依赖颜色的图标/形状和 outcome 文案表达结论
- **AND** 节点顺序和结论 SHALL 与历史投影的 ordinal/outcome 一致，SHALL NOT 由消息顺序、标题或计时推断
- **AND** ready SHALL NOT 显示为仍在工作或已暂停；failed/blocked/stopped SHALL NOT 显示为 ready
- **AND** review 结论与 handoff 原因 SHALL 在所属轮次详情中表达，SHALL NOT 成为独立节点或其他轮次的结论

#### Scenario: 普通 Session 不显示节点线

- **WHEN** Human 打开属于该 Change 但未被 WorkRound 绑定的普通 Session（包括讨论 Session、独立 Session 或历史非绑定 Session）
- **THEN** Change 聊天工作区 SHALL NOT 展示 WorkRound 节点线、空进度或读取失败状态
- **AND** 该 Session SHALL 按普通聊天布局展示消息与输入区，SHALL NOT 因节点线缺席被显示为无 WorkRound、读取失败或 Ready
- **AND** 打开该 Session SHALL NOT 改变 WorkRound 阶段、当前节点、命令或 Session 选择
- **AND** Change 聊天工作区没有选中 WorkRound Session 时（包括新建草稿） SHALL NOT 展示空节点线

#### Scenario: 当前 identity 未匹配历史
- **WHEN** 当前轮次投影存在，但其 identity 不在可用轮次历史中
- **THEN** 节点线 SHALL 只展示真实历史节点，SHALL NOT 合成当前节点或把最后一个节点标为当前
- **AND** 节点详情 SHALL 保持各轮自己的结果、review 和 handoff；查看节点 SHALL 不创建轮次或 Session

#### Scenario: 自动推进暂停与轮次结论分开
- **WHEN** 自动推进暂停或停止，历史已有结算结果且当前轮次为空，或原因/outcome 为未知原值
- **THEN** 列表外控制标记及其同一只读详情 SHALL 保留真实暂停/停止原因；节点 SHALL 保留自身结果，不增加轮次或改作暂停结果
- **AND** 未知原值 SHALL 保持可读；没有历史时 SHALL 不制造节点线，读取和关闭详情 SHALL 不提交控制命令

### Requirement: 托管任务独立呈现人工启动临时名额

当阻塞组中的托管 Change 存在活动人工启动临时名额时，队列状态 SHALL 显示当前等待原因；人工启动暂停待继续或使实际工作数超出自动上限时，状态 SHALL 同时提示该人工名额。侧栏 SHALL 分开统计自动工作与人工启动。临时名额结束后，队列 SHALL 按当前托管关系与领域事实更新状态；接管和结算的条目退出队列；SHALL NOT 把名额结束显示为自动恢复。该事实 SHALL NOT 增加 WorkRound 摘要的第三个可见部分，也 SHALL NOT 恢复详情中的独立轮次段落、独立 Session 数量行或 worker/reviewer Session 行。

#### Scenario: 阻塞任务的人工启动事实
- **WHEN** 阻塞组中的托管 Change 存在活动人工启动临时名额
- **THEN** 队列 SHALL 显示具体等待原因，在暂停待继续或实际超额时同时说明人工启动，侧栏 SHALL 独立计数
- **AND** 人工启动 SHALL NOT 被显示为自动工作名额、新托管任务或已解除阻塞
- **AND** Rail SHALL 保持「轮次 · 状态」两段摘要，SHALL NOT 增加第三段或 worker/reviewer Session 行

#### Scenario: 人工启动结束保持真实结果
- **WHEN** 人工启动临时名额因 Ready、blocker、循环失败、Human 停止或终态结束
- **THEN** 活动任务 SHALL 按最新领域事实显示等待原因、在途操作或 Change 阶段，已结算任务 SHALL 退出当前队列
- **AND** SHALL NOT 显示为自动恢复托管推进或重新展开详情轮次段落
