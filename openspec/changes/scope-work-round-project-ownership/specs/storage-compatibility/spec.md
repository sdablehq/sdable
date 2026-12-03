## ADDED Requirements

### Requirement: WorkRound 数据由 Project SQLite 的 owner 归属

轮次、提交、交接、播放状态和 blocker SHALL 归属于项目库 owner。库内约束和查询索引 SHALL 保留相应 WorkRound 身份与查询范围。

#### Scenario: 相邻版本移除 WorkRound 冗余项目列

- **WHEN** 存储执行器从已登记的相邻布局转换，且相关行属于源项目库 owner
- **THEN** SHALL 在同一事务移除冗余项目列、重建约束和索引并提交版本
- **AND** SHALL 保留业务记录、决定命令的唯一性和 worker/reviewer 的轮次归属
- **AND** 失败时 SHALL 保留来源布局与事实，重试从已提交版本继续
