## MODIFIED Requirements

### Requirement: Ready 以幂等请求受理提交并供独立查询

任意 Running Change 的 Ready 提交 MUST 复用既有 `sdable_submit_ready_request` 提交与 `sdable_read_ready_receipt` 只读查询，并以当前 Attempt 的 WorkRound 为推进单位。worker MUST 通过既有 ready 命令提交必填的完整 commitMessage 和结构化 work report；Host/Coordinator MUST 由真实调用创建 WorkRoundSubmission，绑定 requester Session/Turn、Attempt 和 execution，仅在参数和材料前置满足时持久受理并返回 working；独立 Review SHALL 在原 Turn 释放后读取并冻结精确材料输入。只读回执查询 MUST 只读取既有轮次结果，不要求重新提供提交说明，也不接纳改写参数；查询本身不启动、不续作也不提交 Ready。相同目标同键且提交说明与 work report 相同的重试 MUST 返回同一轮次；相同键改变内容 MUST 在任何同步、派发或写入前拒绝；同一获派工作区间最多受理一次；该区间受理后不同键 MUST 拒绝；上一区间已结算时，新的获派区间 MUST 受理独立回执。worker MUST NOT 创建、解释或终结 WorkRound；它只发出 ready/blocker 命令。

系统 MUST 在接纳 ready 命令前统一将 CRLF 换行为 LF，并将末尾换行规范为一个 LF；其余标题、正文、空行和 footer MUST 保留。该规范化完整文本 MUST 作为不可变内容和同键比较依据。缺失、空白、不能构成有效 Conventional Commit 标题、含 NUL 或伪造受 Host 拥有的 Change trailer 的说明 MUST 返回明确参数拒绝，不保存半份请求、不派发复核、不先同步目标。新调用 MUST NOT 由 Agent 指定树、父提交、目标身份、author、committer 或 Change trailer。work report 缺少作者总结、实际验证或未解决缺口等必需结构 MUST 同样拒绝；它用于交接，不参与 Ready 判定。

Proof method: 通过真实 Ready 工具参数、Host 命令解释、Core 轮次/Review/Ready 事务和持久回执测试，覆盖首次提交、查询、并发、内容冲突、目标同步、拒绝下一轮、中断续作、reviewer 续作和重启恢复。

Expected observation: 只有当前 worker 的有效 ready 命令被解释为 WorkRoundSubmission；同键同内容返回原事实，同键不同内容无副作用；status 只读取；旧 worker 命令被拦截；成功事实在原事务内共同成立。

Verification conditions: 使用实际生产 Repository 和工具 handler，含非 ASCII 多行正文、破坏性 footer、重启、提交失败、同步 continue 后的新请求及真实 reviewer。

Proof limitations: 单测通过不等于真实 Agent 调用；代码复核通过、completed 或工具调用成功均不单独证明 Ready 或 Human Accept。

#### Scenario: Ready 复核仍在执行

- **WHEN** worker 发出 ready 命令且独立复核尚未完成
- **THEN** 请求 MUST 立即返回 working 与建议查询间隔；同键查询 MUST 返回实际状态
- **AND** 请求者 Turn 正常结束 MUST NOT 取消已受理 Review

#### Scenario: 重复提交或并发提交

- **WHEN** 同键同规范化说明和相同 work report 的 ready 命令被重试，或同一目标在工作轮次中收到新键
- **THEN** 前者 MUST 返回已保存轮次及原说明，后者拒绝
- **AND** 相同有效输入已有完整结果时 MUST 复用，不重复派发 reviewer

#### Scenario: submit 缺少或提供无效完整说明

- **WHEN** Agent 省略 commitMessage，或提交不合法标题、空白文本、NUL、受 Host 拥有的 `Sdable-Accept`/历史 `SDable-Accept` trailer
- **THEN** 工具 MUST 返回具体参数拒绝，原轮次与材料保持不变
- **AND** MUST NOT 自动生成默认消息、先同步目标或启动独立复核

#### Scenario: work report 缺失或无效

- **WHEN** Agent 的 ready 命令省略 work report，或缺少作者总结、实际验证或未解决缺口等必需结构
- **THEN** 工具 MUST 返回具体参数拒绝，不保存半份轮次、不派发复核
- **AND** work report MUST NOT 替代 commitMessage、Evidence 或正式 Review

#### Scenario: 同键更换提交说明

- **WHEN** 同一 requestKey 已保存说明 A，调用者提交规范化后不同的说明 B 或不同 work report
- **THEN** Host 与 Core MUST 一致拒绝载荷冲突，保留 A 及其原结果
- **AND** 此规则 MUST 覆盖工作中、已完成、失败和重启后的轮次

#### Scenario: 查询与换行规范保持确定

- **WHEN** Agent 查询已有轮次，或仅以等价 CRLF 与末尾换行形式重试同一说明
- **THEN** status MUST 返回原规范化说明与结果且不启动工作；等价重试 MUST 复用同一轮次
- **AND** 正文内容和破坏性 footer MUST 完整保留

#### Scenario: Ready 同步改变材料后重新提交

- **WHEN** Ready 的目标同步改变材料或留下需处理的冲突并返回 continue
- **THEN** MUST 不保存 Ready 请求、不消耗本获派区间的一次受理机会、不启动 Review；worker 在原 Session 处理现场并重新核对整个 Change
- **AND** 后续提交 MUST 使用适用于新基础的完整说明；未受理的 key 可以复用

#### Scenario: worker 发出 ready 命令

- **WHEN** 当前 worker 以新的 requestKey 发出完整 ready 命令
- **THEN** Host MUST 创建 WorkRoundSubmission，绑定实际 requester Session/Turn、Attempt、execution 和材料输入
- **AND** 材料前置满足时工具 MUST 返回 working，Coordinator MUST 在原 Turn 终态且释放后只派发一次独立 Review 或复用匹配结果
- **AND** worker MUST NOT 在同一 Session 内自行启动 repair 循环

### Requirement: Ready 依精确复核结果原子结算并交还请求者

Review 正式通过且 Candidate、Gate、材料和 Ready 谓词满足时，Core MUST 在既有同一事务中形成 Ready、完成 ImplementChange、保存轮次终态，并使用本轮规范化的 commitMessage。

无完整正式结果、Provider/工具/持久化失败或材料失效 MUST 保留 failed 与所属原因，不伪造 R 或代码否定，不累计成 Human blocker。结果交还和自动继续 MUST 复用现有执行/请求者关联、幂等与恢复边界。

已失败轮次的历史终态 MUST 保留；Human 显式接续其未完成 reviewer 时，仅恢复该审查的结果产出，不重开原轮次。恢复后的完整正式结果 MUST 可由后续明确 ready 命令按既有精确输入与结果选择规则复用，原 reviewer 与请求来源不得重绑。

#### Scenario: Ready 成功原子保存

- **WHEN** 精确 Candidate 的正式代码复核通过且 Core 形成 Ready
- **THEN** Ready、ImplementChange completed、WorkRound ready 和 Submission 关联 MUST 在同一事务提交，原 requester Session/Turn 和 Review 来源不改绑
- **AND** 提交后 Host 退出，重启 MUST 仍读取同一成功结果，同键不再派发

#### Scenario: Ready 成功事务失败

- **WHEN** Ready、ImplementChange、WorkRound 或 Submission 的任一相关 SQLite 写入失败
- **THEN** 整个成功事务 MUST 回滚，Change 保持 Running 且不留下半份 completed/ready
- **AND** 原失败、continue 与 Human Stop 语义保持

#### Scenario: 有效拒绝到达工作 Session

- **WHEN** reviewer 正式提交本轮 Codebase 或 Requirement 未通过
- **THEN** WorkRound MUST 结束，Coordinator MUST 开启下一轮新 worker Session，并把同一 Review 引用、代码原因和逐 R 结论放入 handoff
- **AND** Change MUST 保持 Running，旧 worker Session MUST 可读但不得推进当前轮次

#### Scenario: 系统故障不要求修改证据

- **WHEN** 尚无可用完整结果且 reviewer 未提交、Provider 失败、工具不可用或保存失败
- **THEN** 回执 MUST 为 failed，保留未提交事实或真实故障的所属身份、原因和恢复方向
- **AND** 已持久显式失败或 reviewer Session 不可恢复时 MUST NOT 自动续作；未出现显式失败且可恢复时只续作原 reviewer 一次
- **AND** MUST NOT 返回虚构补证意见或把系统失败包装成 R/Codebase 否定

#### Scenario: 复核通过后仍检查 Ready 条件

- **WHEN** codebase 正式通过，但材料、Candidate 或适用 Gate 条件尚不成立
- **THEN** 系统 MUST 保留正式结果并返回实际后续结果，不能从代码通过推断 Ready

#### Scenario: 复核输入在执行期间变化

- **WHEN** 提交新结果时材料、提交说明、要求、Human 意见或该未完成轮次规则不满足接纳条件，或消费已完成结果时其精确语义输入已变化
- **THEN** 请求 MUST 明确失败并保留历史，不包装为对当前材料的语义否定
- **AND** 已完成正式结果 MUST NOT 仅因 App 或规则升级而失效

#### Scenario: 回执重读与历史不可用

- **WHEN** 回执丢失、worker 重新打开或 reviewer 聊天历史不可恢复
- **THEN** 合法查询 MUST 返回同一轮次及持久正式结果，不重新派发、不补造聊天
- **AND** 已失败轮次 MUST 保持 failed 及原失败历史

#### Scenario: 复用执行回执仍交还实际请求者

- **WHEN** 后续 worker Session 复用同一 ImplementChange execution 发出 ready 命令
- **THEN** 轮次 MUST 保留实际 requester Session/Turn；意见、结果来源和导航属于本次调用方
- **AND** 不将新结果归到 receipt 初始 Session 或同 Change 任意 Turn

#### Scenario: 接续结果不改写已失败 Ready

- **WHEN** 原 Ready 轮次已 failed，Human 在原 reviewer 完成显式接续并保存完整结果
- **THEN** 原轮次查询 MUST 仍返回原 failed 及失败历史
- **AND** 保存结果 MUST NOT 自动形成 Ready、恢复 worker 或改写旧轮次

#### Scenario: 新 Ready 复用接续后的正式结果

- **WHEN** worker 明确以新 requestKey 发出 ready 命令，精确语义输入与原 reviewer 已保存完整结果匹配
- **THEN** Host/Core MUST 按既有结果选择规则复用该结果，不再派发替代 reviewer
- **AND** Codebase 否定仍返回正式 continue，通过仍检查 Candidate 和其他 Ready 条件

#### Scenario: 请求者结束后的原 Ready 成功结算

- **WHEN** 原轮次仍 working，请求者实际 Turn 已终态且释放，reviewer 提交的完整结果有效且代码通过
- **THEN** Host/Core MUST 允许原轮次继续 Candidate/Ready 检查，并在同一事务提交成功事实
- **AND** 请求已取消、Change/Attempt 或精确依据已失效时仍 MUST 拒绝

### Requirement: Coordinator 按当前轮次与正式结论交接新 worker

Coordinator MUST 解释当前 worker 的 ready/blocker 命令；已受理 Ready 或尚未解决的 worker blocker 不得再接纳相反信号。Coordinator MUST 决定本轮继续、新 worker 轮次、reviewer 续作或停止。旧 worker 或非当前 worker 的 ready/blocker 命令 MUST 被拦截，不得创建或推进当前 WorkRound；其普通 Human 对话 MAY 作为独立 Session 处理。新 WorkRound MUST 由 Coordinator 根据当前 Attempt、材料、Review 和 Ready 事实决定，并使用新的 worker Session。worker MUST NOT 自行形成 Ready 或在同一 Session 内循环 repair。

Review 正式拒绝，或通过但存在可由 worker 修复的机械缺口时，Coordinator MUST 结束本轮并开启下一轮，交接现场、上一轮 work report、完整失败项和正式 Review 引用；只有 Human-only 条件才 MUST 形成 blocker。不可由 worker 修复且非 Human-only 的系统/瞬态失败 MUST 保留原失败和有界恢复/停止，不得伪造否定或自动开新轮次。

#### Scenario: 代码修复后形成新一轮复核

- **WHEN** 本轮正式意见要求修复并改变精确输入
- **THEN** Coordinator MUST 关闭旧轮次并开启新 worker Session，交接旧 Review 和上一轮 work report
- **AND** 新 worker MUST 使用新 requestKey；旧代码结论 MUST NOT 授权新输入
- **AND** 相同未改输入 MUST NOT 无界自动派发直到通过

#### Scenario: Ready 谓词机械失败开启下一轮

- **WHEN** Review 通过，但 Ready 谓词存在可由 worker 修复的机械缺口
- **THEN** Coordinator MUST 生成确定性结论并开启下一轮
- **AND** handoff MUST 说明具体缺口和需要重新验证的内容

#### Scenario: 新 worker 使用当前 Agent

- **WHEN** Coordinator 开启新 worker 轮次
- **THEN** 新 Session MUST 复用当前 Attempt/Workspace，并使用当前默认 Agent/模型/权限选择
- **AND** MUST NOT 重新绑定或复用旧 Session 的 Provider binding
- **AND** 没有可用 Agent/Provider 时 MUST 形成 blocker

#### Scenario: 旧 worker 命令被拦截与普通对话

- **WHEN** 已完成轮次的旧 worker 发出 ready/blocker 命令，或 Human 与其普通对话
- **THEN** 旧 worker 的 ready/blocker MUST 被拦截，不得创建或推进当前 WorkRound
- **AND** 普通对话 MAY 作为独立 Session 继续，不改变 WorkRound 状态
- **AND** 新 WorkRound MUST 只由 Coordinator 根据当前事实决定

### Requirement: 工作轮次依原角色的 Turn 结果恢复与续作

独立 reviewer MUST 等待原请求实际 worker Turn 的持久终态与 Host 运行占用释放；此后只按原请求身份派发或复用已有完整结果。

worker Turn 被证明为 Interrupted、Unknown 或 Provider/传输类失败时，Coordinator MUST 优先在原 worker Session 上续作一次，要求先核对不确定副作用；原 Session 无法恢复或续作仍无可用结果时 MUST 开启新 worker 轮次。worker 正常 Completed 但没有 ready 或 blocker 命令时 MUST 视为 incomplete 并开启新 worker 轮次。worker 已发出 ready 命令后才中断的，MUST 继续该轮次 Review，不得重开 worker 或重复提交。

reviewer Turn 没有提交正式结论且未出现持久显式失败时，Coordinator MUST 在原 reviewer Session 上续作一次，保持原审查输入和来源；仍无结论时 MUST 停止并形成带恢复入口的 blocker，不得自动创建替代 reviewer。已持久显式失败或不可恢复时 MUST NOT 自动续作。

Host 重启后，Coordinator MUST 从持久 WorkRound/Submission/Review/Turn/Ready 事实重建当前阶段。已存在完整 Review 结果且尚未结算的轮次 MUST 只按该结果确定性结算，不重新派发 reviewer；缺少 Review 结果或 worker Turn 未终态时 MUST NOT 在重启暂停状态自动创建 Agent Turn；用户明确 play 或显式恢复后最多推进一次安全续作。已交付或已终止的轮次 MUST NOT 重放。

#### Scenario: Host 在复核期间重启

- **WHEN** Host 恢复一个无终态 WorkRound
- **THEN** 已存在完整 Review 结果且尚未结算时 MUST 只按该结果确定性结算，不重新派发 reviewer
- **AND** 缺少结果或 worker Turn 未终态时 MUST NOT 在重启暂停状态自动创建 Agent Turn；明确 play 或显式恢复后最多推进一次安全续作

#### Scenario: reviewer 未交结论自动续作

- **WHEN** reviewer Turn 没有提交正式结论且未出现持久显式失败
- **THEN** Coordinator MUST 在原 reviewer Session 上续作一次，保持原审查输入和来源
- **AND** 仍无结论时 MUST 停止并形成带恢复入口的 blocker

#### Scenario: worker 中断后续作

- **WHEN** worker Turn 被证明为 Interrupted、Unknown 或 Provider/传输类失败，且本轮尚无 ready/blocker 命令
- **THEN** Coordinator MUST 在原 worker Session 上续作一次，要求先核对不确定副作用
- **AND** 原 Session 无法恢复或续作仍无可用结果时 MUST 开启新 worker 轮次

#### Scenario: worker 已提交后中断

- **WHEN** worker 已发出 ready 命令，随后 Turn 被中断、Unknown 或 Provider 失败
- **THEN** 系统 MUST 继续该轮次 Review，不得重新打开 worker、重复提交或派发新 worker
- **AND** 结果仍按该命令的精确输入和来源结算

#### Scenario: worker 正常结束但未交终态

- **WHEN** worker Turn 正常 Completed，但没有 ready 或 blocker 命令
- **THEN** Coordinator MUST 把该轮次视为 incomplete，开启新 worker 轮次，并交接当前 Workspace 和上一轮可用的 work report

#### Scenario: 已受理请求等待精确 Turn 释放

- **WHEN** Ready 已受理但其实际 worker Turn 仍在运行或结算后仍持有 Host 占用
- **THEN** Host MUST 保留该请求且不得启动 reviewer
- **AND** 该 Turn 终态已提交且释放后，Coordinator MUST 在自动推进允许时只为原请求派发一次 reviewer 或复用精确匹配的已保存 Review

### Requirement: 工作轮次的阻塞与暂停约束后续自动派发

`report_blocker` MUST 暂停当前轮次而不是结束它。Human 处理 blocker 并选择继续时 MUST 按既有 sourceSessionId 接续原 worker；不得自动开新轮次或把普通 Assistant 文本当作 blocker。

自动化 MUST 在没有进展时停止：相同材料、相同失败理由或相同中断连续出现，或出现认证、权限、Workspace/Attempt 失效、Human-only 条件时，Coordinator MUST 停止自动轮次并形成带轮次历史的 blocker。自动续作预算 MUST 是内部策略，不要求 Human 配置；有进展时 MUST 重置。Human Stop、pause、接管或 Done MUST 阻止后续自动续作和新轮次。

Human pause 之后 MUST 不擅自恢复 worker 或 reviewer。

#### Scenario: 暂停期间保留结果但不自动续跑

- **WHEN** Human pause 发生在复核派发前、结果交还前或代码否定后
- **THEN** Host MUST 保留可读结果并拒绝新的自动派发
- **AND** 新的明确用户动作 SHALL 通过新有效命令允许工作；读取回执或打开结果 SHALL 不恢复运行

#### Scenario: blocker 暂停轮次

- **WHEN** worker 通过受控操作提交一个确实需要 Human 决策或权限的 blocker
- **THEN** 系统 MUST 持久保存交互和真实原因，WorkRound MUST 保持活动但暂停自动推进
- **AND** Human 处理并继续时 MUST 按既有 sourceSessionId 接续原 worker

#### Scenario: Human Stop 或暂停阻止自动推进

- **WHEN** Human Stop、pause 或接管发生在续作或新轮次之前
- **THEN** Coordinator MUST 不唤醒 worker、不继续 reviewer、不开启新轮次
- **AND** 正式结果和轮次历史 MUST 保持可读；恢复后 MUST NOT 静默补发旧轮次

#### Scenario: 托管暂停或接管不阻止 WorkRound

- **WHEN** 托管 pause 或接管发生在续作或新轮次之前
- **THEN** Coordinator MUST NOT 因该托管状态停止 WorkRound 自动推进
- **AND** 只有 Change 范围 WorkRound pause、Stop、Done/Cancelled、Human-only 或无进展 MUST 停止

#### Scenario: 无进展停止

- **WHEN** 相同材料、相同失败理由或相同中断连续出现且没有进展
- **THEN** Coordinator MUST 停止自动续作和自动轮次，形成带轮次历史的 blocker
- **AND** 自动续作预算 MUST 不暴露为用户设置，有真实进展时 MUST 重置

### Requirement: Ready 工具结果独立于请求业务终态

Ready MCP SHALL 在统一工具结果中保持既有 submit 与 status 分离。submit 成功 SHALL 仅表示请求已持久受理、已按原身份回读或返回了无需受理的前置处理结果，status 成功 SHALL 仅表示既有请求读取成功。working、completed、continue、ready 和 failed SHALL 保留在既有领域 data 内，不派生第二套状态或报告资格。正式复核、精确 Candidate 与原子 Ready 提交继续服从原 owner。

Ready 提交阶段的 Host 同步 SHALL 把已识别的 Git 前置结果（例如工作区存在未提交或未跟踪内容、内容冲突、未完成操作或材料依据变化）作为业务结果结算，SHALL NOT 创建 `agentToolFailed` 或其他故障身份。前置结果 SHALL 在 submit 直接返回 `status=continue`、稳定原因、实际材料事实和可执行指引；不得保存 Ready 回执或启动 Review。只有 Git 不可用、权限、I/O、进程启动、输出解析或内部读取失败等已声明异常 SHALL 保留故障身份并按既有异常旁路报告。既有 `failed` 回执 SHALL 保持原值，不因本规则改写、重放或重新上报。

#### Scenario: 持久受理和状态读取成功

- **WHEN** submit 已持久接纳，或 status 读取 working、completed/continue、completed/ready 或 failed 回执
- **THEN** 工具 SHALL 返回 isError=false、说明实际完成范围的 message 和原回执 data
- **AND** 查询 SHALL 不重复派发，读取 failed SHALL 不重新上报该历史失败或将其改写为本次调用失败

#### Scenario: 准入或查询条件拒绝

- **WHEN** submit 违反已有工作请求、目标阶段、权限或精确身份条件，或 status 指向不属于允许范围的请求
- **THEN** 工具 SHALL 返回 isError=true 及 owner 的具体拒绝原因，保留原请求与业务状态
- **AND** 常规拒绝 SHALL 默认不报告，不建立 Human blocker，也不得扩大查询权限

#### Scenario: 异步执行异常与首次观察

- **WHEN** 已受理工作随后遇到真实执行异常，或 UI 首次通过精确快照观察该当前请求尚未报告的异常
- **THEN** 原领域 owner SHALL 保存真实失败与发生身份，并通过既有旁路履行一次报告义务
- **AND** 后续 status、历史读取或关闭后重读 SHALL 不产生新的异常身份，已有正式结果和恢复边界 SHALL 保留

#### Scenario: 未提交结果不冒充系统故障或语义否定

- **WHEN** reviewer 因常规拒绝后结束且没有完整正式结果
- **THEN** Ready SHALL 保留 failed 与未提交事实，status SHALL 成功返回该事实
- **AND** SHALL NOT 从 failed 推断系统异常、编造证据缺口、自动恢复已停止工作或无界重试直到通过

#### Scenario: 同步发现工作区存在未提交内容

- **WHEN** Ready 受理前所需的 Host 同步观察到 Change 工作区存在 tracked、untracked 或 conflict 内容
- **THEN** submit SHALL 返回 `status=continue`、原因 `workspaceDirty`、实际路径和处理后重试的指引；status SHALL 找不到该次未受理请求
- **AND** submit SHALL 返回 isError=false，SHALL NOT 产生 errorId、incident 或故障通知
- **AND** 系统 SHALL NOT 自动提交、暂存、清理、重置或丢弃工作区内容

#### Scenario: 同步前置结果与真实故障分离

- **WHEN** 同一同步因 Git 不可用、权限、I/O、进程启动或内部读取失败而无法完成
- **THEN** 请求 SHALL 保留稳定故障身份并按既有异常通道报告，SHALL NOT 结算为 continue
- **AND** 失败事实与恢复边界 SHALL 按既有规则保留，不自动重试或重放

### Requirement: Ready 复核与 Candidate 固定本次请求的提交说明

现有独立代码复核 SHALL 同时检查说明与完整改动的一致性，将说明纳入该轮精确输入和结果复用依据。格式校验 SHALL NOT 代替语义复核；说明错误 SHALL 作为现有正式代码复核的具体缺口返回，允许在原范围以新请求修正，不转成 R 全绿门禁或 Human blocker。Candidate SHALL 绑定本次请求的不可变说明及适用复核，SHALL NOT 查找同一 Change 的最新说明。仅修改说明也 SHALL 形成新的相关复核输入；既有 Evidence 和 R 事实 SHALL 保留其原含义。

#### Scenario: 格式合法但语义错误

- **WHEN** commitMessage 语法合法却与实际改动不符、遗漏破坏性影响或声称未验证结果
- **THEN** 独立 reviewer SHALL 在原正式结果中说明具体缺口，Ready SHALL 按既有 completed/continue 规则交还实际 worker
- **AND** 新一轮 worker SHALL 以新 requestKey 修正说明并重新请求，不修改原请求或自授通过

#### Scenario: 仅提交说明变化也拒绝旧复核

- **WHEN** 文件材料未变，但新请求的规范化提交说明与已有复核输入不同
- **THEN** 系统 SHALL 重新核对该相关输入，不复用未审查该说明的通过结论
- **AND** 先前 Review、请求和 Candidate SHALL 保留原内容与身份，不能绑定另一请求的较新说明

### Requirement: 工作轮次身份、持久化与恢复

WorkRound、WorkRoundSubmission 和 RoundHandoff SHALL 按当前 Attempt 持久化。WorkRound SHALL 至少保存 roundId、attemptId、changeId、ordinal、workerSessionId、submissionId、reviewSessionId、outcome（仅关闭时）和 handoffId；session roster、阶段、active Turn、队列状态和 Review/Ready 结果 SHALL 从各自 owner 事实派生，SHALL NOT 复制为第二份权威。轮次 identity SHALL 稳定，重启、通知重复或工具重试 SHALL NOT 创建重复轮次或重复 Review。

一个 Attempt SHALL 同时只有一个活动 WorkRound 和一个写入 worker。新 worker SHALL 在旧 worker Turn 终止、写入结算和旧 Session 收束后启动。Attempt 变化或 Coordinator 开启新轮次时，旧轮次的 pending Handoff SHALL 不再可交付，历史 SHALL 保留。RoundHandoff SHALL 持久保存来源轮次、原因、失败项、完整 Review 引用、上一轮 work report 和 material basis，并 SHALL 作为新 worker 的初始 Turn 上下文交付一次；SHALL NOT 使用队列预设、旧聊天注入或持久通知 Store。

Host 重启后，Coordinator SHALL 从持久 WorkRound/Submission/Review/Turn 事实重建当前阶段；已交付或已终止的轮次 SHALL NOT 重放；未交付且可安全恢复的轮次 SHALL 只推进一次。Coordinator SHALL NOT 持久化可从 owner 事实重建的 session roster、阶段快照或 Review/Ready 状态。

#### Scenario: 重启重建轮次

- **WHEN** Host 重启或 Project 重新打开
- **THEN** Coordinator SHALL 从持久事实重建当前 WorkRound、current Attempt 和活动 Session
- **AND** 已交付轮次 SHALL NOT 重放，未交付且可安全恢复的轮次 SHALL 最多推进一次

#### Scenario: 重复通知或重试

- **WHEN** 同一轮次收到重复通知、工具重试或并发推进
- **THEN** 稳定 roundId 和 submission identity SHALL 使结果收敛为同一轮次
- **AND** SHALL NOT 创建第二个 reviewer、第二个 pending Handoff 或并发 worker

#### Scenario: Attempt 变化或新提交取代

- **WHEN** Change 进入新 Attempt，或 Coordinator 开启新一轮 worker
- **THEN** 旧轮次的 pending Handoff SHALL 不再可交付
- **AND** 旧轮次、Review 和 Session SHALL 保留为历史
- **AND** 新轮次 SHALL 使用自己的 identity 和当前材料

#### Scenario: 同一 Attempt 只有一个活动轮次

- **WHEN** 当前 Attempt 已有活动 WorkRound 或写入 worker
- **THEN** 系统 SHALL NOT 创建第二个活动轮次、第二个写入 worker 或并行 reviewer
- **AND** 新的 ready/blocker 命令 SHALL 按当前 worker 和轮次规则处理

#### Scenario: 旧 worker 历史与普通对话

- **WHEN** 一轮工作已结束并开启下一轮
- **THEN** 旧 worker Session SHALL 保持可读历史并 MAY 接受普通 Human 对话
- **AND** 其 ready/blocker 命令 SHALL 被拦截，当前活动 worker/reviewer SHALL 由当前 WorkRound 唯一确定

#### Scenario: Handoff 只交付一次

- **WHEN** 新 worker 轮次已交付其 RoundHandoff，或该轮次被 Coordinator 开启的新轮次或新 Attempt 取代
- **THEN** 同一 Handoff SHALL NOT 重复交付或重新注入
- **AND** 已交付/被取代的历史 SHALL 保持可读

#### Scenario: 可安全恢复的轮次最多推进一次

- **WHEN** 重启后存在未交付且可安全恢复的轮次
- **THEN** Coordinator SHALL 只推进一次续作或新轮次
- **AND** 原 Provider 无法恢复或 Agent 已切换时 SHALL 直接开启新 worker 轮次
- **AND** 已交付或已终止的轮次 SHALL NOT 重放

## ADDED Requirements

### Requirement: WorkRound 从当前事实统一推进

Coordinator SHALL 让 Play、Turn 释放及恢复后的观察使用同一个当前事实推进入口；每次在原 Change 推进锁下读取当前 Attempt、轮次及其绑定请求，决定等待、复用正式 Review、派发或结算。读取 SHALL 使用已知 Project 和当前轮次关系，不为定位原执行遍历其他 Project，也不为选择当前轮次装配全部历史或 Session/Accept 展示。最终副作用 SHALL 继续由原 owner 在暂停、身份与精确材料条件下准入。未提交请求的 Worker 故障 SHALL 在原故障 owner 完成分类后才决定恢复。

#### Scenario: 已受理请求不依赖回执说明或结算先后

- **WHEN** Ready 属于当前 WorkRound，原 Turn 已持久终止并释放，执行回执仍 active 或已结算且说明文字发生变化
- **THEN** 相同结构化事实 SHALL 得到相同的独立审查资格，回执说明 SHALL 仅供诊断
- **AND** 明确停止所取消的原请求、已变更 Attempt 和材料仍 SHALL 被原 owner 拒绝

#### Scenario: 多入口重复唤醒同一轮次

- **WHEN** Play、释放通知或恢复观察重复唤醒相同当前轮次
- **THEN** Coordinator SHALL 使用同一推进判断，并沿当前 Project、轮次和请求定位原记录
- **AND** 活 Turn 或未释放占用 SHALL 等待，已保存正式结果 SHALL 复用，重复唤醒 SHALL 不重复派发

#### Scenario: 派发期间暂停或失败后恢复

- **WHEN** 推进观察后、实际 Turn 准入前发生暂停，或原 Worker/Reviewer 失败及 Host 重启
- **THEN** 实际准入 SHALL 尊重最新暂停，保留原请求、错误和派发身份
- **AND** 重启 SHALL 默认暂停；明确 Play 后 SHALL 依据原事实恢复一步，不重放已提交结果或绕过有界恢复预算

#### Scenario: Ready 在正式审查前交还 Worker

- **WHEN** 已受理 Ready 保存了 continue 结果但尚无正式 Review，完成回调、Play 或释放观察推进该请求
- **THEN** Coordinator SHALL 保留原请求结果，把当前轮次结算为 incomplete 并交接给下一 Worker
- **AND** SHALL NOT 把缺少正式 Review 的 continue 当作审查拒绝；已有正式 Review 的结果与机械缺口 SHALL 继续使用原审查结算规则
- **AND** 相同材料反复交还 SHALL 沿既有无进展规则停止，不因唤醒入口不同改变轮次结果
