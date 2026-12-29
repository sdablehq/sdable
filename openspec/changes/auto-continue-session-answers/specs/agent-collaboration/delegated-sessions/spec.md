## MODIFIED Requirements

### Requirement: 父子消息与追加任务保持持续交互和一次投递

系统 SHALL 通过同一 Sdable 共享工具边界提供子任务创建、状态读取、有界等待、父子消息、追加工作和停止。消息 SHALL 带由 Host 确定的来源与稳定投递身份，使用既有事件、队列和 Turn 准入保存；不伪装为 Human 消息，不依赖 UI 挂载。追加工作 SHALL 在目标子 Session 空闲时启动下一 Turn，运行中时进入可确认的投递路径。父发给子的普通消息 SHALL 是被动待消费输入，不等同于追加执行命令；没有安全引导时 SHALL 只在父显式跟进或允许的恢复时随任务消费，不能因子变为空闲自动启动 Turn。

#### Scenario: 运行中的子任务接收补充

- **WHEN** 父 Agent 向正在运行的子 Session 发送补充信息
- **THEN** Host SHALL 在已协商安全引导能力时使用该能力，否则保存为被动待消费输入并明确回报排队事实；该输入 SHALL 不进入可自动启动 Turn 的派发路径
- **AND** SHALL NOT 声称消息已进入当前推理；子随后正常结束 SHALL 不因该普通消息自动启动新 Turn；同一子 Session SHALL 不得启动并发 Turn

#### Scenario: 向待命子任务追加工作

- **WHEN** 父 Agent 对已完成且可继续的子 Session 显式追加工作
- **THEN** Host SHALL 保留子身份、独立上下文及模型绑定，重新校验配额、权限与当前范围后接纳下一 Turn
- **AND** 一般状态查询或普通消息 SHALL NOT 隐式启动待命子任务；真实配额、workspace、权限和未决准入 SHALL 继续生效；旧 Stop 保留的输入 SHALL NOT 随新追加工作恢复

#### Scenario: 子结果回到父会话

- **WHEN** 子任务提交消息、完成或失败
- **THEN** Host SHALL 持久保存带子来源的结果并可靠通知父；父正在运行时 SHALL 按当前连接能力投递，父等待时 SHALL 唤醒等待
- **AND** 父已正常结束当前 Turn 且仍有未收束委派时 SHALL 可通过同一父 Session 接纳一次受管续轮来消费结果；暂停、停止、重启待恢复或授权失效 SHALL 阻止自动续轮

#### Scenario: 有界等待可被新输入打断

- **WHEN** 父 Agent 等待一个或多个已创建子任务
- **THEN** 等待 SHALL 在状态变化、子消息、指定超时、停止或新的 Human 输入时返回，并提供实际状态
- **AND** 等待 SHALL NOT 持有阻塞消息处理或停止的全局锁，不新增用户通知或捏造完成结果

#### Scenario: 投递回执未知

- **WHEN** 消息发送后出现断连、超时或 Host 重启且无法证明是否消费
- **THEN** Host SHALL 保留原投递身份、正文与未知结果，按既有对账路径处理
- **AND** SHALL NOT 自动重放、重复启动 Turn 或静默切换 Agent；父 SHALL 收到可以解释的失败或待恢复事实

#### Scenario: Human 处理并继续原子 Session 的持久问题

- **WHEN** 用户在父会话或 Change 聚合区回答子会话的问题
- **THEN** Host SHALL 仅向原子会话投递，核实已保存结果、父子关联、配额、工作区、Provider 及并发准入。禁止代替父 Agent 授权、重绑工作区、新建会话、开放子会话直接输入或恢复其他消息。

#### Scenario: 子结果到达时父轮恰好结束
- **WHEN** 子结果入库与父轮结束、连接通知或重复回报交错
- **THEN** Host SHALL 按原子任务结果身份及父 Session 的原准入处理；能证明结果已作为有效运行输入交给活动父轮时记录实际目标，否则在父轮结束后按原资格接续，单一结果至多接纳一次受管续轮。
- **AND** 已知未派发的结果保留等待合格机会；派发效果未知时按原身份对账，保留待恢复正文，禁止因超时、重复读取或重启盲重放。读取本身不作为接手或处理完成的证据。

#### Scenario: 普通父子消息实际进入目标执行
- **WHEN** 被动消息在目标空闲、运行、明确追加工作或随后恢复时被检查
- **THEN** Host SHALL 仅在已协商的运行输入交付或合法后续 Turn 实际接纳该输入的边界绑定接收者；缺少可证通道时保持待决。普通消息本身不得启动下一轮。已交付内容按原终态规则结清，历史材料按 Provider 实际可用性提供。

#### Scenario: 子结果所属工作轮已交接 Ready

- **WHEN** 子结果触发自动续轮时，原父 Turn 所属 WorkRound 的 Ready 已受理，或在续轮登记前受理
- **THEN** Host SHALL 正常结束该结果的续轮调度，保留真实子结果及实际投递事实，不启动 worker Turn，不因交接报告 agentTurnFailed
- **AND** 后续工作轮复用父 Session 时，旧结果 SHALL NOT 获得新轮执行资格；同轮多条结果或再次检查 SHALL NOT 重复派发评审。
