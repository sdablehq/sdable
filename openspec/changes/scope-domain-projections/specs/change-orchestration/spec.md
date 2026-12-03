## MODIFIED Requirements

### Requirement: 托管按原操作身份对账并在重启后暂停

每次托管请求 SHALL 先持久保存任务、名额与原操作关联，再由原 owner 执行；原 owner 的受理、成功、失败和未知 SHALL 分别记录。通知只作为重新读取已提交事实的提示，丢失、重复或乱序通知 SHALL 不产生重复操作或错误转组。托管 SHALL 复用已有命令和结果回读，未知结果不能当作未执行重发。已知失败仅由明确重试或新的适用事实继续，不能每次后台刷新都重复失败命令。

Project 关闭或 Host 重启后，托管 SHALL 保留配置、标记、任务、授权历史和现行操作关联，以暂停状态回读。退役的 Advance、Continue 仅保留历史记录。项目正常激活、领域恢复和原操作对账成功后，用户明确 play 才可发起新的托管自动操作；旧失败或未决 Accept SHALL 继续沿原明确恢复路径处理。WorkRound 的重启暂停与 Human play 由 managed-execution 的 WorkRound 控制决定；托管暂停 SHALL NOT 阻止用户主动 play WorkRound 或继续已成立的人工启动临时名额。托管数据或恢复读取失败 SHALL 保留现场并暂停该编排，不能以空队列覆盖或扩大为其他健康人工能力的停用。

#### Scenario: 原操作成功但编排未收到响应
- **WHEN** 原运行或验收命令已持久成功，而编排响应丢失或自身结算写入失败
- **THEN** 编排 SHALL 按原操作身份回读并补齐自身状态，不再次运行或集成
- **AND** 原领域成功 SHALL 不被编排失败改判失败

#### Scenario: 持久请求尚未派发便中断
- **WHEN** 编排已占名额并记录请求，但在能够证明原操作是否受理前中断
- **THEN** 重启后 SHALL 保留名额并对账；只有原 owner 能证明未受理或已结算时才可调整
- **AND** 用户恢复托管 SHALL 不授权重放效果未知的请求

#### Scenario: 重启不自动恢复推进
- **WHEN** Host 重启或 Project 重新打开
- **THEN** 托管 SHALL 显示暂停及真实任务结果；打开页面或配置仍存在 SHALL 不自动启动 Agent 或 Accept
- **AND** 已完成 Done SHALL 可回读结算，未完成效果 SHALL 保留原恢复入口

#### Scenario: 重启保留人工启动临时名额
- **WHEN** Host 重启时存在活动的人工启动临时名额
- **THEN** 托管 SHALL 保留该事实并显示为暂停待继续，SHALL NOT 重复创建名额或自动创建 Turn
- **AND** 用户明确 play WorkRound 后 SHALL 继续同一操作；循环已结束的 SHALL 按原结算事实收束

#### Scenario: 共享故障停止新请求
- **WHEN** 项目不再可用、托管持久化失败或共享执行依赖无法使用
- **THEN** 托管 SHALL 暂停相关新请求并显示原结构化原因，仍接收已受理操作的结算
- **AND** 原 domain 的查询、恢复与其他健康人工能力 SHALL 继续按自身准入工作

#### Scenario: 项目打开时解除退役操作的活动关联
- **WHEN** 项目打开且活动托管任务仍引用旧 Advance 或 Continue 操作
- **THEN** 托管 SHALL 在保存重启暂停的同一事务中解除该活动关联，保留任务、原操作记录及既有结果
- **AND** SHALL NOT 为退役操作读取 Session、补写结果或派发工作；现行 Start、Accept 及人工启动按各自既有规则恢复

## ADDED Requirements

### Requirement: 托管候选与活动队列按自身范围读取和订阅

托管候选 SHALL 使用独立查询。候选为有已保存内容且已标记准备、尚未被该标记接纳的 Draft，以及尚无活动托管关系的 Running 或 Ready。查询 SHALL 不受 Board 的时间范围、分页和可见身份影响，只读取展示、确定性排序及提交既有接纳命令所需的字段。Running 与 Ready 仍 SHALL 由 Human 显式托付。

#### Scenario: 候选查询独立于 Board
- **WHEN** 打开托管候选或初始化托管调度
- **THEN** 候选 SHALL 由一次专用读取获得，不加载 Board 卡片、Session、完整 Change 材料或终态 Change
- **AND** Draft 自动接纳保持既有创建顺序及写入时准入检查

#### Scenario: 初始化期间保存准备标记
- **WHEN** Board 和托管初始化期间 Human 保存 Draft 准备标记
- **THEN** Change SHALL 保存并发布该标记，托管 SHALL 通过初始化快照或后续精确通知获得标记
- **AND** 单卡控件 SHALL 仅等待自身标记的已知状态，Board 和 Session Rail SHALL 不等待托管队列恢复

#### Scenario: 活动队列只观察相关身份
- **WHEN** 项目已加载托管配置、活动关系和待结算操作后，某个 Change 或其 Coordinator 提交相关事实
- **THEN** 托管 SHALL 仅观察该身份需要的领域事实
- **AND** 普通 Session 活动 SHALL NOT 触发全队列读取，托管 SHALL 按项目摘要或单 Change 身份发布自身变化

#### Scenario: 单任务命令只读写所属记录
- **WHEN** 托管持久化指定任务的接管、验收接纳或人工启动，或仅更新项目暂停或授权
- **THEN** owner SHALL 在原写事务中读取目标身份的任务与所需操作或项目配置，并只保存实际改变的配置、任务及操作
- **AND** 调度需要跨任务计算名额时 SHALL 保留统一的容量与转组规则，只保存实际变化的记录
- **AND** 原操作的重复结算 SHALL 保留其结果，不重写无关任务、操作或配置
