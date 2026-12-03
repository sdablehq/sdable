## MODIFIED Requirements

### Requirement: 用户显式托付非 Draft Change 进入托管

用户 SHALL 能将本项目处于 Running 或 Ready 的非 Draft Change 显式托付为托管任务。托付 SHALL 只能由明确 Human 操作发起；Agent、通知、聊天、打标、打开页面或后台刷新 SHALL NOT 代替托付。Draft SHALL 继续只通过“已准备好”标记和既有接纳规则进入托管。

托付 SHALL 建立一条活动托管任务，占用一个工作名额，并记录来源是人工托付还是再次托付。托付 SHALL NOT 重启、打断或伪装接管已经在进行的 Agent Turn、Accept、Git 或审查操作；它只改变之后由托管发起的请求。加入队列 SHALL 独立于自动执行的暂停状态与委托；人工托付 SHALL NOT 开启或恢复自动托管，也不得创建或变更执行委托。自动启动及验收仍 SHALL 服从既有暂停与委托准入。托付前，该 Change 的人工操作只受原领域准入约束；托付后，该任务计入托管容量，后续自动执行按既有准入决定。

Running Change 被托付后，托管 SHALL 观察其真实阶段，不创建新的 Agent Turn。任务变为 Ready 且不存在未处理 Human-only blocker 时，托管 SHALL 在未暂停、既有委托、原 CR、必要 Gate 和验收资格满足时通过原验收入口提交自动验收；因空闲 Running 而产生的等待明确继续状态 SHALL NOT 阻止该 Ready 验收。Ready Change 被托付后 SHALL 按同一条件进入自动验收资格。

同一 Change SHALL 最多有一个活动托管任务。已有活动任务时，重复托付 SHALL 返回现有任务或明确拒绝，不重复占用名额。已接管或已结算的 Change 再次托付 SHALL 新建任务并保留旧任务与操作历史，不复活旧任务。工作名额已满、背压、存在优先接续、目标为 Done 或 Cancelled、目标为 Draft 或已有活动任务时，托付 SHALL 被拒绝且不改变 Change、任务、容量或操作事实。托付失败 SHALL 显示原诊断；重启 SHALL 保留任务、来源和历史，并按托管暂停规则恢复。

#### Scenario: 托付正在执行的人工 Running Change
- **WHEN** 用户托付一个正在执行 Agent Turn 的 Running Change，且工作名额可用
- **THEN** 系统 SHALL 建立托管任务并占用一个工作名额
- **AND** SHALL 不停止、重启或重新派发当前 Agent Turn，也不把既有执行结果标成托管启动
- **AND** 任务 SHALL 在变为 Ready 且没有 Human-only blocker 时，按自动执行的既有准入进入验收

#### Scenario: 托付空闲 Running 后变为 Ready
- **WHEN** 用户托付一个当前空闲的 Running Change，该 Change 之后变为 Ready
- **THEN** 托管 SHALL 清除因等待明确继续而产生的阻塞状态，并按既有条件进入自动验收
- **AND** 系统 SHALL NOT 为清除该状态创建新的 Agent Turn

#### Scenario: 托付 Ready Change
- **WHEN** 用户托付一个没有活动托管任务的 Ready Change，且工作名额可用
- **THEN** 任务 SHALL 在未暂停、既有委托、原 CR、必要 Gate 和验收资格满足时提交自动验收
- **AND** 任何未处理 Human-only blocker SHALL 继续阻止自动 Accept，但保留 Ready 与人工验收入口

#### Scenario: 暂停时人工托付独立于自动执行
- **WHEN** 用户显式托付符合队列准入的 Running 或 Ready Change，且托管暂停或尚未授予自动执行委托
- **THEN** 系统 SHALL 保存该任务并计入工作名额，同时保留暂停状态和已有委托事实
- **AND** SHALL NOT 因托付启动自动操作；后续自动操作 SHALL 继续遵守 play、委托及原领域准入

#### Scenario: 再次托付已接管 Change
- **WHEN** 用户托付一个此前已接管或已结算、但仍处于 Running 或 Ready 的 Change
- **THEN** 系统 SHALL 新建活动任务并保留旧任务、操作关联和接管历史
- **AND** 旧任务 SHALL NOT 被复活，名额 SHALL 只按新的活动任务计算一次

#### Scenario: 容量或状态不满足时拒绝
- **WHEN** 工作名额已满、背压、存在优先接续，或目标为 Draft、Done、Cancelled 或已有活动任务
- **THEN** 托付 SHALL 被拒绝并返回具体原因
- **AND** Change 阶段、任务、操作、容量或既有历史 SHALL 保持不变

#### Scenario: 重复托付与并发
- **WHEN** 同一 Change 的托付请求被重复提交，或多个请求同时观察到同一个空闲名额
- **THEN** 系统 SHALL 最多建立一个活动任务，并保持工作占用不超过配置值
- **AND** 重复请求 SHALL 返回现有结果或明确拒绝，不重复占用名额或重复派发

#### Scenario: 重启后保留托付
- **WHEN** 托付后 Host 重启或 Project 重新打开
- **THEN** 任务、来源、阶段观察和原操作关联 SHALL 可恢复读取
- **AND** 托管 SHALL 仍以暂停状态回读，只有用户明确 play 后才可继续自动验收
