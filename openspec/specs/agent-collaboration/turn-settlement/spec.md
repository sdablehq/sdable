# agent-collaboration/turn-settlement Specification

## Purpose

规定 Turn 按派发、取消、原生结果和持久提交事实确定终态或保留未知。 本能力按来源身份界定实际操作、拒绝条件与可恢复的结果，供后续会话和各业务 owner 核对。

## Requirements

### Requirement: Turn 根据 Provider 派发和中断事实结算

Turn SHALL 按原请求是否已派发、是否取得可信终态以及是否已提交终态分别结算。保留已知治理事实与本进程可用的内容，重启只按 Provider 和原 owner 的可证明材料恢复。Provider 结果 SHALL 通过 SessionController 拥有的 typed settlement command 提交；只有 SessionController SHALL 推进 Turn 的 final、interrupted、failed 或 Unknown 状态。Provider adapter、Agent runtime、Host projection 和其他 Session 调用方 SHALL 只提交观察或 normalize 后的结果，SHALL NOT 取得 SessionStore family writer 直接改写 Turn。

#### Scenario: Human 停止 Agent Turn

- **WHEN** Human 对进行中的 Turn 使用 Stop
- **THEN** 系统 SHALL 沿受支持的取消路径停止，保留已接收但不完整的 Parts，原 Session 可显式重试；不自动断连、归档或删除。

#### Scenario: Turn 失败但传输仍可用

- **WHEN** Provider 报告 Turn failure 且 ACP 传输仍保持有效
- **THEN** 系统 SHALL 在仍有效连接上记录原轮 Failed 与诊断，保留显式重试，失败不等于断连。

#### Scenario: Stop 与 Provider 完成同时发生

- **WHEN** Human Stop 已把 Turn 推进到 cancelling，而 Provider 同时返回成功或中断结果
- **THEN** 系统 SHALL cancelling 与终态竞争只结算原轮一次 Interrupted，保留已见结果，重入幂等。

#### Scenario: 已完成治理目标的 Provider terminal 丢失

- **WHEN** Core 已确认当前受治理目标达到终态，但 Provider 在有界宽限期内没有返回自然 terminal response
- **THEN** 系统 SHALL 治理目标已完成且 grace 耗尽时，按精确 Session/Turn 对账取消；根据 Provider 实际终态结算，不改 Core 目标或冒充 Human Stop。

#### Scenario: Host 在 Provider dispatch 后失去结果

- **WHEN** Turn 已持久推进到 dispatched 或 streaming，但 Tauri 重启或传输终止且无法证明 Provider terminal result
- **THEN** 系统 SHALL 派发后失去确定结果时持久保留 Unknown 和原身份，已见内容标明不完整；重启不重派，只允许明确重试或既有协调操作。

#### Scenario: Host 在 Provider dispatch 前终止

- **WHEN** Human intent 与 Turn claim 已提交，但 Host 在请求跨过 Provider transport boundary 前终止
- **THEN** 系统 SHALL intent 或 claim 已提交但确认尚未派发即终止，保留原 intent 与可重试的未派发失败，不报告 Unknown 或执行。

#### Scenario: 迟到结果不能重开已提交 Turn

- **WHEN** Controller 已提交 completed、failed、interrupted 或 unknown 终态，随后到达同一 Turn 的迟到 Provider result 或重复 settlement
- **THEN** 系统 SHALL 返回既有 durable terminal result
- **AND** SHALL NOT 改写 outcome、error、Provider Turn identity、Assistant anchor 或已持久 Transcript

#### Scenario: Family reader 不拥有 Turn settlement

- **WHEN** 非 SessionController 模块从 Turn guard 取得 family 级 Session 能力
- **THEN** 它 SHALL 只取得其所属队列、交互、subagent、read-marker 或 receipt 的 typed Controller command/read view
- **AND** SHALL NOT 取得可直接调用 final 或 Unknown Turn settlement 的 SessionStore writer

#### Scenario: 非法 settlement 被拒绝且无副作用

- **WHEN** 非 SessionController 的调用方尝试通过 family writer、字符串状态或通用 Session 写入口提交 final 或 Unknown settlement
- **THEN** 系统 SHALL 拒绝该操作并返回明确边界诊断
- **AND** Turn status、outcome、queue、Assistant anchor、Transcript、interaction 和既有诊断 SHALL 保持不变

本 Scenario 的 “final 或 Unknown” SHALL 覆盖 Completed、Interrupted、Failed、Unknown、HostLossRecovery 与 CleanupStop 全部 Turn 终态/恢复变体。

#### Scenario: 重启恢复保留非 Turn 事实

- **WHEN** 应用重启时 Session 仍有需要恢复的 Session 状态、delegated facts、queue facts 和非终态 Turn
- **THEN** Core load SHALL 只返回 durable snapshot 与待恢复事实，不得自行推进 Turn
- **AND** SessionController SHALL 在 owning Project/restart permit 下一次性执行非 Turn 恢复与 HostLossRecovery
- **AND** 任一恢复失败 SHALL 保留原 snapshot、Turn、queue 和诊断，不得报告已结算

#### Scenario: 清理结算使用 Change 清理权限

- **WHEN** Change cleanup 停止所属 Session 的非终态 Turn
- **THEN** SessionController SHALL 以精确 Change cleanup permit、Change/Session/Turn identity 提交 CleanupStop
- **AND** dispatched 阶段 SHALL 收为 Unknown，其他非终态 SHALL 收为 Interrupted
- **AND** queue SHALL 暂停且 Session SHALL 记录 disconnected；其他 Change 和 Project-wide maintenance SHALL 不受影响

#### Scenario: Turn 准入与取消使用 Controller permits

- **WHEN** SessionController 接纳新 Turn，或 Project Stop、Preview takeover、subagent cancellation 请求取消一个无 live guard 的 Turn
- **THEN** Begin SHALL 使用 admission permit 和完整 Turn 配置/输入材料，Cancelling SHALL 使用对应的精确 Stop/Preview/subagent permit
- **AND** 任一 permit 不匹配时 SHALL 拒绝，不得通过通用 Session writer 或根据最近 Turn 推断目标

#### Scenario: Guard transitions 提交 commands

- **WHEN** SessionTurnGuard 推进 Running、Settling、Unknown，或在 Drop 时执行 HostLossRecovery
- **THEN** guard SHALL 仅提交携带自身 continuation 的 typed Controller command
- **AND** SHALL NOT 直接调用 SessionStore 的 Turn mutation method，也不得在命令失败后自行写入第二终态

### Requirement: ACP Turn settlement follows explicit terminal results

The shared ACP v1 Host SHALL settle a Turn from the matching session/prompt terminal response rather than assistant text presence. Only end_turn SHALL establish normal completion; cancelled SHALL preserve interruption. Missing, invalid, unknown, max_tokens, max_turn_requests and refusal reasons SHALL retain a diagnostic failure instead of silently establishing normal completion. JSON-RPC errors and transport loss SHALL remain failures. The Host SHALL NOT fabricate assistant text.

#### Scenario: Normal completion without assistant text

- **WHEN** a matching prompt response explicitly reports end_turn with no assistant text
- **THEN** the Host SHALL return successful empty output, preserve available parts and provider session identity, release routing and allow the next Turn

#### Scenario: Cancellation without assistant text

- **WHEN** a matching response reports cancelled without assistant text
- **THEN** the Host SHALL preserve interrupted outcome and allow continuation

#### Scenario: Non-normal or invalid terminal reason

- **WHEN** a matching response lacks a valid reason or reports a non-normal reason other than cancelled
- **THEN** the Host SHALL return a diagnostic failure even if text exists, release routing and allow an explicit subsequent Turn when transport remains available

### Requirement: Stop 同时约束未完成的 Prompt 请求

Host SHALL 将 Stop 绑定到当前未结算的 ACP Prompt 请求 ID 和其 Session，并发送标准请求级取消及会话取消通知。Host SHALL 继续等待原请求的终态，不得因发出通知就声称已停止。

#### Scenario: Prompt 尚在准备上游 Turn

- **WHEN** Human 在 Prompt 已提交但 Provider 尚未建立上游 Turn 时停止
- **THEN** Host SHALL 向同一连接发送携带该 Prompt requestId 的 `$/cancel_request` 及该 Session 的 `session/cancel`
- **AND** SHALL NOT 重发 Prompt、取消其他 Session 或延长既有取消期限

#### Scenario: Provider 返回标准请求取消错误

- **WHEN** 当前 Prompt 的响应包含标准错误码 `-32800`
- **THEN** Host SHALL 将该 Prompt 请求作为 peer 已确认取消结算为 interrupted 并保留 incomplete 的部分内容
- **AND** SHALL 保持传输和 Session 可供后续显式请求使用
- **AND** 该回执 SHALL NOT 被单独表述为所有 Provider 上游进程或模型活动均已停止的独立证明

#### Scenario: Provider 忽略可选请求取消

- **WHEN** Provider 不处理 `$/cancel_request`
- **THEN** 既有 `session/cancel` 和有界终态等待 SHALL 继续有效
- **AND** 未确认的停止 SHALL 保持 unknown，其他错误 SHALL NOT 被伪装为取消

### Requirement: ACP Turn 执行与取消结算使用不同期限语义

统一 ACP Host SHALL 等待普通 Turn 的 Provider terminal response、传输失败或显式取消，SHALL NOT 以固定累计时长或无输出时长推断 Turn 失败。首次成功发送取消请求后 SHALL 按单调时钟最多等待 30 秒结算，后续输出与重复取消 SHALL NOT 续期。该边界 SHALL NOT 改写连接启动、权限请求、MCP 请求、ImplementChange 整体执行预算或治理目标终态协调的既有期限。

#### Scenario: 正常活动跨越原累计期限

- **WHEN** Agent 在同一 Turn 中持续执行且累计时间超过 30 分钟
- **THEN** Host SHALL 继续接收并按 Provider terminal response 结算，SHALL NOT 因累计时长判定 Turn 超时
- **AND** 文本、推理、Plan、工具与控制更新 SHALL 沿用既有分类和投影

#### Scenario: 静默长工具仍在等待结果

- **WHEN** 未取消的 Turn 正等待工具或 Provider 结果且暂时没有任何更新
- **THEN** Host SHALL 保持请求等待，SHALL NOT 仅以无输出时长认定执行失败
- **AND** Human SHALL 仍可停止当前 Turn，传输断开 SHALL 仍沿用 Unknown 结算

#### Scenario: Stop 后 Provider 确认终态

- **WHEN** Host 发送当前 Turn 的取消请求且 Provider 在 30 秒内返回 terminal response
- **THEN** Host SHALL 使用既有终态结算路径，保留部分内容且不重复派发取消

#### Scenario: Stop 后 Provider 未确认终态

- **WHEN** 取消请求写入失败，或发送后经过 30 秒仍未收到 Provider terminal response
- **THEN** Host SHALL 返回明确诊断并沿用 Unknown 结算，SHALL NOT 将取消请求伪装为 Provider 已停止
- **AND** 持续更新或重复 Stop SHALL NOT 延长期限，SHALL NOT 关闭其他 Session 共用的 ACP 进程

#### Scenario: 结果未知后显式恢复

- **WHEN** Turn 结果未知，Human 显式恢复 Session 并发送后续请求
- **THEN** Host SHALL 通过既有恢复路径接纳新 Turn，旧 Unknown 和部分内容 SHALL 保留
- **AND** 旧请求 SHALL NOT 自动重放，正常新 Turn SHALL NOT 继承旧取消期限

### Requirement: Turn 终态独立提交且关联回执可恢复

系统 MUST 以 Conversation Store 中的 Turn 作为执行结果权威。真实终态提交后，当前调用仍持有 guard 时 SHALL 对本轮外层 AgentTurn 派发观察就地更新一次；通知或展示更新失败 MUST NOT 改写已提交终态、重放 Provider 请求或改写独立业务 Action。派发前的精确 Turn 与外层 Action 关联 SHALL 仅用于本轮观察，不构成跨 Turn 必须补齐展示的保证。系统 SHALL NOT 为历史展示差异运行全局巡检或阻止新 Turn、Stop、退出及更新安装。

#### Scenario: Action 写入失败时停止仍然提交

- **WHEN** Provider 已确认停止且关联 Action 无法写入
- **THEN** 系统 SHALL 确认停止后保存 Interrupted 及可证明的既有输出范围；外层 Action 失败另报，不撤销本轮终态。

#### Scenario: 重启恢复待处理回执

- **WHEN** Host 在 Turn 终态提交后、Action 更新或确认待处理回执前重启
- **THEN** Host SHALL 回读精确 Turn：能证明已提交的终态时保留该结果，无法证明时按原规则保留 Unknown 及诊断。不得重放 Provider 或把历史展示差异变为跨 Turn 补账。

#### Scenario: 重复停止不误伤后续 Turn

- **WHEN** 同一 Turn 已终止或停止与终态提交竞态
- **THEN** 系统 SHALL 重复停止返回原 Turn 的既有终态，不取消该 Session 后续 Turn。

#### Scenario: 迟到回执不覆盖后续定义工作

- **WHEN** 一个 Turn 较晚结束，而独立 Definition Action 已存在
- **THEN** 系统 SHALL 旧轮次迟到处理不得修改独立 Definition Action。

#### Scenario: 连续 Turn 承接已提交的 Definition 审查

- **WHEN** Human 在前一 Turn 返回后立即确认 Definition，而关联回执尚未消费
- **THEN** 系统 SHALL 回执未消费不阻止新 Turn 或 Stop，不改前轮结算；方案保存、确认与校验由 Definition owner 决定。

### Requirement: 会话建立诊断不改变 Turn 效果判定

Host SHALL 顺序完成 Provider 会话建立、身份绑定、配置与业务派发。诊断 SHALL 区分会话建立阶段和业务派发阶段，并保留原有 dispatch 前失败、dispatch 后未知与终态响应的结算边界。增加诊断 SHALL NOT 导致自动重试、重放或重新分配已有 Provider 身份。

#### Scenario: 配置失败阻止业务派发且保留已知身份

- **WHEN** Provider 已返回 Session ID，但绑定或配置失败
- **THEN** 诊断 SHALL 保留该身份和具体失败步骤，且不发送 session/prompt
- **AND** 明确后续请求 SHALL 按已有恢复规则执行，不由错误展示触发

#### Scenario: 业务派发失败沿原结算边界传播

- **WHEN** session/prompt 写入失败、响应失败或传输丢失
- **THEN** 顶层 SHALL 保留请求诊断和既有 outcome 判定
- **AND** 添加诊断 SHALL NOT 将未知结果改为可安全重放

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
- **THEN** Host SHALL 从持久诊断、Turn 锚点及队列观察恢复，不能证明精确终态时保留 Unknown。普通正文仅随实际 Provider 恢复可读，不自动重发或推定成功。

#### Scenario: 对账写入仍不可用

- **WHEN** 没有 live worker 的 Turn 需要收束，但 Conversation Store 仍不可写
- **THEN** 暂停或停止操作 SHALL 返回可读的未确认或失败结果，并保留 Turn、队列和诊断
- **AND** SHALL NOT 报告该 Turn 已结算或该 Session 已停止
- **AND** 存储恢复后 SHALL 仍可通过原入口或重启对账收束

### Requirement: Agent 内部重试保持原轮次与执行边界

Agent 明确报告内部重试时，系统 SHALL 保持原 Session 和 Turn 的活动执行、已接纳输入及已产生内容。系统 SHALL 从所属 Provider 的实际清除或恢复事实结束等待观测，不从心跳、时间流逝或无关消息推断恢复；结束等待 SHALL 不等于轮次成功。内部重试 SHALL 不新建业务 Turn、不重复派发输入，也不改变权限、队列重试预算或 Change 生命周期。通知 SHALL 绑定原请求、所属 Turn 与连接实例；重复、旧连接或跨 Session 通知 SHALL 不改变其他执行。

#### Scenario: 重试后恢复输出并正常结束

- **WHEN** Agent 在原 Turn 内报告重试，随后提供适用恢复事实并最终成功
- **THEN** 系统 SHALL 在同一 Turn 内结束等待观测、保留前后输出并按实际成功结算
- **AND** SHALL 不再次派发用户输入或建立替代 Turn

#### Scenario: 开始下一次尝试但尚未成功

- **WHEN** Provider 明确报告重试等待结束并开始下一次尝试，但尚无最终成功
- **THEN** 系统 SHALL 清除等待提示并保持原轮次活动
- **AND** SHALL 不把该变化记为轮次成功或失败已完全恢复

#### Scenario: 重复与过期通知

- **WHEN** 同一重试通知重复到达，或其他 Session、旧 Turn、旧连接的通知迟到
- **THEN** 系统 SHALL 幂等更新其真实所属观察，拒绝将它应用于当前不匹配执行
- **AND** SHALL 不清除或覆盖另一个执行的等待状态

#### Scenario: 等待期间 Human 停止

- **WHEN** Human 在原 Turn 内部重试期间使用 Stop
- **THEN** 系统 SHALL 沿既有取消路径停止原执行并保留已有输出，等待观测 SHALL 随实际收束结束
- **AND** 迟到恢复或重复结束 SHALL 继续遵循既有幂等取消规则，不启动新尝试

### Requirement: 重试后的终态沿真实结果结算

系统 SHALL 将 Agent 内部重试后的明确成功、明确失败、取消和结果未知分别沿既有 Turn owner 结算。明确终止失败 SHALL 保留源错误与已有内容；仍有效的 ACP 传输 SHALL 不被该失败改写为 disconnected。重试等待中进程或通道丢失且无法证明执行结果时，系统 SHALL 沿既有 post-dispatch unknown 规则处理，不自动重发输入。活动等待 SHALL 在终态或连接失效时结束，重启 SHALL 不从旧观测恢复虚假运行状态。历史材料 SHALL 保持既有 Provider 归属，不因清除活动提示而删除或补造历史。

#### Scenario: 重试耗尽或 Agent 直接终止失败

- **WHEN** Agent 在内部重试后耗尽预算，或没有继续重试而明确报告终止失败
- **THEN** 系统 SHALL 将原 Turn 结算为失败，保留具体诊断及部分输出
- **AND** SHALL 不把错误仅当助手正文或普通成功，也不自动重放该 Turn；后续队列行为保持既有规则

#### Scenario: 重试期间连接丢失

- **WHEN** 已派发 Turn 正在重试而进程或通道退出，且没有可证明的终止结果
- **THEN** 系统 SHALL 结束活动等待并保留 unknown 结果与已有输出
- **AND** SHALL 不把旧等待状态当作仍在运行，不自动重新发送原输入

#### Scenario: 导航与应用重启

- **WHEN** Human 返回仍在运行的 Session，或应用重启后读取该 Session
- **THEN** 同一存活执行 SHALL 从 Host 当前事实恢复展示，重启后的执行 SHALL 按既有恢复结果展示
- **AND** SHALL 不从历史重试材料恢复活动执行、删除已有故障历史或补造缺失事件
