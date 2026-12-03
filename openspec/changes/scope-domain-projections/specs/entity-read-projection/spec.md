## ADDED Requirements

### Requirement: 领域投影由所属权威发布

系统 SHALL 以 Project、Session、Change、WorkRound、Evidence / Review、Managed Execution、Runtime / Preview、治理目录为读取与通知边界。SessionController SHALL 唯一提供 Session 事实访问；Board、Change 和 WorkRound blocker 回复 SHALL NOT 读取 Session Store。Coordinator SHALL 在自身边界内使用 SessionController，并仅向上提供当前 WorkRound 的展示或控制事实，SHALL NOT 暴露 Session 查询接口。Coordinator 的推进逻辑 SHALL 仅消费与其绑定轮次相关的 Turn 事实，并拥有 WorkRound 的推进与决议。Change SHALL 发布已提交的卡片摘要；Board SHALL 不订阅原始 Session 变化。治理目录 SHALL 分别按 OpenSpec 和 Principles 作用域读取与观察。证据、操作、运行态 SHALL 分别以所属实体或操作身份发布，界面缓存 SHALL NOT 成为业务权威。

#### Scenario: 跨领域读取使用所属入口

- **WHEN** Board、Change 或操作投影需要 Session 派生事实，或 Session 消费者需在同一 Project 快照内关联其他领域
- **THEN** Board 与 Change SHALL 只取得 Coordinator 投影；需要 Session 事实的 Coordinator 行为 SHALL 在自身边界内使用 SessionController
- **AND** 同快照消费者 SHALL 复用原 Project 读取事务；SessionController SHALL NOT 为此打开独立快照或加载完整 Session 历史

#### Scenario: 普通 Session 变化不触发其他领域读取
- **WHEN** Session 的消息或队列更新未改变绑定 WorkRound 所需的事实
- **THEN** 系统 SHALL 仅通知相关 Session 消费者
- **AND** SHALL NOT 唤醒 Coordinator 扫描项目或读取 Board

#### Scenario: 已提交的 Turn 活动通知

- **WHEN** Session 在持久提交后获得或失去活动 Turn
- **THEN** SessionController SHALL 发布一次活动变化，携带 ProjectId、SessionId、已有 Session 归属与新的活动状态
- **AND** Coordinator 观察入口 SHALL 按已有归属筛选；当前 WorkRound 的展示事实变化时由 Coordinator 发布，Change 消费该事实并发布对应卡片变化；其他归属和无归属 SHALL NOT 触发 Change 或 Board 读取
- **AND** 普通正文、阶段检查点和重复事实 SHALL NOT 触发活动通知
- **AND** 历史轮次的实际活动仍由 Change 停止命令处理；它 SHALL NOT 改变卡片或当前轮次状态、启动或推进 WorkRound，原释放与交接准入不变
- **AND** 纯活动不改变查询成员、排序或总数，也不触发项目级停止资格读取

#### Scenario: 轮次 blocker 决议后发布当前摘要

- **WHEN** Coordinator 提交当前 WorkRound 的 blocker 决议
- **THEN** Coordinator SHALL 按轮次发布已保存的 blocker 事实，并按 Project 和 Change 发布当前轮次摘要
- **AND** 轮次是否还有未决 blocker SHALL 独立于播放或暂停原因
- **AND** Rail SHALL 用当前轮次摘要更新可见的对应 Change 分组；Change SHALL 消费同一轮次事实发布对应卡片摘要
- **AND** 发布 SHALL 由 Host 领域所有者驱动；打开或关闭任何消费界面 SHALL NOT 改变其他界面的更新
- **AND** 重进界面 SHALL 从所属读取范围恢复已提交状态；重复决议命令 SHALL NOT 重新发布


#### Scenario: 执行进度和证据只更新消费范围
- **WHEN** 一个执行步骤或证据状态提交变化
- **THEN** 相关进度或验证区 SHALL 按原身份接收已提交变化
- **AND** 无关详情和 Board SHALL NOT 为该事实读取完整操作或证据材料

#### Scenario: 治理目录按可见消费者独立读取

- **WHEN** Human 打开 OpenSpec 或 Principles 导航，或者创建 Change、查看 Draft 的原则选项
- **THEN** 系统 SHALL 只读取当前消费者使用的治理目录，两个目录的请求、结果、失败和重试 SHALL 各自按所属 Project 隔离
- **AND** 读取和操作完成后的对账 SHALL 不扫描另一目录，普通 Board 与无治理目录需求的 Change 视图 SHALL 不触发目录读取
- **AND** Change 的 OpenSpec 文档和写入准入仍 SHALL 由各自的现有入口负责

#### Scenario: 工作轮次 Header 只读当前控制

- **WHEN** Human 查看 Change Header 或提交 WorkRound Play、Pause 或 Stop
- **THEN** Header SHALL 读取目标 Change 已提交的控制快照，Play 和 Pause 成功 SHALL 直接使用该命令返回的控制结果
- **AND** Header SHALL NOT 为控制状态加载 Session 或轮次历史。轮次历史只由正在显示进度的 Chat 按 Change 身份读取
- **AND** 控制通知 SHALL 不触发项目 Rail 宽读，原有播放、暂停、停止准入及失败语义 SHALL 保持

#### Scenario: 详情分支候选随编辑需求读取

- **WHEN** Human 查看普通 Change 详情，尚未编辑目标分支
- **THEN** 详情 SHALL 使用已保存的目标分支，SHALL NOT 为分支候选启动项目 Git 观察
- **AND** 创建、目标分支编辑及使用分支候选的项目工作区设置 SHALL 继续共享现有候选来源，该来源 SHALL 只枚举 refs，SHALL NOT 检查工作树状态

### Requirement: 订阅通知按消费者恢复已提交事实

发布 SHALL 在事实提交后携带作用域和精确身份。展示消费者 SHALL 使用带同步依据的有界快照和增量，合并重复或迟到事件；恢复 SHALL 仅对账当前消费范围。执行消费者 SHALL 将通知作为精确唤醒，由所属 owner 按持久事实决定下一步。漏通知、重复唤醒和恢复 SHALL NOT 使同一操作重复生效、重放业务命令或跨越既有启动准入。

#### Scenario: 界面漏通知与旧结果
- **WHEN** 当前投影的事件发生缺口、乱序或订阅重建
- **THEN** 系统 SHALL 以适用范围的最新有界快照对账
- **AND** 无关域的版本变化 SHALL NOT 触发补读

#### Scenario: 执行漏通知后按原身份恢复
- **WHEN** 某个已提交的 WorkRound 事实的通知丢失或重复
- **THEN** Coordinator SHALL 依据当前轮次的持久事实和原准入条件核对
- **AND** SHALL NOT 扫描无关历史或重复派发相同工作

#### Scenario: Board 与 Header 空闲时无周期对账
- **WHEN** Board 或 Running Change 的 Header 可见且无所属事实变化
- **THEN** Board 与 Header SHALL NOT 使用定时读取检查版本或控制状态
- **AND** 实际提交控制变更的 owner SHALL 发布精确的已提交状态，包括自动暂停和派发失败的暂停

### Requirement: Change 详情与操作观察分别读取

系统 SHALL 直接读取当前 Change 的详情，详情首开 SHALL NOT 先读取通用 Control 或历史 Action。变更通知 SHALL 按所属事实和可见区域影响读取；Turn 活动和仅工作轮次控制的通知 SHALL NOT 重读 Change 材料。当前执行的进度和恢复资格 SHALL 由受管操作的既有 owner 按原执行身份提供，沿用按步骤对账恢复契约。轮次控制由 Coordinator 提供；Change 详情 SHALL NOT 从 Session 活动推断其权威状态。候选、评审和证据仅在显示或执行需要时读取。通用 Change Control 命令、缓存与内部跨域快照 SHALL 移除。旧项目总览命令和全项目 Change 快照 SHALL 不可达；分区读取仍由各自 owner 提供。Change 拥有材料和生命周期标识；启动确认、返工准备、Accept 恢复、历史 Action 与托管各读取其直接需要的已提交事实。既有受管操作恢复仍按原执行身份和原步骤对账。

#### Scenario: 打开 Change 详情
- **WHEN** Human 打开已有 Change 的详情
- **THEN** 系统 SHALL 直接读取该 Change 的当前可见内容，SHALL NOT 先读取通用 Control
- **AND** 历史 Action 或执行回执 SHALL NOT 成为详情前置

#### Scenario: 活动通知与材料更新各自对账
- **WHEN** Session 或 Coordinator 发布 Turn 活动或仅轮次控制的变化
- **THEN** 详情的 Change 材料 SHALL NOT 重读
- **AND** 当该 Change 的正式材料发生变化，打开的详情 SHALL 按目标 Change 更新

#### Scenario: 操作进度独立于普通详情
- **WHEN** Human 发起或继续一个持久多步骤操作
- **THEN** 展示 SHALL 使用该操作既有的执行身份、已确认步骤与当前状态
- **AND** 中断或响应未知 SHALL 按原执行对账，SHALL NOT 重放普通 Action

#### Scenario: 操作入口按所属事实读取
- **WHEN** Human 打开启动确认、返工、验收恢复或一条历史操作
- **THEN** 入口 SHALL 从各操作 owner 读取本次需要的材料、资格或执行事实
- **AND** 旧通用 Control 命令与缓存 SHALL 不可达
- **AND** 原有准入、错误、结果未知和原操作恢复语义 SHALL 保持

#### Scenario: 证明材料只在相应内容可见时读取
- **WHEN** Human 打开 Change 详情且当前区域不展示证明材料
- **THEN** Change 基础读取 SHALL NOT 载入证据和评审正文
- **AND** 打开证明区后，系统 SHALL 按当前 Change 和 Attempt 读取证明材料；迟到结果 SHALL NOT 覆盖另一个 Change 或已变化的依据
- **AND** 等待验收时，当前依据的证明计数 SHALL 在已读取后跨详情页签保留；直接打开其他页签时 SHALL 等到证明区读取，不为计数预读正文

#### Scenario: 聊天在原始轮次展示当前 Ready 结果
- **WHEN** Human 查看与当前待验收 Change 关联的对话
- **THEN** 聊天 SHALL 使用当前已封存候选对应的执行结果，只在产生该结果的原始 Turn 上展示 Ready，即使该 Turn 与执行创建会话不同
- **AND** 聊天 SHALL NOT 触发 Change 详情、候选证明或评审正文的独立读取
- **AND** 仅在当前候选已有失败的验收计划时，系统 SHALL 复用既有验收 owner 的计划和副作用回执，判断该候选是否仍待人工验收

#### Scenario: 工作区按各自范围加载和更新
- **WHEN** 打开设置、OpenSpec、Principles、Change Preview、聊天或评审，或执行影响其中一处的操作
- **THEN** 系统 SHALL 只调用实际消费的 owner 读取，使用操作结果或所属通知更新
- **AND** 通用 Project surface 命令和跨域集合 SHALL NOT 有生产调用入口

### Requirement: 退役整组业务读取

运行入口 SHALL 按用途使用 Action、WorkRound、Evidence、Candidate 与 Gate 各自的读取与写入。系统 SHALL 移除把这些域一并加载的旧聚合及其生产入口。已登记的存储导入仍 SHALL 保持来源格式识别、原子提交和原有恢复契约。

#### Scenario: 业务入口只加载消费的领域

- **WHEN** 页面查询、事件发布或执行操作读取 Project 数据
- **THEN** 系统 SHALL 仅查询该用途需要的事实，SHALL NOT 触达整组业务快照

### Requirement: Project 数据库校验属于打开生命周期

Project 数据 owner SHALL 在打开连接时验证实际数据库格式、版本和归属。已验证的池化读连接在复用时 SHALL NOT 重读 SQL 版本和归属。数据库替换 SHALL 复用现有关闭栅栏、排空与文件身份保护，替换后打开的连接 SHALL 重新验证。

#### Scenario: 复用已验证的 Project 读连接

- **WHEN** Board 或其他消费者租用仍属于当前 Project 实例的已验证读连接
- **THEN** 租用 SHALL 增加零条版本和归属 SQL，查询仍从当前已提交数据读取

#### Scenario: 读连接打开或租用期间发生数据库替换

- **WHEN** 打开或租用连接的文件身份检查发现数据库已替换，或关闭栅栏已生效
- **THEN** 身份不符的连接 SHALL NOT 被交给读回调，关闭栅栏 SHALL 拒绝新租用并先排空已准入的读取
- **AND** 重新激活后打开的替换库 SHALL 验证版本、归属和结构
