## RENAMED Requirements

- FROM: `### Requirement: 应用退出使用统一活动工作确认`
- TO: `### Requirement: 应用退出统一收束实际受管资源`
- FROM: `### Requirement: 确认退出复用领域收束与统一进程回收`
- TO: `### Requirement: 正常与强制退出复用资源所有者`

## MODIFIED Requirements

### Requirement: 应用退出统一收束实际受管资源

正常退出请求 SHALL 先审查本实例的活动工作，有活动工作时在 Human 明确确认后才开始中断，无活动工作时直接正常关闭。Host SHALL 通知既有资源所有者、等待任务与进程回收并完成必要保存；本轮退出意图 SHALL 保留到完成或 Human 返回应用。退出范围 SHALL 来自实际所有者，不得以项目是否打开、业务清单是否可读或无关联的全局进程数量推断无法关闭。

#### Scenario: 退出时存在活动 Agent

- **WHEN** Human 正常退出且某个 Session 有进行中的 Turn
- **THEN** Host SHALL 列出活动 Turn 并先征求 Human 决定
- **AND** 只有确认后才请求所属 Provider 正常取消与 Turn 收束，并显示关闭进度

#### Scenario: 退出时只有独立 Process 工作

- **WHEN** 没有活动 Agent，但有安装、验证、排队任务或活动 Service
- **THEN** Host SHALL 列出活动工作，Human 确认后才通知实际资源所有者停止、等待及回收
- **AND** 取消时 SHALL 恢复准入并保留活动工作

#### Scenario: 多项目 Agent 与 Process 同时运行

- **WHEN** 多 Project 或无 Project 范围的工作与附属进程同时存在
- **THEN** Host SHALL 覆盖所有实际所有者，独立资源的关闭不得被另一资源的等待或失败跳过
- **AND** 依赖资源 SHALL 按保存与关闭需要排序，同一共享连接或子进程 SHALL 只由其所有者回收

#### Scenario: 退出时仅有空闲辅助进程

- **WHEN** 只有空闲连接、启动探测或辅助进程
- **THEN** Host SHALL 自动通知并有界收束，完成后直接退出
- **AND** 需要等待时 SHALL 显示真实关闭阶段，不要求中断确认或虚构完成百分比

#### Scenario: 退出清理进度可恢复

- **WHEN** 关闭中或有资源仍待关闭，前端错过事件或重新挂载
- **THEN** 前端 SHALL 从同一 Host 请求回读阶段、剩余资源、通知及真实诊断
- **AND** SHALL NOT 依赖前端延迟重试、自行推断完成或一次性通知

#### Scenario: 已完成 Change 留有等待输入的历史执行

- **WHEN** Change 已进入 Done 或 Cancelled，历史 ActionExecution 仍记录 needsInput，且没有实际运行的资源
- **THEN** 历史记录 SHALL NOT 阻止正常关闭或触发强制关闭提示
- **AND** Host SHALL 完成实际资源与必要保存的收束后退出

#### Scenario: 退出确认列出具体阻碍项

- **WHEN** 正常关闭已给资源有界机会，仍有任务、进程或 Preview 未结束
- **THEN** Host SHALL 提供具体剩余资源及原因，界面 SHALL 以通知说明并提供继续关闭、返回应用和选择强制退出
- **AND** “工作会被强制中断”的风险确认 SHALL 仅在 Human 选择强制退出后出现；预期等待或拒停 SHALL NOT 被包装为系统错误

#### Scenario: 未打开项目不等于本实例存在活动工作

- **WHEN** 已注册 Project 尚未打开、准备失败、离线或已移除
- **THEN** Project 状态 SHALL NOT 成为关闭本实例实际受管资源的前置门禁
- **AND** 有实际资源时 SHALL 由其已有所有者关闭；未知外部资源不得被冒认为本实例资源或按猜测 PID 终止

#### Scenario: 未打开项目与空闲 ACP 连接并存

- **WHEN** Project 未打开而本实例持有空闲 ACP 连接
- **THEN** Host SHALL 直接调用连接所有者关闭与回收，不读取该 Project 作为前提
- **AND** 仍在关闭的连接 SHALL 成为具体通知，真实关闭或保存失败 SHALL 保留原诊断

#### Scenario: 未打开项目与有限启动探测并存

- **WHEN** Projects 刚出现、Project 尚未激活，Agent 可执行文件或版本探测仍运行且 Human 正常退出
- **THEN** 已接纳探测 SHALL 收到关闭通知并由原所有者等待回收，后续探测与刷新续跑 SHALL 停止接纳
- **AND** SHALL NOT 因全局子进程计数与未打开 Project 组合而拒绝退出；无需 Human 再次触发退出

#### Scenario: 退出审查首次失败

- **WHEN** 仅资源名称或展示清单所需的业务读取失败，但实际所有者仍能核实资源范围并完成关闭
- **THEN** Host SHALL 使用所有者可确认的身份继续正常关闭，展示读取失败不得成为退出前置门禁
- **AND** 关闭所必需的身份核查、领域收束或保存确实失败时 SHALL 保留原诊断，并继续其他独立所有者的关闭

### Requirement: 退出审查与执行准入保持一致

Host SHALL 在接受正常退出时关闭新顶层工作准入，并与资源登记保持一致。已接纳工作的取消、收束、回收与必要保存 SHALL 仍可执行。返回应用 SHALL 恢复可安全恢复的准入；已停止工作不得自动重跑，UI 不拥有退出状态。

#### Scenario: 退出与新任务接纳同时发生

- **WHEN** 新执行、后台探测刷新或资源启动与退出并发
- **THEN** 它 SHALL 要么先登记并被关闭流程覆盖，要么在启动前被拒绝或取消
- **AND** 已接纳工作的必要停止子步骤 SHALL 可执行，退出完成后不得出现迟到子进程

#### Scenario: Human 取消退出

- **WHEN** 正常关闭尚有剩余资源，Human 选择返回应用
- **THEN** Host SHALL 解除本轮退出准入限制并保留实际剩余资源的所有权
- **AND** 已完成的停止或保存 SHALL NOT 被回滚或自动重新启动；仍有冲突的资源继续使用其既有准入规则

#### Scenario: 等待确认时活动工作自然结束

- **WHEN** 剩余资源通知或强制确认可见期间资源自然结束
- **THEN** Host SHALL 按实际所有者结果刷新剩余项并继续原关闭意图
- **AND** 全部资源与必要保存已收束时 SHALL 正常退出，不要求强制中断已结束工作

#### Scenario: 返回应用后的旧关闭结果迟到

- **WHEN** Human 已返回应用或建立新的退出请求，而旧关闭观察者、取消回调或租约释放迟到
- **THEN** 旧回调 SHALL 只结算其原有资源及匹配身份，不得结束应用、改写新退出请求或释放新租约
- **AND** 已发生的停止结果 SHALL 保留，不得自动重跑工作以恢复旧状态

#### Scenario: 退出期间仍需启动关闭子命令

- **WHEN** 已接纳资源的正常关闭或必要保存需要执行所属清理子命令
- **THEN** Host SHALL 允许该有明确所有者的子步骤在业务准入关闭时继续，并保持登记、期限与真实回收
- **AND** 清理入口 SHALL NOT 接纳新业务工作；子步骤未收束时不得报告应用关闭完成

### Requirement: 正常与强制退出复用资源所有者

正常与强制退出 SHALL 共用既有资源所有者。获准正常关闭后，Host SHALL 通知原 owner 并有界观察；超过观察期限仍有已知资源时提供待关闭通知。明确选择强制退出后，原 owner 尽力终止并回收已证明归属的残留，再结束本应用。不得建立平行的 Turn、Action、Service 生命周期或无归属的 PID 扫描器。

每次观察 SHALL 绑定原资源及单调截止时间。进度与退出判断 SHALL 消费同一报告，区分通知已接受、实际回收、结果接收、必要保存和失败。Human 可明确继续观察；通知或超时不授予强制权限，也不能证明成功。

#### Scenario: Human 确认停止并退出

- **WHEN** 正常关闭后仍有资源，Human 明确确认强制退出
- **THEN** Host SHALL 复用所有者执行强制终止和有界回收，再结束本应用
- **AND** 已产生的对话、回执与保存结果 SHALL 保留；未保存或未核实结果不得标记为正常关闭成功

#### Scenario: 正常停止超过宽限期

- **WHEN** 正常停止通知后某个受管资源在宽限期内仍未结束
- **THEN** Host SHALL 将其作为待关闭资源通知，说明实际对象并允许继续关闭、返回应用或选择强制退出
- **AND** SHALL NOT 在首轮正常退出中直接升级为无提示强杀，也不得把发送通知当作清理完成

#### Scenario: 一个所有者缓慢不延迟其他独立关闭通知

- **WHEN** 多个独立资源需要关闭，其中一个等待、拒停或实际失败
- **THEN** 其余独立所有者 SHALL 先获得关闭请求，不得等待该资源耗尽宽限后才被通知
- **AND** 同一所有者内部 SHALL 保留协议取消、依赖资源和必要保存的顺序；强制阶段亦不得因首项超时跳过其他所有者

#### Scenario: 关闭请求遇到正在使用的资源所有者

- **WHEN** 资源的操作锁、停止围栏或协议调用仍被已接纳工作占用
- **THEN** 所有者 SHALL 先接受本轮正常关闭策略，并以有界等待或待关闭结果保留实际资源
- **AND** SHALL NOT 将预期忙态改成系统错误、无限阻塞退出控制请求，或绕过该所有者直接强杀

#### Scenario: 接受停止请求后仍有收束责任

- **WHEN** 原 owner 已接受停止请求，但子进程、输出读取、结果接收或所属必要记录仍未完成
- **THEN** Host SHALL 保留该 owner 和具体未完成责任，不把通知成功或观察句柄返回投影为关闭完成
- **AND** 只有原 owner 核实所属全部后置条件后，才可报告该范围收束；领域记录的完成仍由原领域权威确认

#### Scenario: 关闭报告同时包含剩余资源与真实失败

- **WHEN** 一轮关闭中有资源正常收束、有资源仍待关闭，同时有资源的关闭或必要保存真实失败
- **THEN** owner 报告 SHALL 同时保留剩余项、原结构化错误及适用的恢复说明，其他独立 owner SHALL 继续关闭
- **AND** 进度与最终退出判断 SHALL 消费同一报告语义，不能因外层错误而遗失待关闭项，也不能因有待关闭项而隐藏真实失败

#### Scenario: 关闭观察耗尽预算后仍保留所有权

- **WHEN** 同一次关闭观察耗尽预算而原 owner 仍有执行、结果接收或保存责任
- **THEN** Host SHALL 有界返回可定位的待关闭事项，保留原 owner、已完成事实及受监督结果接收，内部重复等待 SHALL NOT 延长本窗口的截止时间
- **AND** 原操作的真实超时或处理失败 SHALL 保留原错误；观察到期本身 SHALL NOT 自动强杀、丢弃任务或宣称收束
- **AND** 后续明确继续关闭 SHALL 仅重新观察或推进未完成责任，不重复已完成的停止、记录提交或业务执行

### Requirement: 退出完成以清理与必要持久化成功为条件

正常退出 SHALL 等待实际受管资源收束及必要持久化完成。预期等待、拒停或未到安全边界 SHALL 作为具体待关闭通知；关闭所必需的协议、存储或系统操作错误 SHALL 保留稳定身份和诊断，同时继续其他独立资源的关闭。正常关闭未完成时 SHALL 提供可回读的继续关闭、返回应用与显式强制退出路径；不得用推测的所有权或无关 Project 状态制造退出阻塞。

#### Scenario: 残留资源无法清理

- **WHEN** 已向资源发出正常关闭通知，仍有可定位的资源未结束或结果未知
- **THEN** Host SHALL 保留真实所有权和剩余状态并告知用户，不将预期拒停构造成错误
- **AND** 重试 SHALL 只处理仍待收束资源，不误杀无关进程，不重新启动已结束资源

#### Scenario: 退出收束记录保存失败

- **WHEN** 进程已结束但必要 Turn、Action 或 Service 记录确实保存失败
- **THEN** Host SHALL 保留原始结构化错误并继续其他独立资源的回收
- **AND** 重试 SHALL 重新核查并补齐保存，显式强制退出 SHALL 说明未保存风险；不得重跑已结束业务命令

#### Scenario: Human 在退出清理失败后选择强制退出

- **WHEN** 正常关闭已有剩余资源或真实失败，Human 选择并确认强制退出
- **THEN** Host SHALL 先尽力通知所属所有者强制终止和有界回收，然后结束本应用实例
- **AND** 确认 SHALL 说明剩余工作会被强制中断、未保存记录可能丢失或外部资源可能残留
- **AND** 尚未尝试正常关闭时 SHALL 拒绝强制退出命令；强制退出不得冒充正常清理成功

#### Scenario: 资源身份不能核实

- **WHEN** 关闭所必需的资源身份不符、PID 已复用或原有归属证据无法核实
- **THEN** 所有者 SHALL 保留真实诊断与恢复材料，不得按猜测终止外部资源或宣称已回收
- **AND** 该失败 SHALL NOT 阻止其他已证明归属的独立资源关闭；显式强制也不授予误杀未知资源的权限

### Requirement: 所有正常退出入口共用同一决策

菜单、快捷键、平台退出与应用内正常退出请求 SHALL 进入同一 Host 退出审查入口。重复请求 SHALL 合并；最小应用壳与业务状态建立后 SHALL 共用同一协调器。关闭或最小化主窗口的既有行为 SHALL 保持不变。

#### Scenario: macOS Dock 退出

- **WHEN** Human 从 macOS Dock 选择退出
- **THEN** AppKit 请求 SHALL 进入同一 Host 退出审查，存在活动工作时先取得 Human 同意再通知 owner
- **AND** 只有正常关闭后实际剩余的 Preview 等资源才可触发强制退出选择

#### Scenario: 重复退出或前端暂不可用

- **WHEN** 正常关闭进行中重复触发退出或 Webview 暂不可用
- **THEN** Host SHALL 继续同一关闭流程，复用原请求并保留所需中断授权，不重复启动关闭任务
- **AND** 需要强制退出时 SHALL 保留剩余状态与 Human 决策边界，不从 UI 不可用推断强制同意

#### Scenario: Human 仅关闭主窗口

- **WHEN** Human 执行既有的主窗口关闭或最小化操作而非真正退出
- **THEN** 系统 SHALL 保留原有窗口行为及后台 Host 工作
- **AND** SHALL NOT 将该操作解释成已确认停止并退出

#### Scenario: 业务状态建立前退出准备中的应用

- **WHEN** 最小窗口壳已启动、RegistryState 尚未建立且数据准备仍在进行
- **THEN** Host SHALL 停止新准备接纳并通知当前准备停在持久安全边界，到达后继续原退出
- **AND** 未到安全边界 SHALL 显示实际等待，超过正常期限 SHALL 提供待关闭通知和显式强制退出选择

#### Scenario: 准备退出超时可回读并重试

- **WHEN** App 或 Project 准备在正常关闭期限内未到持久安全边界
- **THEN** 同一协调器 SHALL 保留待关闭状态并可回读与继续等待，不将预期等待构造为系统错误
- **AND** 返回应用 SHALL 解除本次退出限制，强制退出后的准备恢复 SHALL 使用既有持久回执，不宣称正常完成

#### Scenario: 安装更新复用关闭能力但保持原授权

- **WHEN** 已获明确批准的 App 更新调用共享资源关闭边界
- **THEN** 更新 SHALL 保留原安装批准、校验和业务门禁；待关闭或真实失败不得被当作可安装
- **AND** 更新取消或失败 SHALL 释放其自身准入限制，不自动重新启动已停止工作，也不得借用应用强制退出权限

### Requirement: 非正常终止后的恢复不假定正常退出已完成

应用被强制结束或机器中断时，系统 SHALL 在下次启动核查残留资源与必要记录。正常退出不继续运行的承诺 SHALL NOT 被解释为崩溃期间已执行了清理；恢复 SHALL 服从既有明确继续规则。

#### Scenario: Host 在确认或停止期间崩溃

- **WHEN** Host 在正常关闭、剩余资源通知或强制关闭期间异常结束
- **THEN** 重启 SHALL 核查真实资源与领域记录，恢复为已知终态或明确待恢复状态
- **AND** SHALL NOT 从旧 UI 或退出请求推断停止成功、重新执行命令或继续 Agent

### Requirement: ACP 连接正常关闭保留直接进程所有权

当前 App 实例 SHALL 在 Session 注册和 Provider 缓存之外保留实际 ACP 子进程所有权。正常关闭 SHALL 通知连接结束、关闭适用的输入并有界等待直接子进程回收；仍在运行 SHALL 返回可定位的待关闭结果，强制阶段才升级终止已证明归属的资源。真实操作失败 SHALL 保留结构化诊断。直接子进程退出不得被当作任意 Provider 工具子树均已结束。

Provider 特有的正常终止通知及其预期退出结果 SHALL 由该 Provider 的既有本地扩展边界提供，共享所有者 SHALL 只负责核实仍持有的 Child、通知执行、等待、回收和失败保留；不得把单个 Provider 的信号或退出码推广为所有 ACP 连接的共同规则。

#### Scenario: 仅有应用启动时建立的 ACP 连接

- **WHEN** 仅有应用启动时建立的 ACP 连接且 Human 正常退出
- **THEN** Host SHALL 自动调用连接所有者关闭与回收，完成后继续原退出
- **AND** 未完成时 SHALL 告知具体连接并提供继续关闭或强制退出，不要求首轮中断确认

#### Scenario: 当前或退役 ACP 连接尚未退出

- **WHEN** 正常关闭时仍有当前或退役 ACP 连接
- **THEN** 同一所有者 SHALL 先发送正常关闭通知并有界等待，仍未退出则保留 pending 结果
- **AND** Human 强制确认后 SHALL 在已证明归属范围内升级终止并等待回收；不得用空注册或单 PID 存活猜测完整子树已结束

#### Scenario: 关闭后异常结果的显式重试

- **WHEN** 前次关闭已报告直接子进程异常退出，而 Human 明确重试
- **THEN** 所有者 MAY 再次确认该 Child 已被回收并释放待关闭记录，同时返回异常退出后的恢复说明
- **AND** SHALL NOT 重跑 Prompt 或将该恢复说明改称正常 Provider 工具清理

#### Scenario: Cursor 空闲连接按 Provider 正常关闭

- **WHEN** macOS 上已初始化的 Cursor ACP 空闲连接收到正常关闭请求，或最后一个连接使用方退役
- **THEN** 连接所有者 SHALL 关闭 stdin，并在仍持有且未回收的同一 Child 上执行 Cursor Provider 的 SIGTERM 正常终止通知，然后等待实际退出
- **AND** 仅在该连接的 Cursor 通知已成功发出后，Cursor Provider 声明的 SIGTERM 或退出码 143 才可作为本次预期关闭结果；发送信号不等于已回收

#### Scenario: 其他 Provider 保持原连接关闭约定

- **WHEN** Codex、Claude、OpenCode 或自定义 Agent 的 ACP 连接正常关闭
- **THEN** 共享所有者 SHALL 保持其原有 EOF 与等待语义，不额外执行 Cursor 的终止通知或接受 Cursor 专属退出码
- **AND** Provider 行为 SHALL 来自连接启动时绑定的 Provider 扩展，不得依据界面名称或当前选择重新推断

#### Scenario: Cursor 关闭通知拒停或失败后恢复

- **WHEN** Cursor 正常关闭遇到所有者忙、通知实际失败或通知后进程仍未退出
- **THEN** 所有者 SHALL 有界保留具体 pending 或原始结构化失败及 Child 身份，不自动升级 SIGKILL
- **AND** 通知尚未发出时可由原所有者重试；通知已成功发出时后续核查 SHALL 等待同一 Child 的实际结果，不重复通知或重跑 Prompt；明确强制退出仍使用既有所有者

#### Scenario: Cursor 非本次关闭导致的异常退出

- **WHEN** Cursor 未收到本连接成功发出的正常终止通知却以 143 或信号终止，或通知后返回不属于 Cursor 预期关闭的失败状态
- **THEN** 所有者 SHALL 保留原有异常退出诊断及显式重试语义，不将其归类为正常关闭
- **AND** 该判断 SHALL 仅影响连接回收结果，不伪造 Turn 成功或任意 Provider 工具子树已清理

### Requirement: 应用退出覆盖全部 Host Preview 绑定

正常退出 SHALL 从 Host 实际 RuntimeStore 绑定与运行 owner 收集全部 Preview 清理范围，不依赖当前页面、Session 活动或项目登记与激活状态。有活动 Preview 时，Host SHALL 先取得中断确认再请求 Preview 正常停止并等待；仍在运行或拒停 SHALL 作为具体资源通知，强制关闭由 Human 明确选择并通过原所有者执行。

#### Scenario: 无 Session 但存在 Preview

- **WHEN** 没有活动 Session 而有 SDable 管理的 Preview
- **THEN** 正常退出 SHALL 先列出活动 Preview，Human 确认后才请求正常停止
- **AND** 正常停止后仍在运行 SHALL 告知具体 Preview 并提供继续关闭、返回应用和强制退出选择

#### Scenario: Preview 所属项目已移除

- **WHEN** Preview 绑定所属项目已不在项目注册列表
- **THEN** 退出审查和停止 SHALL 仍覆盖该绑定，并使用冻结 Service 配置清理其资源
- **AND** SHALL NOT 清理无归属证明的外部资源

#### Scenario: Preview 停止失败后重试

- **WHEN** Preview 正常停止后仍在运行，或停止、保存实际失败
- **THEN** Host SHALL 分别保留待关闭通知与真实诊断，并列出具体 Attempt 和 Service
- **AND** 重试 SHALL 重新核查剩余绑定；已清理绑定不得重启，强制退出 SHALL 复用 Preview 所有者

#### Scenario: 监督主进程结束但所属后代仍存活

- **WHEN** Tilt 或 Preview 的直接监督进程已结束，但既有所有权范围内仍有 worker、Provider 或组内后代
- **THEN** 所有者 SHALL 保留原运行身份并继续核查与正常关闭，不能据直接 Child 退出或 Stopped 投影释放 owner
- **AND** 只有全部所属资源与必要记录收束后才可报告正常完成；强制处理仍须来自明确的 Human 决定

## ADDED Requirements

### Requirement: 退出期间所有释放入口遵循同一关闭策略

Host SHALL 在正常退出触发任何取消或资源释放回调前，使已有资源所有者接受本轮正常关闭策略。同一资源的命令停止、协议错误、操作超时、Turn 结束、租约释放、等待丢弃与析构 SHALL 服从该所有者的同一决定，不得因入口不同而自动升级强杀或遗失资源。应用退出以外的原操作授权保持原边界；本轮正常退出期间只有明确的 Human 强制决定可以升级尚未执行的强制终止。

#### Scenario: 正常关闭触发正在进行的协议调用失败

- **WHEN** 正常关闭使 Browser、Native、ACP 或探测的在途调用收到 EOF、通道关闭或错误反馈
- **THEN** 所有者 SHALL 保留仍未结束的资源并按本轮关闭策略等待或报告待关闭，真实错误仍保留其原始诊断
- **AND** SHALL NOT 通过移除 slot、清空注册或触发 Drop 强杀绕过正常关闭；符合协议的预期关闭反馈不得伪造为系统失败

#### Scenario: Turn 结束释放仍待关闭的辅助资源

- **WHEN** 正常退出期间 Turn 完成或取消，匹配租约的使用方释放 Browser 或 Native 辅助资源
- **THEN** 使用权释放 SHALL 由原所有者处理，仍活着的资源继续受监督并可正常重试或明确强制
- **AND** SHALL NOT 以最后使用方释放为由自动强杀，也不得由旧租约清理新的资源

#### Scenario: 正常退出期间原执行期限或输出排空期限到达

- **WHEN** 本轮正常关闭策略已生效，而已接纳执行、探测或 reader 的原期限随后到达
- **THEN** 所属模块 SHALL 保留真实超时结果，并对尚未回收资源遵循本轮正常关闭策略
- **AND** SHALL NOT 从 deadline、错误处理或析构暗中升级强杀；有界控制返回后仍须保留能继续回收的所有者

#### Scenario: 关闭调用的等待被丢弃

- **WHEN** 退出编排的等待超时、调用 Future 被丢弃或 UI/IPC 观察方断开，而受管资源尚未收束
- **THEN** 资源监督所有权 SHALL 继续存在，Host SHALL 能从同一所有者回读、重试或执行明确强制
- **AND** SHALL NOT 把等待取消解释为已关闭，也不得由等待的析构触发未授权强杀
