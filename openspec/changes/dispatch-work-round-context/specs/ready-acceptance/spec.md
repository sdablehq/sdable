## ADDED Requirements

### Requirement: 受管轮次按来源派发当轮及历史上下文

Host SHALL 为实际绑定的 worker 与 reviewer 派发 `context.workRound`，保留当前角色的承诺、权限和同级 Preview 投影，并按各原事实的身份提供历史。正式报送、结果适用性与 Ready 门禁沿用原 owner。

#### Scenario: 首轮及首次评审
- **WHEN** 首个 worker 或首次 reviewer 接收任务
- **THEN** 上下文提供所属轮次及已决定 blocker，缺少上次正式评审时省略 previousReview，未修订的承诺不播报冻结编号

#### Scenario: 跨轮次工作与决定恢复
- **WHEN** 同一 Change 在驳回、人工答复或旧轮次中断后派发新角色任务
- **THEN** 后续两个角色收到同 Change 的 handled 和 ignored 决定及来源；最近可用报告标注原轮次，待决定项不作为历史答复，实际交接原因及独有事项得到保留
- **AND** 正式评审及其失败项仅投递一次；只有已确认的实际修订提供替代的承诺和来源

#### Scenario: 复审比较精确材料
- **WHEN** 存在先前正式 Review 且本轮提交独立评审
- **THEN** 派发先前正式结果与源轮次、两个输入的 Evidence 增删和 Binding 增删改，以及已知的前后 Git 观察；历史不可得时省略对应字段；当前评审仍依据完整本轮材料

#### Scenario: 角色接单与内部恢复隔离
- **WHEN** 新 worker 接手或新 reviewer 首次获派已绑定的评审输入
- **THEN** WorkRound 在派发边界一次准备该角色的整份资料；首个 worker Turn 的持久接纳与已有 handoff 消费在同一事务提交
- **AND** worker 或 reviewer 的普通后续消息、中断与原 Session 续作由该角色处理，不重新选择或投递轮次资料；worker 仅在需要恢复时核对未知副作用

#### Scenario: 角色和重试隔离
- **WHEN** 普通 Session、委派任务或受管 Turn 的传输重试经过 Agent 输入边界
- **THEN** 仅实际受管角色获得本 Change 的轮次资料，同一输入传输重试使用同一已组装内容；没有据此生成新的权限或证明判断
