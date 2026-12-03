## Context

状态：全量执行器迁移仍待实现；2026-09-30 用户已要求按照正常关闭方案实施。第 7 节链接本轮责任、顺序和验收方案，实施与验证正在按该边界收束。产品承诺以本 Change 的 delta 为准，本文件不独立增加产品状态。

### 现象与证据

- `src-tauri/src/commands/candidate_and_agent_turn.rs` 的 Gate 记录 30 分钟 deadline 后直接调用 `output()`，实际等待未落实该期限。
- `src-tauri/src/commands/attempt_runtime_lifecycle.rs` 已使用 `spawn_blocking`，但启动前对局部 binding 的 Starting 更新尚未先持久化并通知。
- `src-tauri/src/control_plane/process.rs` 有超时及双流读取，但采用全量内存收集；终止直接子进程后等待 reader join，后代持有管道时仍可能无法结束。
- `src-tauri/src/app_bootstrap.rs` 对主窗口关闭采取最小化，应用 run callback 处理 Reopen，未建立应用退出确认与停止协调。
- `project_execution_stop.rs` 已有停止围栏、等待已接纳启动、取消 Turn、持久化 awaitRun、释放 transport 和停止 Service 的编排。

这些代码证据证明执行边界存在缺口；尚未通过运行时采样确认用户可见卡顿的根本原因。实施验收必须测量查询响应、锁占用及日志压力下的可用性，不能以替换调用 API 宣称消除了所有卡顿。

### Spec 关系

| 权威来源 | 本 Change 的关系 |
| --- | --- |
| Current `managed-execution`：Attempt 拥有 Workspace 和执行身份 | 执行所属身份从 Host 已有上下文派生；无 Attempt 的 Settings/Project 命令不得伪造 Attempt |
| Current `managed-execution`：Agent 写入采用协作式协调 | Host 资源互斥只保护 Host Effect，不创建跨 Session Agent 独占写队列 |
| Current `managed-execution`：Host Effect 保持围栏约束并留存回执 | 结果写回继续验证原有围栏和精确材料基础 |
| Current `managed-execution`：中断的执行需要明确恢复 | 重启后禁止自动恢复业务执行 |
| Current `preview-runtime`：Preview 反映所选 Attempt Service | 保留 Preview 实例的绑定与呈现；执行机制负责后台运行和及时通知 |
| Current `workspace-runtime`：统一 Node 基础、就绪刷新有界 | 保留 Service 运行基础与领域 readiness、显式探测及失败事实；执行机制不重定义它们 |
| Current `agent-conversation`：SessionSpace 与 Turn 固定范围 | 退出汇总覆盖所有 Space/Project，不能只处理当前页面或 Change Session |
| Active `establish-conversation-reliability-kernel` | 复用 Human 停止 Agent Turn、Stop 与 Provider 完成同时发生、Goal 执行期间 Host 重启、终态 Turn 清除活动投影等 Scenario；不重定义取消和终态竞态 |
| Active `manage-tauri-preview-windows`、`reorganize-service-preparation-line` | 保留窗口归属及准备阶段呈现；移除底层进程旁路前复核它们的最新 delta |
| `docs/refactor/typed-action-dispatcher.md` | ActionExecution 保持 tracked action 唯一持久模型；历史 runtime-control-plane 的 Operation 模型不复活 |

## Goals / Non-Goals

目标是完成所有第一方运行时调用族的统一执行、失败、取消、恢复与投影闭环，以及一个应用级正常关闭入口。Gate 是第一个验证切片，全量迁移才是本 Change 的实现完成条件。

不建设业务 DAG、远程 Worker、后台守护进程、通用任务管理页面或新的权限系统。开发、构建、打包和质量运行脚本保持独立；它们由产品作为 Gate/Service 调用时进入受管执行边界。

## Decisions

### 1. 成熟方案比较

| 方案 | 可借鉴语义 | 本次取舍 |
| --- | --- | --- |
| [Tokio Channels](https://tokio.rs/tokio/tutorial/channels)、[Process](https://docs.rs/tokio/latest/tokio/process/index.html)、[Graceful Shutdown](https://tokio.rs/tokio/topics/shutdown) | 单一资源拥有者、消息请求、有界队列、异步等待、取消通知后等待收束 | 直接使用已有 Tokio 基础；按实际代码需要启用 process/io/sync 功能并评估 tokio-util，不引入 Actor 框架 |
| [systemd 停止语义](https://github.com/systemd/systemd/blob/main/man/systemd.kill.xml)、[服务启动语义](https://github.com/systemd/systemd/blob/main/man/systemd.service.xml) | 进程集合停止、TERM 后有界升级、启动不等于就绪 | 借鉴约束；macOS 不依赖 systemd，进程组不宣称等价于 Linux cgroup |
| [OTP Supervisor](https://www.erlang.org/doc/system/sup_princ.html) | 监督与工作分离、故障隔离、重启有界 | 每个执行独立监督；不引入 Erlang，不默认崩溃即业务重启 |
| [Temporal Activity](https://docs.temporal.io/activity-definition#idempotency) | 完成后回执前崩溃、重复副作用、恢复先确认结果 | 复用现有围栏和领域回执；不引入服务端、Workflow replay 或自动重试 |

上述资料在本轮设计讨论中已查阅。Context7 当时没有可调用工具，使用官方文档核对；具体依赖/API 在实施时按锁文件重新确认。

### 2. 所有权与依赖方向

共享进程模块以 `sdable-process` 为建议工程边界，提供不依赖 Tauri、UI 或 Core 业务实体的进程合约与本地异步实现。Core 的 Git/OpenSpec 等外部执行路径通过注入的能力调用；Desktop Host 组装并持有唯一运行实例。不得为 Core 临时建立第二个全局执行器，也不得在主线程用 block_on 包裹同步调用。

| 责任 | 生产者 / 消费者 | 状态及失败责任 |
| --- | --- | --- |
| 领域命令编排 | Human/Agent 请求 → Core 与领域 Host 模块 | 准入、材料、业务步骤、结果解释及恢复决策 |
| ProcessExecutor | 领域提交进程请求 → 执行句柄与技术结果 | 队列、资源许可、进程句柄、stdin/stdout/stderr、期限、取消及回收 |
| 平台适配器 | 执行器 → OS、容器或第三方驱动 | 证明进程集合归属，执行对应关闭协议并确认结果 |
| 应用退出协调 | OS/菜单退出请求 → 既有领域/资源所有者 | 应用级准入冻结、正常关闭、剩余资源通知和显式强制决定 |
| Projection | 已持久的领域/执行事实 → Human/Agent 查询 | 可重建的阶段与结果展示，无业务写入或推断终态 |

执行器运行身份由 Host 派生并关联现有 Session/Turn、ActionExecution/step、Attempt/Service 或 Project/Settings 范围。PID 仅是观察属性。相同命令内容的两次合法执行不能因字符串相同被合并。

### 3. 最小运行模型

一次启动由一个监督任务独占进程句柄，通过执行句柄提供输入、取消、观察和结果等待。调用方等待被取消、页面卸载或订阅关闭，不自动丢弃进程所有权；监督任务持续负责收束。

短查询、有限任务与长期协议进程使用同一底层能力，差别通过所需期限、I/O 和资源需求表达，不新增三套持久任务实体。长期进程不永久占用安装/构建的重任务许可，但总进程数量仍有界。

进程结果区分启动失败、正常退出与退出码、取消、超时、清理失败、恢复后结果未知。业务模块将它们映射到既有结果。例如 Gate 非零按既有语义进入 needsInput，启动失败才映射系统错误；退出码零不直接推进 Ready。

技术执行回执仅记录本次效果是否启动、已知退出结果、归属和清理情况，不替代 ActionExecution。tracked action 复用步骤/效果回执，长期服务复用 binding，Turn 复用 Conversation Store。普通只读探测可保持短暂状态；确需跨崩溃核查而既有记录不足的字段，在最近所属记录做最小扩展，不建立全量 Command 数据库。

### 4. 调度与资源互斥

队列和并发均有上限；满载时异步等待有界准入或返回明确 busy，不无限增长。控制、取消和状态查询不排在重任务队列后。独立 Workspace 可以并行，Git common-dir/目标 ref/工作树的冲突 Host Effect 按实际共享资源互斥；多资源一次性准入或固定顺序申请，防止死锁和队头阻塞。

长业务步骤需要围栏时，保留领域的步骤级围栏；不能只锁单个 git 子命令。锁内读取/写入保持短暂，等待进程与输出不持有领域 Store 锁，完成后重新核验围栏、revision 和材料基础。

这些许可不是 Agent 写权限：不得因另一 Session 活跃而把符合条件的 Agent 排入跨 Session 写入队列。

### 5. I/O、日志与 Projection

stdout/stderr 并发排空，按字节块处理无换行输出；协议通道交给原适配器解码，诊断日志与 ACP/MCP 帧分开。日志使用有界内存和有保留上限的文件/游标，慢订阅者不能堵塞子进程；超额明确截断，终态与清理回执不因丢日志而丢失。

执行器原始结果可以含领域需要的机密数据，但通用日志、通知、异常和 UI 不得自动复制原始 argv/env/stdin/stdout。Keychain、登录与认证探测使用私有结果通路，测试用哨兵凭据证明不泄露。不是所有进程都需要可见日志。

排队/启动/停止等可见阶段通过所属领域先持久化再通知，日志分块传输而不逐行重建 ProjectProjection。Projection 丢通知后重查，日志按游标补取；跨 Host 重启重建订阅基础，不能比较两个 Host 的易失全局计数。没有总量的命令只显示阶段、耗时与输出。

### 6. 进程集合、平台与外部边界

各执行领域按所属合约证明执行单元的归属和停止范围；PID 复用、后代另建 session 或继承管道不能被假设已解决。期限约束所属执行单元的等待、约定范围内的清理及输出排空，不无限 join。无法证明已登记身份时不按旧 PID 杀进程，报告未知并阻止声称清理成功。Preview 按 guard-preview-bundle-uninstall 的修订边界只由 Host 管理直接登记进程组与私有目录，正常退出复用运行器级联关闭，不承诺异常强杀后未登记后代零残留；这不扩大为其他执行领域的豁免。

Node Tauri Provider 中第一方 Shell 启动、ps、编译及原生 computer 启动应迁到共享 Host 执行路径，Provider 保留协议/自动化职责。Playwright/ACP Connector 内部的第三方进程沿所属库或适配器的正常关闭协议处理，不伪称能拦截第三方任意 spawn。Web 容器内命令与内部资源由 Web Bundle 运行器托管；Host 通过通用进程登记、通知和等待管理该运行器，不解释容器实例或加载专用 cleanup。

打开用户 Terminal 登录或文件浏览器属于既有外部交接：用于交接的 osascript/open 进程受管，用户 Terminal/Finder 不是 SDable 所有，不在退出时误杀。交接回执不冒充已获得后续进程监督权。这不是新增脱管入口，也不得借此把 Gate、Service 或 Agent 运行移交到外部规避托管。

### 7. 应用退出协调

完整方案见 [orderly-exit-plan.md](orderly-exit-plan.md)，行为见 [application-exit delta](specs/application-exit/spec.md)。2026-10-25 的 [生命周期接口细化](owner-lifecycle-plan.md)进一步约定 request_stop / wait_settled、共同报告与有界观察；该轮只交付方案，实施状态独立记录。本阶段只明确方案，不继续修改产品代码，不等待全量 ProcessExecutor 迁移后才补现有 owner 的责任。

核心决策是资源所有者统一决定关闭。Host 接受退出后，先关闭新业务准入，存在活动工作时先由 Human 同意中断，再使各 owner 的正常关闭策略生效并通知独立 owner；owner 内部保留协议、依赖和必要保存顺序，有界等待真实回收。结果区分关闭完成、待关闭与真实失败。仅展示读取、未打开 Project 或无关联进程数量不能成为退出门禁。

关闭策略覆盖错误、deadline、reader 超时、Turn/lease 释放、Future 丢弃与 Drop。任何这些路径都不能在正常退出期间暗中升级 force 或释放仍存活资源的所有权；同一 OS 资源不能同时受协议 owner 与无差别 PID 回收规则支配。返回应用后，旧回调只能处理原资源，不得结束 App 或改写新请求。

正常关闭直接显示进度。剩余资源以通知说明并提供继续关闭、返回应用与选择强制退出；真实失败保留原错误身份。只有明确选择强制后才确认中断和未保存风险。确认后所有独立 owner 均获得强制回收机会，随后结束应用，不能将异常退出记成正常成功。

Preview 的后续目标与 [独立回收方案](../guard-preview-bundle-uninstall/design.md) 协调：正常与强制关闭使用随 Host 交付、与 Bundle 配置形状无关的资源 owner，stopping 不发布 settled；技术专属配置解释和 readiness 仍归 Bundle，平台实现保留所属模块；已有 Bundle shutdown 只是当前实现记录，不再作为必要回收依赖，正常路径不得借 Tilt worker 的旧 stop 自动强杀。整组与恢复责任继续留在原监督模块。最小 Host 准备阶段复用同一协调器，在既有持久安全边界收束；App 更新保留原批准和安装门禁。均不新增持久业务状态。

方案实施顺序为资源合约 → 领域适配 → Host/UI → 综合验收。开工前必须覆盖同一 owner 的全部关联入口；此前通过的局部测试不能代替新约束的验收。

### 8. 恢复与旧路径删除

正常退出不留下 SDable 受管工作继续运行。SIGKILL、断电等无法执行正常清理，不能承诺即时无残留；下次启动核查身份、资源和已有回执，按领域恢复为已知终态或未知/待恢复。禁止仅凭缺失成功回执自动重放。

按调用族删除旧启动/等待入口及超时 helper，再接入新路径和验证。替换的是执行机制，既有合法业务配置保持原语义；仅服务旧执行后端的配置或旁路若存在，明确失效，不兼容读取、不自动迁移、不静默回退。一次性切片通过不代表全量完成。

## Risks / Trade-offs

- macOS 没有 cgroup 等价边界，必须以真实进程树与逃逸 fixture 证明能力和限制。
- Core 同步 API 的异步传播可能涉及较多调用方；必须处理调用链而非在同步入口隐藏等待。
- 全局退出与项目 Stop All 并发、已接纳启动、Goal 自动续跑及共享 transport 是重点竞态。
- 日志脱敏、协议背压、持久化失败可能分别导致泄露、死锁和假终态，不能只做 UI 测试。
- 达到仓库文件大小门禁时按上述责任拆分，不能用 include/转发碎片藏代码。
- 不保证任意外部命令 exactly-once；围栏拒绝旧结果不等于撤销已发生的外部副作用。

## Migration Plan

按 [migration-inventory.md](migration-inventory.md) 的调用族完成全迁，任务和推进次序见 [tasks.md](tasks.md)。实施前重查 Git 与 active delta，保护并发工作。

## Validation Strategy

每个 delta Scenario 的计划映射见 [coverage-plan.md](coverage-plan.md)。本阶段只验证规格、映射完整性和既有 Current Coverage；实现阶段才接入真实测试、测量及 Agent/原生退出验收。验证记录见 [validation.md](validation.md)。


## 2026-09-26 Proposed 存储准备衔接

[统一升级设计](../consolidate-storage-and-unify-upgrades/design.md)允许 Project 按需准备。退出不能再以所有注册项目均已激活作为必要条件，应从实际 Host 执行、连接、Preview/Service 与维护操作所有权收集范围；已知未收束或未知资源仍阻塞，普通离线无本实例资源的项目只保留持久恢复事实。原有跨项目/未注册 Preview 所有权覆盖保持。

既有退出协调器前移至最小 Host 初始化，业务 RegistryState 尚未创建时也不能绕过准备操作的退出门禁。该衔接为 Proposed，当前源码与历史退出测试不能证明新准备流程已接通。

## 2026-09-27 退出静默失败的最小修复

现场 Project 准备失败后，Cmd+Q 保持项目列表且无退出反馈。进程采样时主线程在正常 AppKit 事件循环，三个直接 Provider 子进程仍存在。最早错误边界是退出清单把全局 ACP 连接数量归因于未激活 Project；随后首次审查错误只发送事件，未建立失败请求，UI 只有已有请求时才显示失败。

复用已有 ExitCoordinator 的准入、确认、阶段和失败门禁，将其连同待处理请求放在最小 App 生命周期中，RegistryState 引用同一实例。阶段与原因在同一锁内更新，事件仅发布完整快照，读取命令可在业务初始化前使用。清理继续归属领域停止路径和 ACP owner，不新增进程管理机制。有限执行和 Project 领域所有权无法核实时继续拒绝。

成熟方案核对：Tauri 2 的 [退出语义](https://v2.tauri.app/blog/tauri-2-0/)说明 AppHandle::exit 会重新触发 ExitRequested；[启动状态示例](https://v2.tauri.app/learn/splashscreen/)在 setup 前注册 managed state，再后台准备。采用其事件拦截后异步完成、最小窗口壳拥有应用状态的执行方式；沿用本项目已有快照回读合约，避免把事件当作持久状态或另建退出服务。单次成功放行先于资源审查，重复请求复用 Host 快照。

exit.rs 保留资源清单及投影结构；exit_coordinator.rs 拥有准入、退出请求、阶段与失败恢复，独立测试覆盖状态转换及并发准入。该拆分沿生命周期责任，保持业务资源到应用协调层的单向依赖。
