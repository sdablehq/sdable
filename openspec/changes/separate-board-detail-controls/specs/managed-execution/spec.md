## ADDED Requirements

### Requirement: 普通再次运行入口不再存在

系统 SHALL NOT 提供用户可见的普通再次运行入口、按钮、菜单或快捷动作。Running Change 的普通空闲推进、启动恢复与工作区恢复 SHALL 只通过同一个 Coordinator play/stop 控制进入；恢复仍由 Host 拥有并在需要时展示既有确认。内部启动、错误与步骤路径 MAY 继续复用既有 Resume 身份与实现，但 SHALL NOT 重新暴露独立再次运行入口或建立第二套运行许可。

#### Scenario: Board 与 Detail 无再次运行

- **WHEN** Human 查看 Board card 或 Change Detail Header
- **THEN** 两处 SHALL NOT 展示普通再次运行按钮、菜单或等价快捷动作
- **AND** Running 只展示 Coordinator play/stop；恢复条件成立时由该控制进入既有恢复边界

#### Scenario: 内部恢复复用不构成入口

- **WHEN** Host 为启动恢复或工作区恢复复用既有 Resume 身份或启动实现
- **THEN** 该复用 SHALL NOT 重新暴露普通再次运行入口、持久运行许可或跳过恢复确认
- **AND** 原有恢复材料、失败、资源归属与 Human 确认边界 SHALL 保持不变

### Requirement: Running Play 的恢复与独立 Session 边界

Running Play SHALL 只处理当前 WorkRound 及其执行基础（Attempt、Workspace、运行选择、启动恢复、工作区恢复）。恢复触发 SHALL 只来自 Change Runtime 的 recoverableStartup、workspaceRecoveryRequired 或既有恢复准入；普通 Session 的失败、不可恢复、Provider 不可用或未处理 Human 交互 SHALL NOT 触发恢复，也 SHALL NOT 阻止 Play。普通 Session 的未处理交互 SHALL 只在其所属 Session 行显示，SHALL NOT 进入 Change 级 attention 或 Human gate；当前 WorkRound worker/reviewer 的未处理交互 SHALL 阻止自动推进并显示查看待处理项。普通 Session 实际持有 Workspace 写入或资源占用时，Play SHALL 返回具体 blocked 原因，SHALL NOT 进入恢复、自动重试或静默忽略；冲突解除后可再次 Play。恢复确认取消 SHALL 不改变 WorkRound 状态；恢复失败 SHALL 保留真实诊断并停止本次尝试，SHALL NOT 自动重试或循环；Change 级恢复不可完成时 SHALL 显示持久 blocker、诊断和取消入口。普通再次运行 SHALL 不存在。

#### Scenario: 独立 Session 交互不阻止 Play

- **WHEN** 普通 Session 存在未处理 Human 交互，而当前 WorkRound、Workspace 和运行基础健康
- **THEN** Play SHALL 可继续推进 WorkRound
- **AND** 该交互 SHALL 只在该 Session 行显示，不进入 Change 级 attention 或 Human gate
- **AND** SHALL NOT 触发恢复

#### Scenario: 当前 WorkRound 交互阻止 Play

- **WHEN** 当前 WorkRound worker/reviewer 存在未处理 Human 交互
- **THEN** Play SHALL 被该 WorkRound 的 Human gate 阻止并显示查看待处理项
- **AND** SHALL NOT 将其解释为启动恢复或工作区恢复

#### Scenario: 独立 Session 失败不阻止 Play

- **WHEN** 普通 Session 失败、不可恢复或 Provider 不可用，而当前 WorkRound 与执行基础健康
- **THEN** Play SHALL 继续推进 WorkRound，SHALL NOT 触发恢复或进入错误重试循环
- **AND** 该失败 SHALL 只影响其所属 Session 的展示与操作

#### Scenario: 独立 Session 占用返回 blocked

- **WHEN** 普通 Session 持有 Workspace 写入或资源占用，Play 尝试启动或继续 WorkRound
- **THEN** Host SHALL 返回具体 blocked 原因
- **AND** SHALL NOT 进入恢复、自动重试或静默抢占
- **AND** 冲突解除后再次 Play SHALL 重新按真实条件准入

#### Scenario: 恢复取消不改状态

- **WHEN** Human 取消启动恢复或工作区恢复确认
- **THEN** WorkRound 状态、暂停原因和 Workspace SHALL 保持不变
- **AND** SHALL NOT 自动重试或把取消解释为恢复成功

#### Scenario: 恢复失败不循环

- **WHEN** 启动恢复或工作区恢复失败
- **THEN** 系统 SHALL 保留真实诊断并停止本次尝试
- **AND** 后续 Play SHALL 重新读取权威事实，SHALL NOT 自动重试或无限循环

#### Scenario: 不可恢复显示持久 blocker

- **WHEN** Change 级启动恢复或工作区恢复无法完成
- **THEN** 系统 SHALL 显示持久 blocker、诊断和取消入口
- **AND** SHALL NOT 以重复恢复尝试或虚假成功绕过该 blocker
