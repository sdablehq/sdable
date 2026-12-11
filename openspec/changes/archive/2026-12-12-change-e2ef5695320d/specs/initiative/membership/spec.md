## MODIFIED Requirements

### Requirement: 专项拥有项目内当前成员依赖图

专项 SHALL 按稳定身份读写标题、目标和当前成员图。每个 Change 至多属于一个活动专项。Delete 将活动成员置为 Cancelled 时，SHALL 在同一项目事务中按现有成员移除规则解除其活动归属。

#### Scenario: 编辑成员与图

- **WHEN** 用户增删成员、调整直接前序或更名
- **THEN** 提交完整有效修改；缺失端点、循环或写入冲突返回具体依据。移出成员保留 Change 原阶段，并按剩余成员结算专项状态。

#### Scenario: 并发纳入

- **WHEN** 两个活动专项同时纳入同一 Change
- **THEN** 一个操作成功，另一操作返回现有专项；释放活动归属后可重新纳入。

#### Scenario: 删除活动专项成员

- **WHEN** Delete 最终提交活动专项成员的 Cancelled 状态
- **THEN** 当前成员图及活动归属查询与从同一成员图手动移除该成员的结果一致，保留既有专项历史版本。

#### Scenario: 解绑写入失败后重试

- **WHEN** Delete 最终事务中的解绑写入失败
- **THEN** 回滚本次 Cancelled 与专项关系变更，沿原删除请求重试；成功后重复结算得到原结果。

## ADDED Requirements

### Requirement: 正式专项按当前成员完成

正式专项 SHALL 保存唯一的 status，取值为 Active、Done、Abandoned。新建初始化为 Active，主动放弃转为 Abandoned。成员 Change 进入 Done 或当前成员集合生效时，专项 SHALL 在同一事务内按提交后的成员集合判断：Active 且至少有一个成员且当前成员全部 Done 时转为 Done。终态专项保留稳定身份、历史成员图及版本，专项详情可回读其状态。

#### Scenario: 最后一个成员完成或成员集合生效
- **WHEN** 最后一个未完成成员进入 Done，或创建、修订、纳入、移出、Delete 解绑使生效图只含 Done 成员
- **THEN** 同次提交专项 Done。尚有未完成成员或成员为空时专项保持 Active。提交失败回滚本次业务变更，沿原操作重试得到一次结果。

#### Scenario: 旧项目首次升级
- **WHEN** 项目从仅记录 abandoned 的版本升级
- **THEN** 已放弃专项为 Abandoned，其余按当前成员集合应用同一完成条件。第一次打开即可读到正确状态和原历史，重开结果一致。
