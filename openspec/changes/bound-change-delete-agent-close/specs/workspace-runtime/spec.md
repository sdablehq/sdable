## MODIFIED Requirements

### Requirement: 终态工作区清理在使用者收束后执行并呈现真实子步骤

已授权的终态 Change 工作区清理 SHALL 由所属编排使用既有资源身份、写入排他、运行删除 receipt 和 Git worktree 合约执行。实际需要关闭的 Session 连接、Turn / 队列及 Attempt 运行资源 SHALL 在删除其使用的目录前确认收束，Delete／Remove 仅对 Session 关闭限时。独立 owner 可按依赖同时推进。普通 Preview stop SHALL 保留自己的范围，不删除 Change 工作区或因本合约自动关闭 Agent。

清理 SHALL 通过 managed-execution 的公共可选子步骤结构呈现实际资源关闭、核验、运行私有目录处理、绑定 / receipt 收尾及 Git worktree 清理。只在实际存在对应工作时接纳该子步骤；未执行、合法复用和历史证据缺失 SHALL 保留真实含义。父步骤成功 SHALL 由原删除 owner 确认后置条件及必要提交，不由展示列表或进程退出单独决定。Delete／Remove 的会话进度 SHALL 使用统一的 Agent 无关文案。

#### Scenario: 运行资源尚未结束时请求删除

- **WHEN** 终态清理范围中仍有使用工作区的已知 Session 或运行资源未确认结束
- **THEN** 除 Delete／Remove 的 Session 等待超时外，编排 SHALL 保留相关目录、原 owner 和清理进度，等待或返回明确未完成结果
- **AND** SHALL NOT 在其他必要资源未收束时，以外层调用结束或一个 Service 已 stopped 放行目录删除

#### Scenario: 多个独立 owner 中一项缓慢

- **WHEN** 清理需要关闭多个独立 owner，其中一项等待或失败
- **THEN** 其余无依赖阻碍的 owner SHALL 获得关闭与收尾机会，各自结果 SHALL 经公共子进度可读
- **AND** 受阻目录 SHALL 保留，整组成功 SHALL 依赖该操作范围内仍然适用的后置条件

#### Scenario: 目录处理耗时较长

- **WHEN** 私有运行目录删除或 Git worktree 操作持续执行
- **THEN** 公共进度 SHALL 标明实际对象、当前子步骤、已知耗时和原有停止 / 诊断入口
- **AND** 无细粒度生产者时 SHALL 如实显示等待中的实际操作，不用假百分比、页面计时器或轮询重放业务

#### Scenario: 会话清除期间读取已保存的证明复核

- **WHEN** Delete／Remove 已清除所属 Change 的 Session，但原清理请求尚未完成
- **THEN** Session 清除及对应步骤回执 SHALL 同一项目事务提交。复核目录 SHALL 使用同一快照确认回执并读取已保存的 Review，保留正式结论及原适用性规则，不将已清除的会话显示为活动，也不合成 Turn 时间
- **AND** 事务失败 SHALL 保留 Session 和原步骤进度，使同一请求可以重试。未确认会话清除时，意外缺失的 Session 仍 SHALL 按读取失败处理。其他 Change 的 Session 与 Review 不受影响

#### Scenario: 删除部分完成后明确恢复

- **WHEN** 已确认资源结束或 Delete／Remove 已提交会话停用，并且某些目录或绑定处理完成，后续删除或提交失败后 Human 明确恢复
- **THEN** 原 owner SHALL 依据精确 receipt 与后置条件继续剩余步骤，不重启资源或重复已完成的业务效果
- **AND** 独立 Evidence、正式历史、共享 Bundle / 缓存、其他 Change 及新代次 SHALL 不被纳入清理

## ADDED Requirements

### Requirement: Delete 与 Remove 对所属 Session 共用有界关闭预算

Delete／Remove SHALL 向所属连接发出正常关闭请求，对所有 Agent 使用同一个两秒观察预算。在预算内未确认关闭且没有明确连接错误时，SessionController SHALL 结算或撤销本地 Turn、暂停队列并停用该 Session，再继续原删除计划。迟到结果 SHALL NOT 恢复 Session 活动或写回已清除的数据。原连接 owner SHALL 保留真实关闭责任，SHALL NOT 因删除继续而声明进程已退出或自动强杀。明确连接错误、其他本地清理错误 SHALL 继续使用原计划记录和重试。此规则 SHALL NOT 放宽 Accept、普通 Stop、Project stop 或 App exit 的确认条件。

#### Scenario: Delete 或 Remove 的 Agent 对关闭无响应

- **WHEN** Delete／Remove 已请求正常关闭，且某个所属连接在共享的两秒预算内仍未确认关闭
- **THEN** 系统 SHALL 在本地停用所删 Change 的 Session，撤销其旧 Turn 的写入许可，并继续剩余清理
- **AND** 迟到响应 SHALL NOT 恢复已停用活动或已清除数据，原 owner 的关闭结果 SHALL 保持真实，其他 Change SHALL 保持其会话活动
