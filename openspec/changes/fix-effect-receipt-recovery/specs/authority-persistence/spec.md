## MODIFIED Requirements

### Requirement: Authority 命令和回执原子提交

系统 SHALL 在数据库事务中校验命令指纹、所属关系和 expected revision，提交业务事实及幂等回执。失败 SHALL NOT 暴露部分写入；Git、Agent 和进程操作 SHALL 位于事务外，继续通过既有围栏与回执恢复。Effect 的 Prepare 命令回执 SHALL 保存原命令响应；后续结算 SHALL 由 Effect 当前记录保存，SHALL NOT 为使两者的可变状态相等而改写原响应。

#### Scenario: 重复或过期命令

- **WHEN** 命令重试或携带过期 revision
- **THEN** 相同请求 SHALL 重放既有结果，不同参数或过期修改 SHALL 被拒绝

#### Scenario: 提交失败

- **WHEN** 一次多记录修改在提交前失败
- **THEN** 系统 SHALL 保留之前的全部已提交事实

#### Scenario: SQLite 不进入文件回滚

- **WHEN** 跨存储文件回滚收到 SQLite 数据库路径或内容
- **THEN** 系统 SHALL 在任何写入前拒绝，SHALL NOT 用主文件覆盖模拟数据库回滚

#### Scenario: Effect 结算保留原命令响应

- **WHEN** 当前协议的 Project 或 Change Effect 从 Prepared 结算为 Settled 或 Failed
- **THEN** 当前 Effect SHALL 保存结算结果，Prepare 命令 SHALL 继续重放原 Prepared 响应
- **AND** 重放 SHALL NOT 覆盖当前 Effect 或重复执行外部副作用

#### Scenario: Effect 结算写入失败后重试

- **WHEN** Effect 结算事务的持久写入失败，随后故障消除并重试
- **THEN** 失败 SHALL 保留先前 Effect 状态与原命令响应，重试 SHALL 提交唯一当前结算结果
- **AND** 重启 SHALL 保留成功重试后的结算事实及原响应

### Requirement: Authority 导入与恢复分离

系统 SHALL 支持显式一次性导入 authority.json，保留旧身份、集合顺序、内容、时间、关联及历史回执，在回读校验后发布完整 SQLite。结构导入 SHALL NOT 执行生命周期恢复或修改源文件；正式切换后 SHALL NOT 双写或回退 JSON。正常恢复 SHALL 区分当前 Effect 状态与历史命令响应，不将正常结算造成的状态或结果差异判为退役协议；已退役的 Effect 和 Accept 协议 SHALL 继续明确拒绝且保留原件。

#### Scenario: 导入中断或数据冲突

- **WHEN** 导入被中断或无法证明关系一致
- **THEN** 系统 SHALL 保留原始数据并拒绝发布不完整数据库，报告可定位的问题

#### Scenario: 完成导入后重启

- **WHEN** 完整数据库已发布而应用重新启动
- **THEN** 系统 SHALL 避免重复导入，并按现有规则执行 lease 失效和中断执行恢复

#### Scenario: 当前 Effect 结算后正常重启

- **WHEN** 当前格式数据库包含已成功或失败结算的 Effect，且原 Prepare 命令响应仍为 Prepared
- **THEN** 正常启动恢复 SHALL 接纳该数据，失效旧 writer lease，并保留当前 Effect 结果与原命令响应
- **AND** 再次重启 SHALL NOT 重写这些事实或要求离线转换

#### Scenario: 退役 Effect 协议仍被拒绝

- **WHEN** 项目包含已退役的 allocate-worktree 或 openspec-new-change Effect 描述，或旧 adoptBaseline Accept 步骤
- **THEN** 恢复 SHALL 明确拒绝并保留原记录，SHALL NOT 静默清理、转换或执行这些协议
