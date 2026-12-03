# 生命周期协调与资源 owner 关闭接口方案

方案形成时状态：Proposed，2026-10-25，当时仅交付方案，运行时代码尚未按方案修改；源码检查基线为 `22e8b5bc1`。用户随后明确授权实施、验证和提交，并允许不做端到端验证；本轮实施、独立 CR 修复及实际验证边界见 [owner-lifecycle-verification.md](owner-lifecycle-verification.md)。本轮仍使用外部工程工具和手工治理，不产生 Sdable Definition 确认、Ready、Human Accept、Current 推广或发布。

## 1. 设计决定

保留一个应用生命周期协调入口：`ExitCoordinator` 决定本轮关闭意图、准入、Human 决策和最终放行；资源 owner 接收停止请求，自行停止、回收并完成所属必要保存；`TaskSupervisor` 持续接收工作与结算结果。协调层只组合这些结果，不持有 Child、连接、Turn 或 Service 的第二份生命周期。

关闭合约分成两个动作：`request_stop` 接受意图；`wait_settled` 观察真实收束。把现有 `ShutdownBatch` 提炼为这个合约的调用与观察边界，把领域结果到公共报告的转换收敛到各 owner 的适配处。退出汇总和进度展示消费同一报告。

本次范围是正常退出、既有明确强制关闭及返回应用的接口收敛，并保持更新、准备阶段和现有领域停止调用方的行为。全量 ProcessExecutor 迁移、统一启动框架、新持久任务库、自动业务恢复及 Provider 权限调整不在本轮内。

## 2. 有边界的问题归集

| 现象与触发条件 | 已有证据 | 原因或待验证判断 | 本轮责任边界 |
| --- | --- | --- | --- |
| 启动探测被退出关闭，却报告模型刷新失败 | 已完成的 [探测中断修复](../settle-agent-discovery-on-exit/verification.md) 有同次 App 日志、生产 owner 路径和真实 OpenCode 只读测试 | 该故障的关闭中断被上层当作 Provider 失败；该因果链已在 `22e8b5bc1` 修复 | 保留 `ResourceClosing`、目录 generation 和原错误传播；作为新合约的首个回归纵切，不重复修复 |
| 不同关闭返回值在汇总与进度中各解释一次 | [owners.rs](../../../apps/desktop/host/src/commands/app_exit/owners.rs) 与 [progress.rs](../../../apps/desktop/host/src/commands/app_exit/progress.rs) 分别匹配 `OwnerCloseResult`；[shutdown.rs](../../../apps/desktop/host/src/commands/app_exit/shutdown.rs) 还负责从中提取主错误 | 共同的关闭结论分散在多个消费者，增加漏传 pending、诊断及恢复信息的风险；源码重复本身不证明每个分支已有用户故障 | owner 适配只生成一次公共报告，汇总与展示共享其语义 |
| 名为 request 的关闭入口同时通知并等待 | [有限进程 owner](../../../apps/desktop/host/src/control_plane/process/ownership.rs) 的 `request_close` 包含信号、等待和结果；[ACP registry](../../../apps/desktop/host/src/agent_runtime/acp_process/registry.rs) 的同名入口包含 `close_group` | 接口无法直接表达“已接收停止”和“已证实收束”的不同保证；现有批次已经并行启动，不能描述为所有 owner 都串行关闭 | 原 owner 拆开意图接受与观察，保留域内协议及依赖顺序 |
| 不同层分别创建等待预算，结束条件不易组合 | `owners.rs` 中连接宽限、Native release、process task 和根监督各有预算；`TaskSupervisor::finish_work` 已明确技术完成不等于领域完成 | 属于接口组合风险；尚未证明所有超时都来自预算叠加，也不据此修改全局秒数 | 同一观察窗口传递单调截止时间；保留 owner 的资源预算和最终领域回读 |

此次已确认的结构性问题位于 owner 报告与生命周期编排之间。其他历史退出错误的根本原因尚未确认，不并入本轮修复结论。现有原子准入、owner 保留、独立关闭及请求身份隔离是复用基础，不重新建设。

## 3. Spec 与成熟方案

产品行为以本 Change 的 [application-exit delta](specs/application-exit/spec.md) 为准。本方案修改既有 delta，不建立另一份行为权威。

| 依据 | 复用或补充 |
| --- | --- |
| [application-exit Current](../../specs/application-exit/spec.md) | 顶层准入与登记原子性、必要续作、资源及持久化门禁、重试不重放、旧请求隔离 |
| 本 Change 的 application-exit delta | 复用 E05、E09、E11、E26、E28、E32–E35、E37、E39–E42；在“正常与强制退出复用资源所有者”补充 E47–E49：通知不等于收束、混合报告、观察期限 |
| [agent-connection Current](../../specs/agent-connection/spec.md) | “Session 运行资源关闭由唯一连接所有者幂等结算”：实例身份、真实回收、reader、必要记录、并发与迟到关闭，不改写这些要求 |
| [任务监督 delta](../supervise-host-task-failures/specs/application-exit/spec.md) | 原任务结果与领域结算持续接收，单项失败不放弃其他独立 owner，重启使用原事实 |
| [探测中断 delta](../settle-agent-discovery-on-exit/specs/agent-connection/spec.md) | 预期中断回 Pending、真实失败保留、返回后仅补充 Pending 只读发现；新方案不发明另一套操作结果模型 |

Current 与 active delta 对首轮确认和强制时机已有历史差异；本轮接口方案沿用本 active Change 已有的正常关闭和明确强制约定，不据此宣称差量已推广，也不再设计一轮交互变更。

| 成熟机制 | 采用的约束 | 项目适配 |
| --- | --- | --- |
| [Tokio graceful shutdown](https://tokio.rs/tokio/topics/shutdown) | 分开决定关闭、通知、等待；任务需要机会完成清理 | 用现有 `ExitCoordinator`、owner 和 `TaskSupervisor` 实现，无须为相同职责引入另一个运行时 |
| [.NET Generic Host 生命周期](https://learn.microsoft.com/en-us/dotnet/core/extensions/generic-host#ihostapplicationlifetime) | Host 协调应用阶段，服务承担自己的停止 | 借鉴责任分离；资源依赖来自实际调用链，不假定框架自动推导关闭顺序 |
| [Tokio TaskTracker](https://docs.rs/tokio-util/latest/tokio_util/task/task_tracker/struct.TaskTracker.html) | 任务等待和接纳限制是不同职责；close 本身不阻止新增任务 | 保留已有原子准入和接收结果的 JoinSet，不把“集合为空”作为业务完成证明，也不为命名一致更换监督器 |
| [spawn_blocking](https://docs.rs/tokio/latest/tokio/task/fn.spawn_blocking.html) | 已开始的阻塞任务不能靠 abort 停止；等待超时不等于工作结束 | 观察期限不销毁 owner；原执行者继续承担回收和结果传递，恢复依旧核查实际事实 |

同一 owner 内可使用结构化并发和协作取消；一个独立 owner 的失败不能触发取消其余 owner 的清理。默认复用现有依赖及通知机制，本方案不要求增加 Tokio util 或服务框架。

## 4. 模块职责与调用方向

```mermaid
flowchart TD
    Entry[菜单 / Dock / 更新 / 准备阶段] --> EC[ExitCoordinator：意图、准入、决策]
    EC --> Wiring[Host 组装：选取现有 owner]
    Wiring --> Batch[ShutdownBatch：请求与观察]
    Batch --> Process[有限进程 owner]
    Batch --> Session[Session / Project owner]
    Batch --> Preview[Preview owner]
    Batch --> Preparation[准备 / 维护 owner]
    Session --> ACP[ACP 连接 owner]
    Process --> Report[共同关闭报告]
    Session --> Report
    Preview --> Report
    Preparation --> Report
    Report --> EC
    EC --> UI[同一退出快照与进度]
    TS[TaskSupervisor：接收工作与结算结果] -.监督.-> Batch
```

| 边界 | 拥有的职责 | 输入、消费者及生命周期 |
| --- | --- | --- |
| `control_plane/exit_coordinator` | 现有退出 request/revision、顶层准入、正常/明确强制决策及最终单次放行 | 原入口请求；UI 读取快照；返回后旧请求失效。保留同一实例 |
| `control_plane/shutdown`（拟提炼） | 从现有 `ShutdownBatch` 移入共同报告和有界观察；不保存领域事实 | Host 组装提交既有 owner 的观察句柄；协调器与进度消费报告；寿命限于本轮观察 |
| 原资源/领域 owner | 资源范围、停止模式、协议、结果、回收、必要记录与恢复 | 原注册/启动入口产生身份；关闭适配引用同一实例；未收束或未按原契约交接时继续持有 |
| `TaskSupervisor` | 已接纳 Future/阻塞工作的结果接收与结算回调 | owner 提交，原领域结算；保持到受监督结果交付完成，不据技术任务终态写业务终态 |
| `commands/app_exit`、`app_update` | Tauri/RegistryState 组装、入口授权和既有响应投影 | 只引用已建立 owner；保留原命令签名，更新安装继续受原批准及关闭结果门禁约束 |

依赖方向保持为 commands → control_plane / 领域 API。共同关闭模块不得反向依赖 commands、Tauri 页面或某个 Provider；涉及 AppHandle 的实例装配留在 commands。使用当前有限 owner 集合的静态组装，不增加动态插件注册表、持久资源清单或通用依赖图调度器。

## 5. 最小接口

以下是拟议内部接口语义，具体 Rust 类型在实施首批确定；不增加 Agent 或 UI 必填字段。

```text
owner.request_stop(mode) -> Result<CloseObservation, ErrorInput>
observation.wait_settled(deadline) -> CloseReport
```

- `mode` 只类型化既有正常/已授权强制区别，由现有控制边界决定。普通调用方不能自行携带绕过准入或强制权限。
- `request_stop` 在原 owner 中先建立关闭决定，停止该范围的新使用方和续跑，并启动受监督的停止过程。它不等待 Child、reader 或持久化结束；耗时协议通知在原受监督任务中执行。普通操作锁忙时沿原 owner 的关闭控制路径处理，不能无限占住通知其他 owner 的调用链。
- `CloseObservation` 引用原 owner 及已有实例/generation 范围。它是对该次关闭的观察句柄，不发明新的业务身份，不接管 OS 资源。等待尚未 poll 或观察者被丢弃，都不能阻止已接受的关闭继续执行。
- 已有部分资源接受请求而另一些请求失败时，原 owner 保留所有已发生事实，通过可用观察返回混合报告。只有无法建立该观察关系等整体入口失败才返回 `Err`；该错误仍由协调层收集，不能用 `?` 跳过其他独立 owner。原 owner 始终保留后续恢复责任。
- `wait_settled` 等待原结果接收、资源回收与适用的必要保存。普通重复观察不再发送停止信号；明确重试沿原 owner 的幂等路径推进剩余责任。资源 owner 只证明其范围，领域 owner 负责把依赖资源和记录合并为本领域完整收束。

共同报告只需要承载现有的两类未完成事项以及恢复说明：

| 报告内容 | 原权威与处理 |
| --- | --- |
| `pending` | owner 给出的具体剩余资源/责任及原因，使用现有资源身份；观察到仍活着或尚在保存不能伪造错误 |
| `failures` | 原 `ErrorInput` / `ScopedError` 及适用的资源关联，保留 occurrence、主错误与 `handling_failed`；真实观察失败不降格为普通等待 |
| 已有恢复说明 | 保留现有 connection recovery 等信息，仅用于解释已完成事实，不作额外门禁 |

同一报告可同时有 pending 和 failures。只有二者均为空、owner 已确认全部后置条件时，报告才表示该范围收束；无法观察不得以空报告返回。failures 表示仍影响本轮收束的失败；原 owner 重新核验并确认恢复后，历史错误保留在既有诊断或恢复说明中，不能独立造成永久阻塞。已完成项留在原 owner 的事实中，不另建持久 completed 清单。

`OwnerCloseResult` 的领域分支及公共报告转换只保留一个权威位置；进度与最终退出门禁不再各写一份解释逻辑。报告内的结构化错误由原生产者分类一次，统一层只传递。现有 `finish_work` 等接口若把“仍在等待”与监督器真实故障都返回为错误，应在原监督边界提供有类型的等待结果，再由适配消费；不能在退出侧解析错误字符串来区分。应用最终放行仍要求监督接收结束后回读必要领域事实，报告空或 JoinSet 空都不是独立的业务证明。

## 6. 停止与等待顺序

1. `ExitCoordinator` 的关闭转换与现有 `admit` 检查/登记共用原子边界，关闭新顶层准入；停止维护续跑，保留已接纳工作所需结果接收、停止与必要保存入口。
2. 组装层从现有 owner 确定范围，先使所有关联 owner 的关闭策略生效，再向独立 owner 发出请求。单项请求失败继续收集其他项。
3. owner 内部按真实依赖关闭：Session/Project 先给 Turn 取消及必要结算机会，再按现有宽限交由 ACP 关闭；应用级连接适配同时覆盖无 Session 的临时发现和退役连接，不能只从活动 Turn 清单确定范围；Preview 保留 frozen Service、原 Provider、进程组和记录；准备任务停在已有存储安全边界。有限进程关闭只通知自己拥有的执行单元，不抢先终止 ACP/Preview 的资源。
4. 每个 owner 的一次观察窗口只确定一个单调截止时间，下层沿该截止时间使用剩余预算。保持现有资源宽限的配置含义，不凭本方案将全部 owner 改成相同秒数。依赖阶段所需宽限在 owner 内明确分配，不能每层重新开启完整预算。
5. 到期返回具体 pending；观察者可以结束等待，但受监督的关闭任务、Child、reader 和必要写入责任仍存活。已开始的阻塞任务也遵守此规则。协议/原操作本身的真实超时继续保留原错误，与观察窗口结束分开。
6. 资源和领域 owner 完成后，等待 process 输出/退役任务及根监督中的 Work/必要结算，并回读领域事实。`TaskLifetime::Shutdown` 的本轮编排不得等待自身；不要用无差别 `finish_all` 替换根监督的既有等待。
7. 全部确认收束后由同一请求取得正常退出许可；否则通过同一快照展示剩余项和诊断。结果接收器、存储及依赖服务保持到其消费者完成，不能为了清空任务数先关闭它们。

本方案只约束可正常调度时的有界观察，不声称任意死锁或进程强杀仍能按时完成。关闭自然完成时复用现有 watcher 更新原退出意图；无需通过 UI 定时器重新驱动。

## 7. 返回、重试与操作结果

- 返回应用使本轮协调请求失效，并恢复可安全恢复的准入。它不撤销已经送达原资源的停止，不清空未完成 owner。
- 旧观察句柄始终绑定原资源；新连接或新一轮退出使用既有实例/generation 与 request/revision。迟到结果可以结算旧资源，不能终止 App、覆盖新目录或关闭新资源。
- 同轮自动观察使用原截止时间；Human 明确继续关闭可开启下一观察窗口，依旧只推进原 owner 剩余责任。记录保存失败后只补齐保存，不重跑进程或 Prompt。
- 明确强制沿现有授权及可证明归属的资源边界升级；本方案不修改强制退出的交互和异常终止语义。
- 更新复用共同关闭合约，保留原安装批准与校验；pending 或失败不能进入安装，返回仅释放自身限制。
- 操作结果和关闭结果分开：`ResourceClosing` 说明本次已接纳探测被资源关闭中断；它不证明资源收束。真实 Provider/reader/保存错误继续传播。`NotAdmitted` 只用于尚未执行的顶层请求，不可由等待结束或取消推导。
- 返回后复用既有 `resume_pending` 补充 Pending 只读目录；Ready、真实 Failed、旧业务命令、Turn 和 Prompt 不自动重跑。普通 Session/Change 停止及空闲回收继续使用自己的原授权和作用范围。

## 8. 有限实施批次与文件所有权

方案形成时要求在交付方案后停止，并为后续授权实施规定以下顺序；这些是当时的有限批次设计。用户现已授权按本方案实施，当前工程进度与 E2E 豁免见 [tasks.md](tasks.md) 和 [实施证据](owner-lifecycle-verification.md)，不由本节历史计划推断验收完成。

| 批次 | 文件责任与改动 | 进入下一批的条件 |
| --- | --- | --- |
| A：共同报告与观察边界 | 由单一实施者拥有 `control_plane/shutdown`、现有 `app_exit/shutdown.rs`、`progress.rs` 的公共语义；迁移 `ShutdownBatch`，移除原等价实现；在 TaskSupervisor 原边界区分观察待完成与真实故障，保留结果接收语义 | 生产批次边界证明通知与完成分开、混合报告、独立 owner 不被短路、等待丢弃不丢结果 |
| B：首个纵向闭环 | finite/process、ACP owner 及 Agent discovery；拆分现有通知/等待，复用 `ResourceClosing`；共享 owner 同步检查退役、错误、超时、Drop 和重试调用方 | 真实子进程与真实 Provider 只读发现覆盖退出中断、真实失败、Pending 恢复及无残留；不把只读查询写成真实 Turn 证明 |
| C：其余既有 owner 与入口 | Session/Project、Preview/Native release、准备任务、app_exit/app_update；只做共同接口适配及必要依赖顺序收敛 | 必要保存失败可恢复；启动与关闭竞态、更新批准、旧请求和资源代次隔离通过；共享 owner 的非 App 调用方行为保持 |
| D：删除旧路径与验收 | 删除已替换的异构汇总和进度双重分类；移除退出侧直接资源操作及重设预算的旁路；沿原 Catalog 验证 | 旧入口无可达双轨；OpenSpec、coverage、相称实现检查、原生及真实 Agent 证据分层成立后再讨论 Current |

迁移采用逐 owner 的原子切换：同一批次删除旧可达入口并接通新入口，不保留兼容读取、静默回退或同一资源双轨关闭。原已完成探测中断修复是需要保留的行为，不是待删除的兼容机制。

源码体积在实施前重查。当前 `acp_process/registry.rs` 为 800 个物理行，应优先在同域内提取“连接集合关闭协调”职责并留余量；若修改达到 900 行，先按仓库规则输出文件拆分检查。不得把协议与实例事实拆成无主 helper 或用转发隐藏代码。本次已核对的其余协调文件低于该门槛；实施涉及的其他文件按实际清单重新检查。

## 9. 验证与交付判据

| 必须证明的路径 | Spec 依据 | 最小验证 |
| --- | --- | --- |
| 停止已接收，Child/reader/保存仍未完成 | E47、Current 唯一连接 owner | 同步 barrier 控制生产 owner 的各完成点，确认不能提前放行；最后完成后正常收束 |
| 同一批次成功、pending 与真实失败并存 | E48、E34、任务监督 delta | 生产报告进入进度和最终门禁，两处呈现相同剩余项与原错误身份；健康 owner 仍完成 |
| 观察到期、再次观察、显式重试 | E49、E09、E28、E42 | 可控时钟/握手证明同轮不重设截止时间，不重复效果；观察丢弃后真实 worker 仍归属，后续只完成剩余责任 |
| 关闭与新工作/清理子步骤竞争 | E05、E33、Current 准入 | 原子登记 barrier 与实际启动哨兵；清理可执行，未接纳业务无副作用 |
| 返回应用后旧结果、新连接、新退出并存 | E32、探测中断 delta | 原 request/generation 测试走生产消费；原生返回路径单独观察，已停止业务不重放 |
| 必要保存失败、重试、重启恢复 | E11、E14、任务监督恢复 delta | 原领域存储故障注入与回读；已发生效果不重跑，重启使用真实记录与资源事实 |
| 原生退出和真实 Agent | E01、E15、E25、E29 | 构建产物身份明确后分别验证 Projects 立即退出、活动 Turn/工具与 Preview、Cmd+Q/菜单/Dock；记录实际 Provider 及支持的资源范围 |
| 更新和准备阶段 | E23、E26、E37 | 原准备安全边界与更新批准回归；pending/失败不得安装，未建立 RegistryState 时仍能报告 |

Rust 单测靠近被测模块，集成和 live 路径使用现有 `quality/` 与 Catalog；不新增测试调度框架，不维护源码字节或私有结构快照。完整 Core/Host/前端检查沿单一 Catalog 入口，真实 Provider 和原生路径分别执行与留证。

方案阶段当时只运行 strict、Scenario 映射、Current coverage、链接与 diff 检查；后续授权实施与本轮独立 CR 修复的实际结果见 [实施证据](owner-lifecycle-verification.md)。既有两项 ACP 测试失败、Clippy 的 `process/effect.rs` 失败以及 Catalog 行数门禁已记录在[前次验证](../settle-agent-discovery-on-exit/verification.md)，本轮不重新调查或修复；后续实施所需验证若受其阻塞，须呈现原证据和影响，由用户决定。

当时的方案交付不证明新接口已经实现或上述运行时矩阵已通过；当前工程状态及用户允许未执行的 E2E 范围以 [实施证据](owner-lifecycle-verification.md) 为准。实际方案检查见 [validation.md](validation.md)，实施状态见 [tasks.md](tasks.md)。
