# Host 任务失败边界设计

> 2026-10-26 部分推广：本轮执行防御删减已按用户授权进入 Current，范围与证据见收口记录。对应两项 Requirement 不再作为 active delta；本文此前的 Proposed／未推广描述属于当时记录，其余历史提案仍保持 Proposed。

## 2026-10-26 当前修订边界

本轮按用户明确授权做减法，允许低频生产失败暴露。以下修订替代旧设计中通用两阶段任务、监督故障准入锁、处理链再次 panic 自动恢复和 Action Drop 补写的承诺；后文此前阶段的记录保留为历史，不作为这些机制继续存在的要求。

- 任务工作与原 owner 回调组成一条类型明确的 Future；阻塞工作由原任务等待真实线程结果。删除 Any/downcast、Phase、启动握手和二次任务登记。
- 删除 ManagedExecution/receipt 各阶段重复的 catch、Drop 异步补写及其专用上下文接口。普通 Result 与 handling_failed 继续保留；panic 后可能留下未终结回执，使用既有恢复，不新增补偿模型。
- 普通命令使用已有无取消信号的 output 路径；只有真实请求取消／检查来源才使用受控路径。Accept 的回执刷新只在 Accept 调用边界执行。
- 审计确认的 Review、Draft、Candidate、Definition interaction、Agent context 有限同步工作移到既有 blocking adapter；Session/Turn 长生命周期保持异步。
- 不新增防回归扫描、白名单、断言或替代控制面。旧测试中仅删除已撤回的低频保障及其无消费者设施；普通成功、失败、退出及资源收束仍验证。

实际执行结果和保留失败见 [verification.md](verification.md) 的本轮记录。Current 未推广，Human Accept 与发布未发生。


## Context

本文件解释 Proposed delta 的责任分配和实现选择；产品行为以本 Change 的三个 `specs/*/spec.md` 为准。本次按用户后续授权实施 B；接口是否存在与覆盖结果以实际代码及 verification.md 为准。

### Causal Inventory

以下为本次有边界排查的归集结果。源码证据不能替代真实故障路径验收。

| 同因分组 | 现象与触发条件 | 已有证据 | 最早责任边界与影响 |
| --- | --- | --- | --- |
| 请求结果丢失 | 命令内 panic，既有 Result 映射没有机会运行，界面持续等待 | [response.rs](../../../apps/desktop/host/src/response.rs) 的 command_error_scope 只 await 再 map_err；此前以生产探测函数隔离复现异步环境嵌套 block_on panic | Host 请求执行与响应边界；原始 App 点击没有取得当时 panic 日志，不将隔离复现冒称原生点击证据 |
| 已回复后的后台失败 | 开始回执返回后，后台工作继续；只处理普通 Err 或丢弃运行句柄 | [preview_lifecycle.rs](../../../apps/desktop/host/src/commands/preview_lifecycle.rs) 的 launch；[implement_change_execution.rs](../../../apps/desktop/host/src/commands/implement_change_execution.rs) 的 run_implement_change_goal | 领域后台任务 owner 与应用级结果接收；这些是源码确认的责任缺口，尚未逐入口注入故障 |
| 原始原因被兜底替代 | 执行未正常结算，析构只能记录缺少终态 | [control_plane/mod.rs](../../../apps/desktop/host/src/control_plane/mod.rs) 的 TypedActionDispatch::observe_failure 与 Drop | 结算所需 owner 必须跨越受保护工作体存活，或由同一 owner 通过既有持久身份重新核查；外层不能单靠 JoinError 还原已丢失的因果 |
| 打包诊断不可见 | stderr 不可见时缺少原始 panic 位置 | 原故障进程的 stderr 指向空设备；[runtime_log.rs](../../../apps/desktop/host/src/runtime_log.rs) 有有界日志读取，但不是统一 Host panic 记录 | Host 诊断出口；不据此宣称所有诊断路径均无记录 |

2026-10-08 在完成 A/B 集成后的独立复核中，同一责任缺口进一步确认了两个组合：
- 任务体返回普通结构化 Err 后，通用结果擦除只记录 Tokio JoinError；结算的构造、poll 或普通 Err 再次失败时，原 errorId 会丢失。修复在原结果接收边界保留生产者已经分类的错误，并让已附加 handling_failed 的同身份结果继续传播。
- Tauri 的同步和异步返回值序列化普通 Err 会被转换为普通字符串，绕开原 responseSerialization 身份。修复在 Host 已有命令适配中统一响应序列化，真实生成器用例覆盖同步、异步、已有失败以及提交成功后的响应失败。

上述两项属于已有错误身份与响应投影语义，不新增 Requirement、持久状态或恢复命令；验证结果另行记录。

同一业务错误的 source、errorId、cause 与 handling_failed 已有权威，不纳入第二次错误模型重构。无关测试失败、UI 问题及其他存储问题不扩展为本任务。

### Current and Active Basis

- [error-reporting Current](../../specs/error-reporting/spec.md)：复用 Module and scenario own stable error identity、Error transport preserves diagnostics、Failure propagation is independent of failure handling、Agent tool failures use the structured failure channel 及其现有 Scenario。
- [managed-execution Current](../../specs/managed-execution/spec.md)：复用 Host Effect 围栏、中断执行明确恢复、单存储提交后发布和跨存储原命令恢复。
- [application-exit Current](../../specs/application-exit/spec.md)：复用退出准入、必要持久化门禁、资源实际回收及非正常终止恢复。
- [release-verification Current](../../specs/release-verification/spec.md)：复用工程检查与产品 Scenario 分离、真实执行证据及 Catalog 绑定要求；本次不增加该能力的 delta。
- 组合 active 的结构化传播、错误发生身份、受管进程、Tilt owner 和 Attempt 生命周期差量。它们已有的业务状态、退出选择或恢复规则不在 B 中重复定义。

## Goals and Non-Goals

目标是：受控请求在进程及通道可用时得到明确结果；请求之后继续的 Host 工作有持续结果接收者；异常被原 owner 记录并保留可恢复事实。保证范围以具体生产者、消费者和可执行故障路径为准。

不证明任意程序最终终止，不把每次读请求变成持久 Action，不要求 Agent 提交可推导的任务身份，不从技术任务终态推导业务成功，不引入自动重放。

## Mature Approaches

| 成熟机制 | 执行与失败语义 | 本项目采用方式与限制 |
| --- | --- | --- |
| [Tokio JoinHandle](https://docs.rs/tokio/latest/tokio/task/struct.JoinHandle.html) 与 [JoinSet](https://docs.rs/tokio/latest/tokio/task/struct.JoinSet.html) | 等待得到任务结果或 JoinError；丢弃 JoinHandle 会脱离等待；JoinSet 需要所属方持续取结果 | 复用现有 Tokio Runtime 和原 owner，监督所有实际接纳结果。使用逐项取结果的语义，不能用遇到 JoinError 会再次 panic 的 join_all 实现故障分发；集合 Drop 不是持久结算 |
| [FutureExt::catch_unwind](https://docs.rs/futures/latest/futures/future/trait.FutureExt.html#method.catch_unwind) | 在 Future poll 期间捕获可展开异常，需要 UnwindSafe | 只用于请求或任务隔离边界，覆盖 await 后代码；独立 spawn 的子任务仍要单独归属，不改成业务层通用 try/catch |
| [Tower CatchPanic](https://docs.rs/tower-http/latest/tower_http/catch_panic/index.html) | 将请求 panic 转成明确失败响应 | 借鉴边界和响应语义；桌面 IPC 继续用既有 AppResponse/CommandError，不为此引入 HTTP 栈 |
| [Rust panic hook](https://doc.rust-lang.org/std/panic/fn.set_hook.html) 与 [catch_unwind](https://doc.rust-lang.org/std/panic/fn.catch_unwind.html) | hook 先于展开运行；catch 只捕获 unwind，不捕获进程 abort | hook 记录可用原始诊断；业务 owner 结算；无法展开的终止使用既有重启核查，不保证日志必然落盘 |

这些机制提供执行原语，领域取消、幂等、提交和恢复仍使用 SDable 现有合约。

## Responsibility and Data Flow

### Request Boundary

扩展现有 response 与命令声明／注册路径，让第一方命令业务体及 Host 结果投影进入共同边界。同步和异步入口可以有适配形式，共用错误归属和响应规则。正常 Result 不被重新分类；MCP 复用既有 isError 投影。

请求边界仅承担还未移交的回复责任。后台工作已按原协议返回开始回执后，后续错误进入其原领域回执或诊断，不能再尝试给同一个 IPC 请求返回第二个业务结果。

响应投影的失败使用不依赖原业务序列化器的最小错误回复；已有主错误不被投影失败替换。进程或通道已失效时保留可用 owner 与诊断，不虚构成功发送。

### Owned Task Execution

第一方后台任务由其现有 owner 提交到受控执行适配，启动前完成结果归属。Host 从请求、Action、Turn、Service 或进程上下文派生关联，不增加由 Agent 填写的字段。没有业务实体的探测归属于应用组件，正常读取不制造业务记录。

受控适配内部持有并接收任务结果，不向普通调用方暴露一个“必须记得等待才安全”的裸 JoinHandle。调用方可观察既有回执或等待自己的结果；丢弃这种观察不丢掉 Host 责任。需要继续的工作、可取消的读任务和原有长连接保留各自生命周期。

任务工作输出显式携带 TaskOutcome：它只包含原结果及所属生产者已经分类的可选主错误，供同一个接收器在结算失败时保留身份；不持久化，不代表业务终态。普通 Result 的主错误在生产者所属边界提取一次。工作与结算拒绝受理时，原捕获值仍完整返回给 owner。无错误的输出也必须显式接线；类型系统不能阻止调用者故意把错误装进不透明成功值，因此仍按真实调用链审查，不宣称线性完成保证。

父子任务必须有明确结果消费者。已有进程 reader、资源清理和退出批次可保留其内聚实现，只要原 owner 接收结果并满足共同合约；不因代码中出现 spawn 就机械迁入全局集合。App 根监督只拥有技术等待和分发，不拥有业务状态或 OS 资源。

### Domain Settlement

将需要记录失败的 Action 或资源句柄留在受保护工作体之外，或由同一 owner 通过已有身份和 revision 核查。捕获范围内的局部析构不得先抹掉所属关系，再期望最外层猜测失败来源。

适配只产生一次有稳定身份的执行异常，结算调用既有 observe_failure、Turn 结算和资源停止能力。结果处理自身的 Err 或 unwind 作为 handling_failed 保留；必要记录写入失败时明确未保存，不让 Drop 再制造新的主错误。

已提交业务成功与技术回复失败分开保留。结算责任已移交给 Turn 等 owner 时，原任务只能传递诊断。恢复许可由原 owner 的事实决定，不把捕获 panic 或通用 recoverable 标记等同于可以安全继续共享状态。

### Diagnostics and Application Lifetime

panic hook 只记录轻量、可脱敏的原始信息，不获取业务锁、不调用 block_on、不保存业务终态。结构化错误由执行边界创建一次；hook 通过已有操作关联补充证据，不能另建错误身份或按相同文本拼接不相关失败。

优先复用 runtime_log 的有界读取、既有错误复制和应用诊断呈现；新增必要的 Host 本地写入适配。原始日志是诊断附件，不是任务数据库、正常打开门禁或业务恢复依据。文件和响应的写入失败必须可区分，不声称所有通道同时不可用时仍能持久留证。

根监督由 App 生命周期持有，其异常要送达已有应用诊断与受影响范围的准入判断。单个任务失败不关闭健康监督器；监督确实失效时先限制无法保证结果接收的工作，保留必要清理及已有资源，不自动启动一棵无限监督树。

正常退出复用现有协调器：先关闭新顶层准入，保持必要子步骤、结果接收和领域保存，最后释放监督等待。不改变受管进程 Change 已拟议的正常／强制退出交互。异常终止后，原有持久业务记录和资源 owner 驱动核查，日志与旧 UI 不成为恢复权威。

## Rust and Engineering Guarantees

| 层次 | 实施选择 | 能证明什么 | 不能证明什么 |
| --- | --- | --- | --- |
| Rust 类型与可见性 | 原 owner 强类型入口、私有构造器、受限底层接口；终结接口按适用语义消费句柄 | 缺少必要上下文或越过私有接口被拒绝；同一句柄不能再次使用 | 不证明任务最终完成、数据必然落盘，也不替代持久 revision |
| Rust 原生 lint | 对自有必须消费的结果使用 must_use，并在适当范围 deny unused_must_use | 部分意外遗漏直接成为编译错误 | let _、显式 drop 或泄漏仍可绕过“最终消费”；Rust 没有这里所需的线性完成保证 |
| 官方 Clippy | 按实际调用族配置 disallowed_methods，只允许 owner 适配和必要测试的窄范围例外 | 必跑的 cargo clippy 能拒绝业务侧直接使用受限 spawn 等原语，包括适用的别名调用 | 普通 cargo build 不自动执行 Clippy；不证明第三方内部代码或任意宏都受此门禁 |
| 项目工程检查 | 扩展现有 native-command-contract 的声明／注册检查，并接入 Catalog | 受支持的命令声明均进入统一生成或执行边界；遗漏成为检查失败 | 不能把宏名称匹配、源码字节相等或文件白名单当作运行时正确性的证明 |
| 运行时与恢复 | 接收结果、受保护工作体、领域结算、退出和重启核查 | 在声明的故障模型中异常可观察、可归属且不误报业务事实 | 不证明任意阻塞、非展开终止或所有诊断通道同时失效都能原地回复 |

must_use 与析构限制依据 [Rust Reference](https://doc.rust-lang.org/reference/attributes/diagnostics.html#the-must_use-attribute)、[mem::forget](https://doc.rust-lang.org/std/mem/fn.forget.html)。Clippy 配置与执行依据 [disallowed-methods](https://doc.rust-lang.org/clippy/lint_configuration.html#disallowed-methods)、[Usage](https://doc.rust-lang.org/clippy/usage.html)。

与 A 共用一份阻塞执行适配及静态门禁，由单一 owner 集成。检查覆盖第一方实际使用的 Tauri/Tokio spawn、spawn_blocking 与 thread spawn 族，分类后再确定受限入口；不对无关风格 lint 全仓开启 deny。适配例外必须局部且有责任说明，不能 crate 级 blanket allow。

UnwindSafe 是需要审查的异常安全边界，不是业务回滚证明。遇到共享可变状态或锁时，先依据现有事务、原子发布和 owner 恢复机制证明安全，不能统一 AssertUnwindSafe 掩盖问题。发布构建明确 panic 策略；若选择 abort，则按异常终止核查，不能宣称已验证可展开异常回复。二次析构 panic 等可能终止进程的路径同样不承诺原地恢复。

## Bounded Implementation Inventory

| 调用族 | 首批核对入口 | 原权威与边界 |
| --- | --- | --- |
| 原生／工具请求 | response、命令声明与注册、acp_mcp_bridge | 请求回复与错误投影，不产生额外业务记录 |
| 后台领域工作 | preview_lifecycle、implement_change_execution、session_message_queue、subagents、ready_request、turn_action_receipts | 原 Action/Turn/Ready/Preview owner 结算 |
| 应用组件后台工作 | agent_availability、agent_model_discovery、startup_preparation、通知线程 | 原应用组件维护探测结果或诊断，不扩展 Change 生命周期 |
| 资源附属工作 | control_plane/process/output、原 reader 与延期 cleanup、runtime_log drain、连接工作线程 | 原资源 owner 持有 Child、协议和清理事实，保持 A 与进程合约 |
| App 生命周期 | app_exit/shutdown、启动诊断与重启协调 | 根监督及退出批次等待，业务恢复仍由原领域执行 |

实施前逐调用族标记已接收结果、需适配、合法独立边界、待验证；清单用于有限排查，不作为逐文件运行准入白名单。没有证据属于本根因的相邻问题仅记录。

## Implementation Sequence

1. 收敛归集表和 A 的共享接口，确定请求、任务、领域结算及根监督的责任。
2. 实现公共异常边界与 owner 接口，先验证成功、普通失败和注入异常。
3. 按互不重叠的领域文件批次迁移后台工作；共享错误、Catalog、监督与配置由单一 owner 维护。
4. 接入本地诊断、退出与恢复；删除被替换的裸任务可达旁路，不保留双轨运行或自动回退。
5. 执行静态正反例、场景故障注入、原生 App 与真实 Agent 验收，完成代码审查及工程提交。

当前没有持久业务 payload 的变更计划。若实施证据确需修改其结构或语义，必须先更新对应 Spec 与版本迁移方案，不能把诊断改造当作隐式迁移授权。

## Validation and Limits

[coverage.md](coverage.md) 为每个新增 Scenario 指明生产者、消费者和最小验收；类型、Clippy、注册覆盖和构建单列工程检查。普通成功、失败、取消、受理竞态、处理失败及异常终止分别验证，不能用“原按钮不再等待”代替闭环。

完整 Core、Host 和前端构建复用 Catalog 单入口；原生与真实 Agent 使用隔离材料，记录构建身份、真实调用和观察结果。不得重跑原用户业务 Change 或修改其数据来制造证据。上一阶段仅执行文档校验；本阶段按实际执行记录补充证据，不把历史文档检查充作运行证据。


## Implementation Basis (2026-10-07)

基线为 `3c7924b39`，已包含规范提交 `81e567067`。本次使用独立、初始干净的 `codex/supervise-host-task-failures` 分支。当前产品原则明确处于 manual-governed 阶段；未创建或接管 SDable 内的业务 Change，也不复跑原故障 Change。

### Bounded owner inventory

| 责任组 | 当前断点 | 实施边界 |
| --- | --- | --- |
| native / MCP | Result 之后的映射不接收 unwind，Tauri 序列化在业务函数之外 | 复用 Tauri 命令生成与参数提取，保护真实执行及响应投影；保持回复责任单次消费 |
| Action / Turn | dispatch 的持久提交先于 journal/emit 与 terminal 标记；Drop 可覆盖已提交事实；Turn handoff 后仍需原 Turn guard | owner 跨越被保护工作体存活；失败前回读正式终态与 handoff，主错误只生成一次 |
| Preview / ImplementChange | 开始回执后外层 task handle 被丢弃 | 原回执 owner 接收 panic；已提交或已移交事实不重结算 |
| queue / subagent / Ready | claim/reservation/Working 建立后外层工作可能丢失结果 | 保留已有身份、generation、revision 与 release/reconcile；不自动重新派发 |
| application components | availability 吞 JoinError；discovery 可能遗留 Loading；preparation 终态发布不在已有 catch 内 | 原组件结算；不为诊断创建 Action 或 Turn |
| connection / process readers | 部分线程无结果消费者；已有完整资源 owner 保持独立 | 在原 owner 接收结束与错误、保留真实子进程和管道回收，不机械搬迁所有 spawn |
| application lifetime | 原 ExitCoordinator 准入已存在；root 不能成为另一脱离等待的后台任务 | App 持有 Tokio JoinSet；App 事件循环的 waker 持续接收，结果处理在同一注册内，必要清理不复用顶层关闭拒绝 |

共享 response、task supervisor、control_plane、错误 catalog、命令检查、Clippy、Spec 与质量 Catalog 由主控单一维护。领域组按文件授权，修改期间不跨越其他 owner。A 的 `control_plane::blocking::run` 已随 init 的干净提交集成；B 不拷入其工作区未提交文件，也不重做 A 的领域异步接口。既有且确实被 owner 等待的 blocking 子步骤复用 A 的同一适配。

Context7 MCP 在本会话不可调用；API 语义以当前锁定依赖源码和上述官方 Rust/Tokio/Tauri 文档核对。Tokio 的 JoinError 是受控任务的 unwind 接收原语；需要借用 owner 的局部保护只在明确记录事务、revision、移交与恢复依据的边界使用，不为所有 Future blanket 实现 UnwindSafe。

### 结果接收与退出保存门禁

根接收器只证明已接纳技术结果及处理回调已结束，不维护另一份永久“未保存”状态。回调失败通过原错误与 handling_failed 报告；正常退出必须在结果收取后重新读取现有 Action、Turn、Service 和进程 owner 的实际未完成事实。后续明确重试调用原 owner 的剩余清理／保存边界，成功核查后可通过同一退出门禁；IPC 投影或纯诊断失败不被错误地等同于业务保存永远未完成。监督器自身失效仍保留受影响准入限制与重启核查边界。


### 当前实现的具体限制

App 接收器以应用事件循环持续 poll 原 JoinSet。维护任务在正常退出前停止；取消退出后通过同一 ExitCoordinator 准入，等待旧任务和其结算结束后才重启，避免跨轮退出或重复 maintenance。退出投影从原 Session durable Turn 与 pending receipt 补足已离开 live registry 的未保存事实，并按原身份去重。

B 的生产门禁采用真实 Clippy 解析和函数级 `expect`，合法例外说明实际等待／资源 owner；命令检查继续使用现有 AST 工具。上游 Tauri `generate_context` 的立即 join 线程仅在其本地封装函数内例外；这不保证上游直接 process exit 或 abort 可被展开处理。

2026-10-08 继续实施已获用户授权的七个进程、reader 和租约清理文件及必要共享接口。原 process owner 现在保留 Child、reader、Bundle 使用租约与被拒交接；Preview 的原 activity 持有 native release，Stop 与 Exit 等待真实释放结果。必要清理使用现有受管进程准入，不新建 Runtime 或业务状态表。原来无生产者的 process/tasks 草稿已替换为原 process owner 的真实结果接收入口。

已从干净提交合并 A 的共享阻塞适配和上游相关变更，先集成至 77e22b085，并按用户要求再次合入至 8efc5771c；共享错误和 Clippy 配置采用一份实现。未从 A 的工作区复制未提交文件。运行结果以本次冻结材料为准，历史通过不替代集成后的验证。

App 诊断 scenario 已从原错误投影；startup-test 在 Provider 已失败后的阶段查询也已将次生错误附为 handling_failed，相关定向测试通过。完整待办与实际门禁结果统一见 verification.md，不从源码存在推导原生或真实 Agent 成功。

### 再次合入 init 后的同源接线清单

2026-10-08 用户明确要求新推进的 init 内容也纳入本次监督边界。下列接线复用既有 B Requirement 和 Scenario，不增加新业务状态或第二行为权威；各项执行结果仍以 verification.md 为准。

| 责任边界 | 触发与证据 | 统一处理 |
| --- | --- | --- |
| 新 native command | check_app_update、get_application_configuration 新入口默认走 Tauri root；其余 dispatcher 已采用 B Invoke | 与既有命令统一使用 crate root，保留原返回模型 |
| AppUpdate discovery | 提交 checking 后检查或发布 panic 可离开 checking；失败结算报错可能覆盖主错误 | 在原 discovery owner 接收失败，只有仍为 checking 才结算为 failed；已提交候选不回退，次生失败附入原 errorId |
| Candidate gate、Startup Test | 生产 Clippy 实际检出五处直接 blocking spawn | 复用既有 blocking::run；Provider 实际结果收取后才结束 Test owner，进度观察失败保留为主/次错误 |
| npm Registry process | read_directory 直接 spawn 没有独立结果接收；operation 的内外 TempDir 仍在可丢弃等待体内，先于有限 Child 的延期清理释放 | 目录解析直接等待原操作；把原临时目录随现有 lease 接口交给实际 Child owner，成功、失败、丢弃观察都按真实 reap 释放 |

2026-10-08 续工独立复核进一步归集原生请求生命周期与退出准入的同一缺口：

| 同因路径 | 受支持触发与证据 | 原边界修法与验证 |
| --- | --- | --- |
| 更新协调等待自身 | install_app_update、restart_after_uncertain_install 被 native dispatcher 登记为 Work，随后调用 stop_app_work → finish_work 等待包含自身的全部 Work | 两条既有更新协调命令使用原 Shutdown 生命周期，保留 AppUpdate 的确认、scope、package、update fence 和资源收束规则；通过真实 Tauri 分发与原结果接收器验证不会自等待 |
| 退出后普通请求仍可接纳 | native Work 直接 submit，未与 ExitCoordinator 原子准入；check_app_update 可在 finish_work 已返回后接入且不出现在业务 snapshot 中 | 原生普通 Work 复用 submit_top_level 和 App 的同一 ExitCoordinator；退出前接纳的任务保持结果接收，退出后拒绝不执行 producer，必要 Shutdown 读回和清理仍可执行，明确取消后恢复准入 |
| 原生验证构建入口 | isolated source 的原四阶段未创建新 init 要求的构建上下文；外包原工作树 context 也不能证明隔离材料身份 | 原 prepareNativePackagedApp 清除父 context 三变量，以隔离 source 解析一次 test 构建上下文并交给原四阶段；不改变原随机 App 身份与验收断言 |

这些修正沿用 Current 的退出原子准入、B 的任务受理与退出 Scenario，不新增 Requirement 或第二退出状态。编译中发现的 native release 测试构造参数遗漏仅复用原 test_preview_configuration 修正；不改变生产语义或原断言。

启动首次 ApplicationConfiguration::embedded 位于本地诊断安装之前仍为未确认候选：配置由构建生产者结构及领域校验、原子发布后在编译期嵌入，尚无受支持合法输入触发解码失败的证据。根本原因尚未确认，因此不据此更改启动模型；后续如出现合法输入被拒证据，先核查原生产者与读取契约。

原生准入不能把此前已接纳工作的必要子步骤误作新工作。既有 Agent interaction 读取、Human 回复和已验证 URL，Change/Project Stop，以及仅处理 Retiring 的 Preview Bundle 清理重试，继续按原 owner 的身份、revision、phase 和响应约束执行，并保持 Work 以等待真实结果。只有已有退出/更新协调与既有诊断读回使用 Shutdown；不将任意读取或混合 Start/Stop 命令放宽为清理入口。真实 native 分发回归分别验证拒绝新 producer、两个更新协调不自等待，以及三类 continuation 在 fence 内可执行但仍须等待完成。


续工最后一轮独立审查确认降级诊断的同源身份缺口：`from_diagnostics` 恢复上游后，后续 scope 只代表传播位置，但 B 新增 `minimal_diagnostic_data` 曾用第一个接收方 scope 覆盖上游 module/scenario。实际 `runtime_failure` → 本地 Diagnostics 消费回归先失败（preview 被覆盖为 session）。在原 Core error transport 边界复用上游 JSON 保留与 scope 追加逻辑；降级投影保留原 module/scenario/errorId、未知证据与 handling_failed，历史缺失身份仍保持缺失，且不调用任意 Error::source/Display。正常投影与降级投影共享同一追加规则，未建立第二错误分类器。该修正落实 Current 的来源身份约束和 B 响应投影失败 Scenario，执行证据记录于 verification.md。


最终集成 Catalog 的 Host 失败在修复前统一归组如下，未逐处追加生产特判：

| 责任组 | 现象与原因 | 本批处理与验证 |
| --- | --- | --- |
| MCP handler 来源分类 | 两项既有完整传输用例期望 30503，B 删除 handler 的局部捕获后在外层首次生成 90801；违反 Current 的 bridge 场景身份 | 共享 panic 工厂接受所属 scope，handler 局部直接构造既有 agentToolPanicked；外层仍保护非 handler 请求。保留既有两项 30503 断言，并复验投影、断连与已有 command envelope 透传 |
| Provider worker 计数与缓存淘汰 | B 让 Guard Drop 只释放工作计数；旧私有窗口测试仍把 end_turn 等同立即 sweep，12 与 10 失配 | 保留已有 maintenance/touch 的 before/after 及真实连接淘汰责任；测试在 active sweep 后仍断言 12，end_turn 后执行既有 sweep 再断言原容量 10。不能恢复内层提前删除以丢失真实 eviction，也不把 fallible Provider 清理放回 Drop |
| native indicator reader | helper 被 SIGKILL 后 reader 先观察结束，拒绝诊断比旧 child.try_wait 多出 reader 一词，固定连续子串断言先失败 | 保留需 reconnect 的诊断及全部真实后果断言：worker 无新输入、Session 清空、Child 回收和 fresh helper 重连。不改变生产检查顺序或延时 |
| 工作树补偿路径 fixture | B 未修改的 fixture/source 使用非 canonical 临时路径；返回 workspace 已 canonical，在 macOS 的 /var 与 /private/var 上触发 ManagedPathOutsideRoot | 原失败如实保留，尚无干净 HEAD 复现；用户已明确本轮暂不修复、不作为合入阻塞；不修改生产路径策略或跳过门禁 |


### Independent context CR closeout (2026-10-08)

The Human authorized an independent review followed by commit and merge, waiving only the previously recorded non-B canonical-path fixture failure and the Codex leave-handler invocation precondition. Their failed evidence remains unchanged. The review found five B regressions in the existing contracts; this bounded batch adds no new behavior authority or Current promotion.

| Group | Trigger and evidence | Owning boundary and repair | Verification |
| --- | --- | --- | --- |
| Committed Turn result | After the original Turn succeeds, `send_agent_message_with_actor` propagates a later queue `drain` failure through `?`, including a rejected claim for an empty queue. | Session queue reports its own typed failure; preserve the completed Turn result and do not enter its failure settlement again. | Actual queue admission/storage failure after an established success; original result/identity survives and the queue failure remains observable. |
| Return from update | `stop_app_work` now stops maintenance, but UpdateFence only reopens domain admission when installation/restart returns. | Reuse the existing App-owned maintenance recovery after releasing the update fence; preserve the primary failure and do not replay stopped business work. | Stopped maintenance followed by return, recovery failure, and repeated recovery; no duplicate maintenance owner or premature resume. |
| Ready startup projection | Preparation commits RegistryState and Ready before terminal event delivery; an error/panic delivering that event returns before discovery and maintenance start. | StartupPreparation finishes required post-ready startup and retains terminal projection failure independently; no reinitialization or rollback. | Terminal projection failure with successful preparation still starts the required follow-up once; original preparation failure never starts it. |
| Credential text | `safe_text` accepts a sensitive assignment but persists an alphabetic value because of its character-shape heuristic. Both raw hook and structured detail use this path. | Mask recognized credential assignment/header values independent of character shape while preserving labels and bounded UTF-8. | Raw panic and structured local-record readback for alphabetic, short, quoted, and header values; benign labels and truncation remain usable. |
| Diagnostic freshness | Same occurrence is first saved locally; later handling and local-write failures only survive in memory. Disk projection overwrites that current diagnostic. | Keep current diagnostic as authority and attach bounded local records; disk-only prior occurrences remain readable. | Actual initial local write, secondary handling failure, forced subsequent write failure, and final startup projection preserve primary identity plus both handling failures. |

Ownership for this finite repair batch: queue files and adjacent tests belong to the queue implementer; app update plus startup preparation and adjacent tests belong to the lifecycle implementer; diagnostic store/projection plus adjacent tests belong to the root agent. Fresh reviewers recheck the resulting changes. The conditional MCP join concern has no proven supported trigger and is not a repair in this batch. The two waived non-B issues are not investigated or modified.

The follow-up diagnostic review identified escaped opening quotes in Debug/embedded text as another input to the same credential parser defect. The same store regression covers raw escaped assignments and embedded escaped keys; recognized ambiguous escape layers redact the remainder of that diagnostic line rather than infer a credential terminator. This does not alter business parsing or recovery.

The queue follow-up review found that diagnostic event delivery could still unwind from the App reporter into an already completed Turn. The shared App diagnostic owner now receives its own publication Err/unwind, attaches it to the original occurrence, and keeps the updated memory record without recursively emitting. This fixes the earliest controlled failure boundary for all existing callers; no queue-only swallowing guard is added.

## 2026-10-26 删减修订

按本次授权撤回低频异常的递归恢复承诺：删除通用两阶段任务与类型擦除、监督故障准入锁、回执层重复 panic 捕获。普通 Result、实际阻塞工作完成、资源 owner 收束继续保留。旧监督故障／恢复及处理链再次 panic 的历史测试记录不作为本次承诺或通过证据。验证使用现有任务接收、普通失败、调用方离开与资源收束测试，不新增防止代码回来的扫描或门禁。当前修订的实际执行结果见 verification.md；原生 App 与真实 Agent 尚未验证。
