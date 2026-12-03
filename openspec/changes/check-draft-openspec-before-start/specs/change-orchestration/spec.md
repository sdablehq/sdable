## MODIFIED Requirements

### Requirement: 工作组与阻塞组共同约束托管在途任务

每个托管任务 SHALL 引用一个 Change，并在工作组或阻塞组中占一个名额。同一任务的多个 Session、审查或多个 blocker SHALL 不重复计数。工作组 SHALL 覆盖启动准备、实施、独立审查、等待验收、Git 准备、Accept 及必要收尾。真正等待人工且不存在仍活动或结果未知的实施、审查、启动或验收操作时，任务才 SHALL 转入阻塞组。

托管自动调度的工作组占用 SHALL NOT 超过配置的工作名额。Human 显式启动的临时工作名额 SHALL 与自动工作名额分开统计：它 SHALL NOT 让托管自动调度超过 workLimit，但 SHALL 允许实际运行数超过 workLimit；系统 SHALL 在界面同时显示自动占用和人工启动数。每个 Change SHALL 最多一个活动临时名额；同一启动命令重试 SHALL 返回同一事实。临时名额 SHALL 保留该任务的容量归属和托管身份；当前等待原因 SHALL 按已提交领域事实投影，也 SHALL NOT 被当作自动工作名额释放或用于接纳新 Draft。

阻塞组有空位时 SHALL 原子转组并释放一个工作名额。阻塞组满时，新阻塞项 SHALL 留占工作名额；系统 SHALL 暂停拉入新 Draft，并显示具体待处理项。已受理任务的进展、可验收结果和释放名额所需的收尾 SHALL 可以继续。B=0 SHALL 表示所有阻塞均留占工作名额并停止拉新。拥有活动临时名额的任务 SHALL NOT 被视为静止阻塞项参与分组交换、释放名额或补位；临时名额结束后 SHALL 按当前领域事实重新计算分组和等待原因。闲置的 Preview 不单独扩大工作组计数；其真实资源冲突仍由所属操作检查。

托管 Draft 首次启动 SHALL 从原启动结果回读 OpenSpec 检查。「需要修订」SHALL 在该任务的历史操作详情中保留原检查结论，允许打开该 Change 进入既有 Definition 修订路径；SHALL NOT 作为通用托管故障提示。「检查失败」SHALL 在历史详情中继续保留原故障和检查结论。当前行 SHALL 按领域事实显示等待及处理入口，SHALL NOT 将历史检查结论当作当前问题。对已知已结算的启动阻塞，托管 SHALL 继续应用既有工作组、阻塞组和补位规则；仍未知的操作 SHALL 沿原对账路径保留名额。托管 SHALL NOT 因刷新、play 或同一准备标记自动重放已结算的启动。

#### Scenario: 阻塞后补位
- **WHEN** 工作任务已停止实际工作且等待人工，阻塞组尚有空位
- **THEN** 系统 SHALL 将该任务移入阻塞组并释放工作名额，再按序补入一个符合条件的 Draft
- **AND** 拥有活动临时名额的任务 SHALL NOT 被当作已停止实际工作

#### Scenario: 阻塞组满后的背压
- **WHEN** 阻塞组已满，工作组又有任务停止工作并等待人工
- **THEN** 新阻塞任务 SHALL 保持工作组占用，系统 SHALL 停止拉新
- **AND** 其他已接纳任务 SHALL 仍能完成既有工作及适用的自动验收，不能因背压永久堵住完成路径

#### Scenario: 操作结果未知不能释放名额
- **WHEN** 一个 Agent、启动、审查、Git 或 Accept 操作尚未证明结算，或原请求结果未知
- **THEN** 任务 SHALL 继续占工作名额，并显示待核对的原操作，不能仅因超时、工具返回或界面关闭转入阻塞组

#### Scenario: 任务完成后释放
- **WHEN** Core 已确认 Done，或明确取消、删除、交还人工已经完成，并且该任务的托管在途操作均已结算
- **THEN** 编排 SHALL 结算原任务并释放名额，保留实际原因与原操作关联
- **AND** Git 已合入但关闭或清理未完成 SHALL 不单独被记为任务完成

#### Scenario: 人工启动超过自动工作名额
- **WHEN** 阻塞组中的托管 Change 获得 Human 显式启动的临时名额，自动工作名额已满
- **THEN** 实际运行 SHALL 允许超过 workLimit，界面 SHALL 显示自动占用和人工启动数
- **AND** 托管自动调度 SHALL NOT 因此超过 workLimit，SHALL NOT 用该临时名额接纳新 Draft
- **AND** 该任务 SHALL 保持临时名额的容量归属和托管身份，当前等待原因 SHALL 按领域事实更新

#### Scenario: 临时名额结束恢复原事实
- **WHEN** 临时名额因 Ready、blocker、失败、Human 停止或终态结束
- **THEN** 任务 SHALL 按当前领域事实重新计算分组和等待原因
- **AND** 托管 SHALL 按当前授权、暂停和领域资格决定后续验收，SHALL NOT 因名额结束创建 Turn

#### Scenario: 托管启动需要修订时按原容量结算

- **WHEN** 已接纳的托管 Draft 启动检查结算为「需要修订」
- **THEN** 托管 SHALL 在原任务的历史操作详情中保留该结论和具体检查详情，并提供对应 Change 入口，且 Change 保持 Draft
- **AND** 阻塞组有空位时 SHALL 转组并按原顺序补位；无法转组时 SHALL 保留工作占用与原背压规则
- **AND** 刷新、play 或同一标记 SHALL NOT 重发该启动，也不产生通用托管故障提示
