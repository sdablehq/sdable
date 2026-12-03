# Effect 恢复检查的责任边界

## 问题归集

| 现象与触发条件 | 证据 | 根因与 owner | 受影响路径 |
| --- | --- | --- | --- |
| 正常结算后重新准备 Project，被报为退役协议 | 当前项目只读检查：两个退役条件均为 0；5 条当前 Effect 为 Settled，而原 Prepare 响应仍为 Prepared，change_id 相同 | Core Authority lifecycle 将幂等响应快照误当作 Effect 当前状态 | Project 与 Change 范围的 Effect；成功、失败及 Accept 结算后的重启 |
| 错误提示要求对正常数据离线转换 | 三个不同检查共用同一拒绝分支 | 同一错误准入条件；不需要转换业务数据 | Host projectPreparation 原样传播该错误 |

## 统一修法

`prepare_effect_with_scope` 在同一事务保存初始 Effect 与命令响应，`settle_effect` 在后续事务保存当前结果。命令回执负责精确重放原响应；`effect_receipts` 负责当前状态和恢复。两份记录的可变字段不同是正常生命周期，不是来源格式证据。

移除 `validate_current_effect_protocol` 中跨两表比较 state/result/change_id 的遗留一致性门禁。继续精确拒绝 `allocate-worktree|`、`openspec-new-change|` 和 `adoptBaseline`；保留现有 schema、Project 归属、命令指纹、事务与 writer fence。此次不新增跨表审计或第二转换机制，不承诺外部任意改写数据库后的自动修复。

无需修改 Effect producer、命令重放、Host 或持久数据。恢复仍先通过协议检查，再失效旧 lease 并围栏活跃 Change；不会重放已完成的外部 Effect。

## 实施与验证

先记录 delta 和 coverage，再通过生产 Repository 接口复现失败；随后仅移除错误门禁。使用 Project/Change 两种范围及 Settled/Failed 两种结果，验证原响应重放、当前状态保持、旧 lease 失效与重复重启。通过真实 SQLite 临时触发器验证结算写入失败时整体回滚，并在移除故障后重试结算与恢复。继续执行退役协议拒绝和既有重启测试。

真实用户数据库只读核对，不替换、不清理、不转换。原生 App 与真实 Agent 的恢复验证单独记录；未执行时不声称通过。
