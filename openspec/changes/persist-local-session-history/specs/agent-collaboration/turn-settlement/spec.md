## MODIFIED Requirements

### Requirement: 未持久化的 Turn 终态必须可对账

Host SHALL 将 Provider terminal response 的观察与 Turn 终态的持久提交视为两个步骤。Provider 已返回 `end_turn`、`cancelled` 或可分类失败，但 Turn 终态或中断结算无法写入 Conversation Store 时，Host SHALL 保留可对账的待结算事实，SHALL NOT 把该写入失败当作已经结算的中断。后续在没有 live Agent worker 的暂停、停止、Change 停止或清理，或应用重启时，Host SHALL 以既有 Interrupted/Unknown 语义收束该 Turn；只有能够证明精确 terminal result 时才 MAY 保留对应终态。收束 SHALL 保留已接收的可见内容、原始诊断和队列事实，SHALL NOT 自动重发 Provider 请求或伪造成功/取消。

#### Scenario: Provider 已结束但终态写入失败

- **WHEN** Provider 返回 `end_turn` 且 Host 收到匹配的 terminal response，但写入 Turn 终态或中断结算失败
- **THEN** Host SHALL 保留该 Turn 的待对账事实和实际诊断
- **AND** SHALL NOT 把“观察到中断”当作“终态已提交”，也不得自动重发同一请求
- **AND** 后续暂停、停止、Change 停止或清理，或应用重启 SHALL 能够收束该 Turn

#### Scenario: 无 live worker 的暂停或停止

- **WHEN** Session 的 Turn 仍非终态，但进程内没有该 Turn 的 live worker
- **THEN** Host SHALL 对账该 Turn，按可证明结果保留 Completed/Failed，或收为 Interrupted/Unknown
- **AND** 旧队列 SHALL 按既有停止语义保留并暂停自动续发
- **AND** 只有在对账完成或明确报告未确认后，操作才 SHALL 返回；SHALL NOT 仅暂停队列就声称 Turn 已结束
- **AND** Session SHALL 保持可显式重试，旧 Prompt SHALL NOT 自动重放

#### Scenario: 终态写入失败后重启

- **WHEN** Turn 在 Provider 派发后进入非终态，且 Host 在终态未持久化时重启
- **THEN** Host SHALL 从持久诊断、Turn 锚点及队列观察恢复，不能证明精确终态时保留 Unknown。已保存的普通正文可离线读回，未结束回复保留中断标识，不自动重发或推定成功。

#### Scenario: 对账写入仍不可用

- **WHEN** 没有 live worker 的 Turn 需要收束，但 Conversation Store 仍不可写
- **THEN** 暂停或停止操作 SHALL 返回可读的未确认或失败结果，并保留 Turn、队列和诊断
- **AND** SHALL NOT 报告该 Turn 已结算或该 Session 已停止
- **AND** 存储恢复后 SHALL 仍可通过原入口或重启对账收束
