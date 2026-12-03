# agent-collaboration/delegated-sessions Specification

## Purpose

规定根 Session 接纳、控制与恢复其直接子 Session 的条件和回执。 本能力按来源身份界定实际操作、拒绝条件与可恢复的结果，供后续会话和各业务 owner 核对。

## Requirements

### Requirement: 子 Agent 由父 Session 持有且保持单层关系

Core SHALL 将每个子 Session 固定在唯一根 Session 下，将创建命令的来源 Turn、显式任务和实际模型绑定到委派回执。Host 管理该子运行并检查父子关系。父 Agent 分工、汇总与追加工作。委派工具采用不依赖 Provider 的术语；实际可用模型取自已验证目录。

#### Scenario: 父 Agent 创建一个子任务

- **WHEN** 可用的根 Session 在有效 Turn 中发起包含任务与显式模型选择的委派
- **THEN** Host SHALL 从实际调用上下文确定父 Session 与来源 Turn，并原子接纳子 Session、任务与父子关系；返回稳定子标识
- **AND** 父级、Project、Subject、工作目录和权限 SHALL NOT 由 Agent 自报；接纳失败 SHALL NOT 展示虚构的已启动子任务

#### Scenario: 重复创建回执与不同输入

- **WHEN** 同一工具调用发生传输重试，或沿原调用身份查询丢失的创建回执
- **THEN** Host SHALL 使用首次发送前由桥接生成并贯穿执行入口的稳定调用身份返回同一个子 Session；相同调用身份与不同输入 SHALL 被拒绝
- **AND** 子任务 SHALL NOT 被重复执行，已接纳后启动失败 SHALL 留在原子记录并保留失败诊断；无法携带原身份时 SHALL 先查父会话接纳事实，不得按正文合并或自动重放

#### Scenario: 子 Agent 请求再次分派

- **WHEN** 子 Session 获取工具目录或尝试调用创建子任务入口
- **THEN** 工具目录 SHALL 不包含创建或转派启动能力，Host SHALL 独立拒绝子身份创建
- **AND** Provider 原生分派入口 SHALL 在启用 Sdable 委派的父运行时和受管子运行时均禁用并经过验证；无法保证时 SHALL 不启用该连接的受管委派能力，且 SHALL NOT 仅靠 Prompt 宣称限制成立

#### Scenario: 跨父会话访问子任务

- **WHEN** 一个父 Session 尝试读取或控制不属于自身的子 Session
- **THEN** Host SHALL 拒绝按子标识读取状态或结果，以及消息、跟进、等待或停止请求；不带标识的列表 SHALL 只包含本父持有的子
- **AND** 子标识可见或出现在正文中 SHALL NOT 授予控制权

#### Scenario: 新增或切换 Agent 接入

- **WHEN** 另一种 Agent 接入同一委派能力
- **THEN** 其 SHALL 消费同一中立工具合约和三档偏好，不依赖参考产品的品牌术语
- **AND** 普通 ACP 会话支持 SHALL NOT 自动证明子 Agent 能力；缺失的实际能力 SHALL 明确不可用

### Requirement: 子 Agent 创建时显式选择模型并遵循三档偏好

根 Turn SHALL 从已接纳的快照取得三档模型偏好及选型指导。创建必须声明实际 Agent、模型与必要参数。Host 在接纳和启动前验证该选择并保存绑定；偏好、上下文、权限与 Provider 资格各自生效。开启或关闭主动协作指导均不授予、收回或强制使用模型目录与委派工具。

#### Scenario: 父 Agent 在均衡模式选择模型

- **WHEN** 首次没有保存值或父在用户未指定模型时选择子模型
- **THEN** 父 Turn SHALL 使用当前有效的成本、均衡或能力偏好，缺省均衡。父 Agent 根据任务的不确定性、影响、可验证性及返工成本显式选用真实目录中的型号
- **AND** 机械任务与需要实质判断的验收按各自所需能力选择。偏好不绑定具体型号，不改变工具或权限。

#### Scenario: 用户指定模型或选择不可用

- **WHEN** 用户明确指定一个模型，或所选 Agent、模型或推理配置在启动时不可用
- **THEN** 可用的显式选择 SHALL 优先于偏好；不可用的选择 SHALL 被拒绝并保留具体原因
- **AND** Host SHALL NOT 改用父模型、另一个 Provider 或默认档位静默执行

#### Scenario: 创建请求遗漏模型

- **WHEN** 父 Agent 调用创建工具但没有明确 Agent 与模型
- **THEN** Host SHALL 在创建运行时前拒绝请求并返回所需的有效输入
- **AND** 子模型 SHALL NOT 通过父配置或现有 default 路由补齐；工具上下文 SHALL 复用现有模型发现提供选择依据

#### Scenario: 运行期间调整偏好

- **WHEN** 已有父 Turn 已接纳、入队或执行，或已有子任务运行或待命时用户修改三档偏好
- **THEN** 新偏好 SHALL 仅在此后新捕获的父 Turn 快照中生效，之后由该快照指导新子 Agent 的选择；已接纳父 Turn 的工具读取与选型指导 SHALL 保持原偏好，已有子 Session 的实际模型绑定和已接纳输入 SHALL 保持
- **AND** 追加任务 SHALL 沿用该子模型并重新校验资格；需换模型时 SHALL 明确创建新的子任务

### Requirement: 子任务获得独立上下文并共享父实际工作区

Host SHALL 从父 Session 与最新权威状态派生子 Session 的 Project、SessionSpace、Subject、创建阶段、既有意图和可选 Attempt/Workspace 关联；委派 SHALL 登记为既有意图下的受管入口，不新增第五种意图，也不通过委派提升意图或权限。子模型上下文 SHALL 从任务、父提供的必要材料及受管边界独立建立，默认不复制完整父 Transcript。子运行时 SHALL 使用父实际绑定的工作目录；父处于托管 worktree 时 SHALL 使用同一个 worktree。共享工作区 SHALL NOT 被解释为文件写入隔离。

#### Scenario: 两个子任务共享托管工作区

- **WHEN** 执行父 Session 在同一 Attempt worktree 中创建两个子 Agent
- **THEN** 两个子运行时 SHALL 绑定同一实际工作目录和既有 Workspace 身份，不分配额外 worktree
- **AND** 父 Agent SHALL 明确施工范围；同一材料可能重叠时 SHALL 遵循既有协作写入要求；子 SHALL NOT 回退其他任务改动

#### Scenario: 独立上下文按任务提供

- **WHEN** 父 Agent 创建子任务并提供必要上下文
- **THEN** Host SHALL 建立独立的子对话上下文，注入该任务、必要材料与既有治理边界
- **AND** SHALL NOT 隐式复制完整父历史或把新模型选择等同于权限变更

#### Scenario: 工作区或授权在派发前失效

- **WHEN** 子任务启动或跟进前父工作区绑定、阶段或权限资格已失效
- **THEN** Host SHALL 按既有 Session/Turn 准入拒绝执行并保留诊断
- **AND** SHALL NOT 回退项目根目录、重新分配 Workspace、改绑 Subject 或把讨论提升为执行

### Requirement: Host 对子任务并发和启动收束负责

Host SHALL 在运行时准入边界原子执行有限并发控制，首版每个父 Session 最多同时有三个活动子 Agent，父 Agent 自身不占该子配额。启动中、执行中、等待审批与正在停止的子运行均 SHALL 占用配额；已完成且待命的子 Session SHALL 不占用配额。再次执行待命子任务 SHALL 重新经过配额及资格校验。界面和 Agent 自行计数 SHALL NOT 成为配额权威。

#### Scenario: 同时请求超过并发上限

- **WHEN** 同一父 Session 并发提交超过剩余额度的创建或跟进请求
- **THEN** Host SHALL 原子接纳不超过上限的活动子运行，并明确拒绝超额请求
- **AND** SHALL NOT 创建无消费者的隐式等待队列或先启动再补配额；其他父会话 SHALL 保持既有独立准入

#### Scenario: 创建期间父任务停止

- **WHEN** 创建或跟进与停止父任务同时发生
- **THEN** 停止边界 SHALL 关闭本次继续派发；在此前已接纳的子运行 SHALL 被纳入停止，在此后到达的请求 SHALL 被拒绝
- **AND** SHALL NOT 遗留未归属或未被停止操作追踪的后台子进程

#### Scenario: 启动失败或停止尚未确认

- **WHEN** 子运行启动失败，或取消已发出但运行时尚未确认结束
- **THEN** 确定启动失败且资源已清理后 SHALL 释放配额；尚未确认终止 SHALL 保留真实状态及占用
- **AND** SHALL NOT 仅因 Promise 返回、页面关闭或超时把仍存活的执行标记为已停止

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

- **WHEN** Human 在父交互区域或 Change 聚合区明确处理并继续一条由 child Session 提出的持久问题
- **THEN** Host SHALL 先按同一交互 handler 保存结果，再以该条 interaction 的真实 sourceSessionId 接续；空闲时启动下一 Turn，忙时进入原 child 的既有队列，稳定 command/Turn 身份只接续一次
- **AND** 该受限入口 SHALL 校验已处理记录、真实 child 关联、配额、workspace、Provider 和并发准入；SHALL NOT 伪造父 Agent 授权、重绑 workspace、另建 Session 或开放普通 Human Composer 直接发送到 child
- **AND** 接续失败 SHALL 保留已保存答案与真实原因；仅重试该条尚未准入的接续意图，SHALL NOT 重做业务处理、恢复其他旧消息或重放未知派发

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

### Requirement: 子任务审批统一由父会话呈现并返回原执行

子 Turn SHALL 继承父已接纳的权限上界并按所选连接实际能力协商。独立模型选择不得扩大权限。Host SHALL 保持该子执行的权限范围及其原生 callback、操作范围和来源。持久问题使用 sourceSessionId、interactionId 和业务引用；原 Turn 结束后按原记录处理。父 Agent 不得代 Human 授权。一般澄清优先通过父子消息汇报。

#### Scenario: 子任务请求 Human 许可

- **WHEN** 子 Turn 存在需要 Human 的有效许可
- **THEN** Host SHALL 将来源、操作与范围交给父交互入口，只将决定路由回仍有效的子 Turn 原请求。日志本身不建立请求。

#### Scenario: 多个子任务同时等待审批

- **WHEN** 多个子任务同时等待不同许可
- **THEN** Host SHALL 按稳定接纳顺序保留各自来源和请求，回答只处理对应请求，其他不依赖该许可的子任务可继续。

#### Scenario: 审批时停止或离开页面

- **WHEN** 父任务停止、子 Turn 结束或仅离开页面
- **THEN** 停止或执行结束 SHALL 过期原许可并拒绝迟到授权；同一持久问题保留身份和已有结果，按交互类型及真实来源 Session 处理回答、ignore 或接续
- **AND** 导航不修改请求。原生许可不得转为 deferred。

### Requirement: 父会话停止收束活动子任务而不删除历史

父 Turn 结束时，Host SHALL 按实际活动子运行决定家庭工作状态。整体停止覆盖父与活动子、暂停待发输入、过期许可并保留持久问题。单子停止只作用于该子，完成以实际确认为准。

#### Scenario: 父 Turn 先于子任务结束

- **WHEN** 父 Turn 已有回复而子运行仍活动
- **THEN** Host SHALL 保留活动子运行与整体停止资格。父 Turn 完成不得删除子任务或结算其运行。

#### Scenario: 用户停止整个父任务

- **WHEN** 用户在父会话点击停止
- **THEN** Host SHALL 对父执行及全部活动子执行执行受管取消并暂停待发送输入，保留已有输出与 incomplete 或失败状态
- **AND** 重复停止 SHALL 幂等；子结果迟到 SHALL 不唤醒新执行；页面不挂载 SHALL 不影响收束

#### Scenario: 父 Agent 停止其中一个子任务

- **WHEN** 父 Agent 停止自己持有的一个活动子任务
- **THEN** Host SHALL 只取消该子执行及其尚未准入调度，使该子原生权限 callback 过期；普通持久问题 SHALL 保留，并将结果交给父
- **AND** 其他子任务和父执行 SHALL 保持原有状态；停止不删除该子历史

#### Scenario: 子失败由父继续协调

- **WHEN** 一个子任务失败而父及其他子仍可继续
- **THEN** Host SHALL 保留子来源、结果与原始诊断并交给父，不因该失败自动判定整体失败。

### Requirement: 子历史恢复和重试不隐式重复执行

Host SHALL 在重启时恢复受管委派身份、范围、选择与已接纳的消息事实，并核对真实运行。未知或未确认投递不得自动恢复为新执行。普通会话正文由原 Provider Session 的历史路径回放。受管委派只持久化关系、任务、来源、结算与仍有投递或恢复用途的消息材料。

#### Scenario: 正常完成后再次查看

- **WHEN** 父 Turn 与全部子运行均已完成，重新读取该父的委派
- **THEN** SessionStore SHALL 仍返回原子身份、任务、实际选择与最终状态；完成子不占用活动配额。若原 Provider 无法回放正文，保留这些事实并说明历史限制，不伪造 Transcript 或再次执行。

#### Scenario: 应用在子任务执行中重启

- **WHEN** Host 在存在活动子运行或待处理消息时重启
- **THEN** 系统 SHALL 恢复关系与历史，核对真实运行时，并保留中断或未知结果及显式恢复入口
- **AND** SHALL NOT 从持久化 running 字样推断进程存活，也不自动重发任务、复制子 Session 或继续审批

#### Scenario: 用户经父会话明确继续

- **WHEN** 用户在父会话明确恢复工作且父 Agent 请求继续一个子任务
- **THEN** Host SHALL 重新校验关系、阶段、工作区、权限、模型与配额；可以证明安全时恢复原 Provider 会话或使用既有有界历史恢复路径
- **AND** 无法证明先前发送结果时 SHALL 保留未知诊断并拒绝盲目重放；SHALL NOT 将恢复声明为新建成功

#### Scenario: 归档或删除父会话

- **WHEN** 父会话归档或所属对象被删除
- **THEN** 子关系与记录 SHALL 遵循已授权操作的归档或精确删除范围及停写要求，不能形成无父的顶级工作会话；归档保留可恢复历史。

### Requirement: 委派回执固定子任务的执行身份

Core 与 Host SHALL 以委派的稳定调用身份、直接子身份及实际调度的 Turn 身份关联接纳回执与执行结果。

#### Scenario: 已接纳委派回执标识实际初始 Turn

- **WHEN** 创建或跟进已接纳但运行尚未建立，或启动前失败
- **THEN** Host SHALL 在成功及幂等创建回执中返回实际调度的同一初始 Turn 身份。已知结果仅按 childTurnId 或对应 Turn 核对；缺失时保留未知，不能借用该 Session 下一轮的结果。

### Requirement: 子任务工具按协调所需事实返回有界内容

父 Agent SHALL 能从默认子任务列表获得当前可用模型选择、直接子任务身份、任务摘要、所选模型、实际活动或终态、待追加状态及必要失败事实。列表 SHALL 不整份重复 Session、activeTurn 和 latestTurn。按既有 sessionId 选择直接子任务时 SHALL 能读取其完整任务和必要详情。等待与停止结果 SHALL 保留实际结算、原始诊断、历史可用性和既有有界消息，不复制整个子会话。

#### Scenario: 默认列出直接子任务

- **WHEN** 父 Agent 查询全部直接子任务
- **THEN** 系统 SHALL 返回足以选择模型和协调工作的摘要，当前模型选择信息只出现一次，不随每个子任务重复
- **AND** 摘要 SHALL 区分运行、已结算、失败、中断、未知和待追加的实际事实，不从“无活动 Turn”推断任务成功

#### Scenario: 按子身份读取详情

- **WHEN** 父 Agent 使用列表中的直接子 sessionId 查询详情
- **THEN** 系统 SHALL 返回该子的完整任务、实际选择和状态、必要诊断及有界历史读取事实
- **AND** 越关系请求 SHALL 拒绝；读取 SHALL 不创建 Turn、启动待命任务或消费被动消息

#### Scenario: 等待或停止后继续协调

- **WHEN** 有界等待因状态、消息、超时或 Human 新输入返回，或父请求停止一个子任务
- **THEN** 返回 SHALL 包含对应真实原因、子身份、实际状态与必要结果，不附带无关 Session 和 Turn 整体副本
- **AND** 请求停止 SHALL 不冒称已停止；未知效果 SHALL 保留原投递身份并沿既有对账恢复，后续读取 SHALL 不隐式重放任务

#### Scenario: 历史不可用或跨重启恢复

- **WHEN** 子历史不可回放、投递结果未知或 Host 重启后恢复父子关系
- **THEN** 摘要与详情 SHALL 保留已知身份、任务、结果和具体限制，不把空历史伪称没有输出
- **AND** 摘要精简 SHALL 保留持久关系、审批来源和原请求仍需的投递材料，普通正文按原 Provider 历史能力回读；无法回放不新增子任务权威或自动恢复

#### Scenario: 父 Agent 等待一组直接子任务
- **WHEN** 父 Agent 以 sdable_wait_subagents 等待指定直接子 Session，因所选子任务进展、消息、截止时间或 Human 输入而返回
- **THEN** 等待 SHALL 只观察并返回该组的实际状态、可用消息与结果和原唤醒原因；取消或超时也不得领取任一投递、清理正文、启动工作或生成接续。其他子任务的消息不作为所选子任务的新进展。
- **AND** sdable_list_subagents 继续用于立即查看；两种观察均支持重读，既有关系、超时上限和 Human 优先级继续生效。
