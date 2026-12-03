## MODIFIED Requirements

### Requirement: 子历史恢复和重试不隐式重复执行
子 Session、父子关系、任务定义、实际选择与已接纳的投递事实 SHALL 由 SDable 持久保存；子会话正文 SHALL 由 Agent 持有并通过同一 ACP 历史读取契约投影。完成的子仍可由父在有效执行中使用。应用重启 SHALL 恢复身份与治理关系，区分中断、未知与不可恢复历史，不自动启动工作。重试或继续 SHALL 复用原身份和已知投递事实，未知结果不得重放。

#### Scenario: 重启后查看子历史
- **WHEN** 应用重启后 Human 打开已有子 Session
- **THEN** 子列表、任务、模型与已记录结果 SHALL 可查，正文 SHALL 来自 Agent 实际恢复
- **AND** Agent 无法恢复时 SHALL 明确不可用，不能丢掉本地治理事实或创建替代子任务

#### Scenario: 子结果交付给父
- **WHEN** 子完成且父仍有有效协调授权
- **THEN** 结果身份与一次续轮依据 SHALL 独立持久；尚未结清的父交付 MAY 保留必要结果正文
- **AND** 明确交付结清后 SHALL 清理结果正文；未知交付 SHALL 保留原身份与内容但禁止自动重复派发

#### Scenario: 读取子详情不执行任务
- **WHEN** Human 或已授权父读取子历史
- **THEN** 历史恢复 SHALL 沿只读 ACP 路径，不改变原子 Turn、审批与任务状态
- **AND** 子正文 SHALL NOT 永久复制为父会话历史

#### Scenario: 正常完成后再次查看

- **WHEN** 所有子任务完成且父回复结束后用户重新打开父会话
- **THEN** 子列表、任务、模型、治理事实与最终状态 SHALL 保持可查看，普通正文 SHALL 按 Agent 实际恢复结果显示
- **AND** 子 SHALL 不成为顶级独立讨论，不因父 Turn 结束而消失，也不被计为活动运行

#### Scenario: 应用在子任务执行中重启

- **WHEN** Host 在存在活动子运行或待处理消息时重启
- **THEN** 系统 SHALL 恢复治理关系，按协商能力读取 Agent 历史并核对真实运行时，并保留中断或未知结果及显式恢复入口
- **AND** SHALL NOT 从持久化 running 字样推断进程存活，也不自动重发任务、复制子 Session 或继续审批

#### Scenario: 用户经父会话明确继续

- **WHEN** 用户在父会话明确恢复工作且父 Agent 请求继续一个子任务
- **THEN** Host SHALL 重新校验关系、阶段、工作区、权限、模型与配额；可以证明安全时恢复原 Provider 会话；无法恢复时 SHALL 明确不可用且不重建替代会话
- **AND** 无法证明先前发送结果时 SHALL 保留未知诊断并拒绝盲目重放；SHALL NOT 将恢复声明为新建成功

#### Scenario: 归档或删除父会话

- **WHEN** 用户按既有入口归档父会话或删除其所属对象
- **THEN** 关系中的子记录 SHALL 随父按同一既有操作边界处理，不形成孤立的顶级会话
- **AND** 归档 SHALL 保留治理关系及 Agent 恢复路由；普通历史仍取决于 Agent 的恢复能力；删除 SHALL 遵循已有精确范围与执行停止要求；子详情 SHALL 不提供独立归档、改绑或删除


### Requirement: 父子消息与追加任务保持持续交互和一次投递

系统 SHALL 通过同一 SDable 共享工具边界提供子任务创建、状态读取、有界等待、父子消息、追加工作和停止。消息 SHALL 带由 Host 确定的来源与稳定投递身份，使用独立类型化投递事实、待决输入及既有 Turn 准入保存；不伪装为 Human 消息，不依赖 UI 挂载。追加工作 SHALL 在目标子 Session 空闲时启动下一 Turn，运行中时进入可确认的投递路径。父发给子的普通消息 SHALL 是被动待消费输入，不等同于追加执行命令；没有安全引导时 SHALL 只在父显式跟进或允许的恢复时随任务消费，不能因子变为空闲自动启动 Turn。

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
- **THEN** Host SHALL 持久保存带子来源的结果身份与状态并可靠通知父；结果正文仅保留到交付结清；父正在运行时 SHALL 按当前连接能力投递，父等待时 SHALL 唤醒等待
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

- **WHEN** Human 在父交互区域或 Change 聚合区明确处理并继续一条由 child Session 提出的持久问题
- **THEN** Host SHALL 先按同一交互 handler 保存结果，再以该条 interaction 的真实 sourceSessionId 接续；空闲时启动下一 Turn，忙时进入原 child 的既有队列，稳定 command/Turn 身份只接续一次
- **AND** 该受限入口 SHALL 校验已处理记录、真实 child 关联、配额、workspace、Provider 和并发准入；SHALL NOT 伪造父 Agent 授权、重绑 workspace、另建 Session 或开放普通 Human Composer 直接发送到 child
- **AND** 接续失败 SHALL 保留已保存答案与真实原因；仅重试该条尚未准入的接续意图，SHALL NOT 重做业务处理、恢复其他旧消息或重放未知派发

## ADDED Requirements

### Requirement: 待决父子输入按实际进入 Turn 输入结清
Host SHALL 仅在待决消息或结果实际进入目标 Turn 的输入（已协商的运行输入交付或合法后续 Turn 接纳）时，将输入绑定到该真实目标 Turn。目录列举、正文读取、有界等待、返回状态、超时或取消 SHALL NOT 结清、领取或清理任何输入；已绑定内容 SHALL 持续供同一 Turn 读取，已知终态后清除正文并保留身份与指纹。

#### Scenario: 未读消息跨普通导航保留
- **WHEN** 父子消息已保存但目标仅列出材料目录、读取正文、等待或 Human 打开详情
- **THEN** 输入 SHALL 保持未决，读取和等待不改变领取状态、不清除正文、不启动任务也不生成续轮

#### Scenario: 输入进入 Turn 后的已知或未知结算
- **WHEN** 待决消息或结果已实际进入目标 Turn 的输入并绑定该 Turn
- **THEN** 已知终态 SHALL 清除对应正文；未知结果 SHALL 保留原绑定和内容但不自动交付到另一 Turn
