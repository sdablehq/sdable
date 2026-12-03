## ADDED Requirements

### Requirement: 关联 Change 候选在分页前排除取消状态

既有 Authority 游标查询 SHALL 接受可选的排除 Stage，并在匹配计数、排序和分页之前执行该条件。关联 Change 选择器 SHALL 排除 Cancelled，同时保留 Done 和其他阶段；省略排除条件的现有查询 SHALL 保持原语义。游标与同范围并发查询身份 SHALL 包含排除条件。项目全量列表的页码查询 SHALL 继续拒绝混入 Stage 条件，包括排除条件。读取 SHALL 不修改生命周期或持久数据。

#### Scenario: 取消记录占据近期历史
- **WHEN** 项目包含大量 Cancelled 以及超过一页的非 Cancelled Change，选择器请求排除 Cancelled
- **THEN** Cancelled SHALL 不占据候选页或计数，所有非 Cancelled Change SHALL 可经有限页无重复无遗漏地访问
- **AND** Done SHALL 保持候选资格，未指定排除条件的查询 SHALL 仍可返回 Cancelled

#### Scenario: 排除条件与游标范围一致
- **WHEN** 调用者修改排除条件却沿用原游标，或将排除条件混入项目页码查询
- **THEN** Authority SHALL 明确拒绝该请求，不返回混合范围结果

#### Scenario: 候选取消后刷新
- **WHEN** 当前查询的候选变为 Cancelled 并导致旧游标失效
- **THEN** 旧游标 SHALL 明确失效，重新读取首页 SHALL 排除该记录并更新计数
