## ADDED Requirements

### Requirement: 托管后台执行与驱动按原操作交接结算

托管启动、Prepare Accept 或 Accept 已由后台 worker 接手时，驱动 SHALL 等待该 worker 交还同一操作的结算权，并继续观察和对账其他任务。交还后，驱动 SHALL 按原操作 ID 回读已提交的编排回执，仅对仍未结算的操作按原 owner 事实继续对账。终态回执 SHALL 保留原状态和结果。

#### Scenario: 活动 worker 持有同一操作的结算权

- **WHEN** 托管驱动观察到由活动 worker 持有的操作及其原领域状态
- **THEN** 驱动 SHALL 不结算该操作，并 SHALL 能继续对账其他未由该 worker 持有的操作

#### Scenario: worker 结算后驱动持有旧快照

- **WHEN** worker 已结算并交还操作，而驱动仍持有该操作的未结算快照
- **THEN** 驱动 SHALL 回读并保留已提交的终态结果，不提交由旧快照推导的第二次结算

#### Scenario: 无活动 worker 时原操作仍未结算

- **WHEN** worker 退出或 Host 重启后，原操作仍无终态回执
- **THEN** 驱动 SHALL 按原 ID 和现有 owner 回读规则继续对账，不重派原操作
