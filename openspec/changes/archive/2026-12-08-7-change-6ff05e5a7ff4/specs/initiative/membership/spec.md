## MODIFIED Requirements

### Requirement: 专项拥有项目内当前成员依赖图

专项 SHALL 按稳定身份读写标题、目标和当前成员图。每个 Change 至多属于一个活动专项。Delete 将活动成员置为 Cancelled 时，SHALL 在同一项目事务中按现有成员移除规则解除其活动归属。

#### Scenario: 编辑成员与图

- **WHEN** 用户增删成员、调整直接前序或更名
- **THEN** 提交完整有效修改；缺失端点、循环或写入冲突返回具体依据。移出成员只更新专项关系。

#### Scenario: 并发纳入

- **WHEN** 两个活动专项同时纳入同一 Change
- **THEN** 一个操作成功，另一操作返回现有专项；释放活动归属后可重新纳入。

#### Scenario: 删除活动专项成员

- **WHEN** Delete 最终提交活动专项成员的 Cancelled 状态
- **THEN** 当前成员图及活动归属查询与从同一成员图手动移除该成员的结果一致，保留既有专项历史版本。

#### Scenario: 解绑写入失败后重试

- **WHEN** Delete 最终事务中的解绑写入失败
- **THEN** 回滚本次 Cancelled 与专项关系变更，沿原删除请求重试；成功后重复结算得到原结果。
