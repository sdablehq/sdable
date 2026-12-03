## ADDED Requirements

### Requirement: Host 已接纳任务持续拥有结果接收者

Host SHALL 对第一方运行时代码接纳的后台 Future、阻塞工作和独立线程保留明确的结果接收责任，包括业务执行、探测、通知读取和延期清理。任务开始执行之前 SHALL 建立所属上下文与结果接收责任；无法建立时 SHALL 明确拒绝受理。责任 SHALL 由既有领域或应用 owner 承担，不依赖界面、Agent 连接或调用方记住等待返回句柄。独立子任务 SHALL 同样归属于能够接收其结果的现有 owner。

结果接收 SHALL 区分成功、业务失败、panic 与取消，并转入原有回复、回执或诊断通路。技术任务登记 SHALL 仅承担进程内执行与关联职责，不成为第二套 Action、Turn 或 Service 状态库；Host 可从既有上下文推导的身份 SHALL NOT 要求 Agent 重复提交。业务生命周期、取消策略与资源回收 SHALL 继续由原 owner 决定。

#### Scenario: 任务受理与即时异常

- **WHEN** Host 受理一个后台任务，任务可能在启动后立即完成或 panic
- **THEN** 其结果 SHALL 已有接收者并按实际结果交给所属模块，不发生先启动后补登记的遗漏
- **AND** 建立所有权或接纳失败时 SHALL 在新业务工作开始前明确拒绝，不返回虚假的已开始回执
- **AND** 已有资源的交接被拒绝时 SHALL 仍由原 owner 完整持有或完整返还；拒绝 SHALL NOT 丢弃 Child、reader、控制租约或其必要结算责任

#### Scenario: 已返回开始回执后任务失败

- **WHEN** 请求已返回既有开始回执，而其后台执行随后失败或 panic
- **THEN** Host SHALL 继续接收结果，并由原 owner 更新既有回执或诊断，使界面与 Agent 无需保留原请求也能查询失败
- **AND** 正常完成路径 SHALL 同样收束，单个任务的失败 SHALL NOT 自动终止无依赖关系的其他任务

#### Scenario: 调用方离开或丢弃等待

- **WHEN** 界面离开、MCP 连接断开或调用方丢弃等待对象，而已接纳工作按既有契约仍应继续
- **THEN** Host SHALL 保留结果接收、必要结算与资源所有权，工作完成或失败后仍可从所属事实回读
- **AND** 调用方生命周期 SHALL NOT 隐式取消、重新执行或放弃该工作；明确约定可取消的工作仍使用原 owner 的取消规则

#### Scenario: 取消与完成竞争

- **WHEN** 已接纳任务的明确取消与正常完成或失败并发发生
- **THEN** owner SHALL 按实际结果及既有并发规则结算，区分已完成、已确认取消与执行失败，不将正常取消归类为 panic
- **AND** 停止等待或终止技术 Future SHALL NOT 被当作已停止工作线程、进程或 Service；未核实资源仍由原 owner 持有
