## ADDED Requirements

### Requirement: 轮次活动摘要反映实际 Turn

WorkRound 活动摘要 SHALL 依据当前角色绑定的非终态 Turn 显示工作中；playing 与未关闭只表达工作流控制和轮次结果，不能作为 Turn 活动证明。

#### Scenario: 角色的 Turn 已结束而轮次仍未关闭

- **WHEN** 当前 worker 或 reviewer 的 Turn 已结束，且轮次仍 playing、尚未关闭
- **THEN** 摘要 SHALL NOT 把该角色显示为正在执行
