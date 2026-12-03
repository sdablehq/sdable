# Scenario 覆盖计划

状态：2026-10-25 的生命周期接口方案 E47–E49 已进入授权实施；定向执行结果、既有失败和用户允许未执行的 E2E 见 [owner-lifecycle-verification.md](owner-lifecycle-verification.md)；先前 E32–E42 和 Cursor E43–E46 的执行范围保留历史记录。当前映射包括 17 个进程 Scenario 与 49 个退出 Scenario。各行是验证计划，执行结果与证据边界以 validation.md 为准，未执行项目不得据此宣称通过。实际命令、结果和阻塞见 [validation.md](validation.md)；历史实跑按当时的退出规则保留，2026-11-24 两项裁决的实跑见[迁移验证](../migrate-application-platform/verification.md)。

`P` 对应 managed-process-execution 的后续全量迁移，`E` 对应 application-exit。编号仅用于此 Change 的检查清单，不进入产品 Schema 或持久数据。

| ID | delta Scenario | 验证方式与独立判断依据 |
| --- | --- | --- |
| P01 | 不同入口请求同一类外部执行 | Human 与真实 Agent 分别触发同一 Gate/OpenSpec；核对实际进程与所属回执；同 argv 两次执行不误去重；退出 0/非零/无法启动分别映射 |
| P02 | 运行涉及多层进程或外部交接 | Node Provider、容器、Playwright/Connector 真进程 fixture；核查适配器所属集合；用户 Terminal/Finder 哨兵不被关闭；第一方入口零残留 |
| P03 | 长期连接与有限任务同时运行 | 启动长连接后调度多个有限任务；与直接查询对照测量 Host/界面响应、任务推进和总资源上限 |
| P04 | 队列满载时收到停止请求 | 填满许可和队列，取消正在运行及排队任务；用同步 barrier 证明控制请求先于普通队列排空完成 |
| P05 | 多个 Host 操作修改共享 Git 资源 | 两个同仓库工作树、共享 ref 与独立仓库 fixture；验证冲突互斥、非冲突并发、多资源无死锁、同级 Agent 不被独占排队 |
| P06 | 有限命令超过执行期限 | 真实挂起子进程；在声明期限与清理宽限内结束，核查后代、退出结果、超时原因和 UI |
| P07 | 尚未启动的工作被取消 | 队列阻塞后取消；以子进程写入哨兵证明没有晚启动，许可归还且结果唯一 |
| P08 | 取消与进程自然退出同时发生 | barrier 控制退出/取消先后；技术回执只收束一次，结合既有 Turn cancelling/completed 测试验证领域结果 |
| P09 | 无法证明残留进程归属 | PID 身份不匹配、后代脱离进程组、无关活进程 fixture；失败关闭且无误杀，不能用模拟 pid 存在证明真归属 |
| P10 | 直接子进程退出但后代持有输出管道 | Shell 退出而后代保持两根管道；等待与 reader 均有界结束，验证后代清理或明确失败 |
| P11 | 命令连续输出而订阅者缓慢 | stdout/stderr 同时输出无换行大块数据，暂停订阅；测量峰值内存/日志大小，检查截断、可取消及终态不丢 |
| P12 | 协议或凭据通过进程管道传输 | ACP/MCP 帧完整性测试及 argv/env/stdin/Keychain 输出中的哨兵秘密；私有消费者得到值，日志/错误/事件/UI 均无泄露 |
| P13 | 界面错过运行状态通知 | 丢弃事件、卸载组件、重连与 Host revision 重置；重查得到实际阶段/终态，日志游标正确且不伪造百分比 |
| P14 | Service 正在启动但尚未就绪 | readiness barrier 前查询持久 Store 和原生 UI；必须看到 Starting，只有 readiness 成功才 Ready，失败有领域诊断 |
| P15 | 外部修改完成但结果持久化前 Host 崩溃 | 子进程写材料后在回执点故障退出并重开；核查已发生副作用，只对账不重放，未知状态与恢复入口可见 |
| P16 | 旧执行在围栏失效后返回结果 | 执行中推进围栏/revision/材料，释放旧结果；权威数据不被覆盖，技术回执与实际副作用仍可核查 |
| P17 | 调用方等待被丢弃 | IPC/等待 Future/订阅断开后核查监督任务与子进程；结果可查询，无孤儿与重复 owner |
| E01 | 退出时存在活动 Agent | Host coordinator 验证首轮展示活动工作，确认后进入 StoppingWork；ACP/连接 owner 真子进程测试通知、等待与回收；真实 Agent 活动 Turn 仍待原生验收。 |
| E02 | 退出时只有独立 Process 工作 | process 的隔离真进程测试覆盖 TERM、宽限 pending、显式 force、Child 回收；无 Agent 的活动工作确认由 UI owner 验收。 |
| E03 | 多项目 Agent 与 Process 同时运行 | exit Preview inventory/协调器测试覆盖全 Host 与重复退出；多项目原生运行矩阵仍待验。 |
| E04 | 退出时仅有空闲辅助进程 | connection_shutdown_tests 与 Native/Browser owner tests 覆盖无 Turn、EOF、等待、回收；UI 直接进度无中断提示。 |
| E05 | 退出与新任务接纳同时发生 | process::tests::shutdown_race_reaps_registered_child_before_ending_admission 使用登记 barrier；Agent refresh 使用 ExitCoordinator::admit 登记；cleanup 入口在 Closing 仍可执行。 |
| E06 | Human 取消退出 | coordinator 的 AwaitingDecision/Failed 返回应用与 admission 恢复；浏览器返回按钮；不把已停止任务重新启动。 |
| E07 | 等待确认时活动工作自然结束 | 首轮确认期间可刷新范围；关闭超时后只消费同一轮次的完整成功回执；进程与 Provider owner pending→正常重试真进程测试，原生整体自动退出仍待验。 |
| E08 | Human 确认停止并退出 | 新语义只在明确强制选择后执行 owner force；coordinator 强制门禁、Browser 二次确认、ACP/process force/reap 测试。 |
| E09 | 正常停止超过宽限期 | process TERM refuser、ACP EOF refuser、Preview Node process-group 与 Tilt/Native/Browser owner 真进程测试验证 pending 保留身份，首轮不强杀。 |
| E10 | 残留资源无法清理 | owner tests 与 ExitFailures 保留真实错误身份；UI 区分 notices/diagnostics；不可核实外部归属不杀，原生权限失败仍待验。 |
| E11 | 退出收束记录保存失败 | preview_lifecycle::tests 验证主错误、handling failure、持久失败及重试清理；完整 Host 保存故障矩阵仍待原生验收。 |
| E12 | 重复退出或前端暂不可用 | coordinator 合并重复请求、最小 Host 可回读；浏览器重复事件、丢事件和重挂载；无前端的原生决策路径待验。 |
| E13 | Human 仅关闭主窗口 | 保留原窗口最小化入口；原生点击主窗口关闭仍待验，不以浏览器 fixture 代替。 |
| E14 | Host 在确认或停止期间崩溃 | 现有恢复 owner/绑定测试保留记录与实际代次；强制 Host 中断后的原生完整恢复矩阵待验。 |
| E15 | macOS Dock 退出 | 现有 AppKit 桥接保留；新版 Dock/Cmd+Q/菜单普通关闭及强制矩阵待原生验收。 |
| E16 | 已完成 Change 留有等待输入的历史执行 | coordinator::tests 的 ActionStatus 与 needsInput 分类保留；历史事实不触发首轮确认。 |
| E17 | 退出确认列出具体阻碍项 | Host blocker 与 notices 投影、浏览器 Preview pending 列表、强制警告仅在明确选择后出现。 |
| E18 | 仅有应用启动时建立的 ACP 连接 | connection_shutdown_tests 的已登记未打开 Project + 空闲连接，自动正常关闭并回收，不依赖业务 Turn。 |
| E19 | Human 在退出清理失败后选择强制退出 | coordinator 授权仅 AwaitingDecision/Failed；UI 本地二次确认；所有者先 force/reap 后 Host 结束，原生最终终止待验。 |
| E20 | 退出清理进度可恢复 | coordinator 阶段回读、浏览器缺失事件后恢复、真实失败/待决定独立呈现。 |
| E21 | 未打开项目与空闲 ACP 连接并存 | connection_shutdown_tests 删除无关联 Project 拒绝依赖，保留真实空闲 ACP owner EOF/回收证据。 |
| E22 | 退出审查首次失败 | 故障注入区分仅展示读取与关闭必需读取：前者可由实际 owner 完成后正常退出，后者保留错误且不遗漏其他 owner；完整 Host 路径待新增验收，原首错测试不足以证明。 |
| E23 | 准备退出超时可回读并重试 | coordinator preparation pending/notices 与重复请求、返回/重试；storage-preparation/app-exit-progress 浏览器夹具，持久断点原生矩阵待验。 |
| E24 | 未打开项目不等于本实例存在活动工作 | exit snapshot 去除 verify_project_exit_ownership 前置组合；仅实际活跃 Project 域与全 Host bindings/owner 决定清理范围。 |
| E25 | 未打开项目与有限启动探测并存 | process 原子登记/关闭 barrier 与 probe refresh admit；有限进程不再与未激活 Project 归因，真实刚启动 App 退出仍待验。 |
| E26 | 业务状态建立前退出准备中的应用 | 最小 Host 的 complete_pre_business_exit/resume_preparation_exit 先等待准备安全边界，再调用实际进程 owner；Registry 建立后复用完整关闭。 |
| E27 | 当前或退役 ACP 连接尚未退出 | acp_process/connection_shutdown owner tests 覆盖当前与 retired 连接，正常 EOF pending 和明确 force 回收。 |
| E28 | 关闭后异常结果的显式重试 | connection_shutdown 与 Preview record_stop_outcome 的 pending/失败重试；不重放 Prompt 或已完成业务命令。 |
| E29 | 无 Session 但存在 Preview | exit::preview_tests inventory、Preview owner typed pending、浏览器无 Session 的 Preview 通知；原生真实 Preview 路径待验。 |
| E30 | Preview 所属项目已移除 | exit::preview_tests 从全 Host RuntimeStore 枚举 removed Project binding，使用冻结 service 配置及原 owner；原生移除场景待验。 |
| E31 | Preview 停止失败后重试 | preview_lifecycle pending/错误身份/成功重试、service_bundle settlement tests、Node process-group/native record 真进程测试；正常等待保留资源和 receipt。 |

| E32 | 返回应用后的旧关闭结果迟到 | ExitCoordinator 请求身份测试与 18 项退出浏览器夹具覆盖旧事件、快照、取消结果和命令错误；原 Child 的关闭意图由 return_to_app_does_not_reset_old_child_close_intent 验证，旧 lease 的匹配规则由 NativeSessions 既有用例验证。 |
| E33 | 退出期间仍需启动关闭子命令 | closing_admission_keeps_cleanup_commands_supervised 验证正常/force 围栏下清理命令仍登记、业务 spawn 被拒、正常关闭不打断清理；service_bundle execute 与 Tilt disable 使用同一清理入口。真实 Provider/Tilt 联合退出仍待原生验收。 |
| E34 | 一个所有者缓慢不延迟其他独立关闭通知 | app_exit/shutdown 的生产调度边界以 barrier 验证独立任务全部启动后才等待，正常/force 两种调用均复用该边界；Preview Provider 与 Native 成员先通知后等待。原生多 owner 全链仍待验。 |
| E35 | 关闭请求遇到正在使用的资源所有者 | acp_process::closing_tests、workspace_tilt::shutdown::tests、preview_provider::tests 与 PreviewController 操作围栏测试覆盖 Child/Session/Bundle/实例 busy；busy 有界 pending，释放后经原 owner 重试。Project 停止围栏保持有界等待。 |
| E36 | 资源身份不能核实 | Node process-group 身份不符 fixture 与既有 Tilt unknown owner 测试保持无误杀和材料；有限进程 reap/信号共用锁避免已回收 PID 被再次信号。macOS 权限与全部外部子树故障矩阵待验。 |
| E37 | 安装更新复用关闭能力但保持原授权 | commands::app_update::tests 验证 pending/失败阻止安装、确认摘要与授权；UpdateFence 释放自身准入，未批准无安装。保留已有 app-update 浏览器诊断合并失败，不改断言制造通过。 |
| E38 | 监督主进程结束但所属后代仍存活 | workspace_tilt::shutdown::tests 的 exited_tilt_leader_keeps_descendants_owned_until_forced_group_reap 使用真实进程组证明 leader 已退但后代仍待关闭，明确 force 后回收；未知 inherited pipe 后代不猜测归属。 |
| E39 | 正常关闭触发正在进行的协议调用失败 | Browser in_flight_transport_error、Native exit_retains_a_refusing_native_daemon、probe initialize_error_during_exit 与 ACP owner 测试覆盖真实协议错误后仍保留 Child；测试用握手触发关闭与错误次序，不把 fixture 等同真实 Provider。 |
| E40 | Turn 结束释放仍待关闭的辅助资源 | NativeSessions 的实际 stop_owned/clear 在进行中的协议调用上验证 lease release 不丢拒停 helper，既有 lease 测试验证匹配与替换；真实 Agent Turn cancel/complete 到 helper 的完整链仍待独立验收。 |
| E41 | 正常退出期间原执行期限或输出排空期限到达 | process::closing_tests 的原执行期限、reader 排空期限与 probe 错误路径验证关闭模式下保留 timeout/Child、不暗中 KILL；原 process deadline/输出测试保留非退出时原行为。 |
| E42 | 关闭调用的等待被丢弃 | aborting_caller_preserves_finite_child_supervisor 验证真实 Child 在调用等待 abort 后仍登记；app_exit/shutdown 生产监督边界验证 IPC 等待丢弃后仍汇总结果，正常重试与已授权 force 均由 Host 任务持有轮次。 |

| E43 | Cursor 空闲连接按 Provider 正常关闭 | providers/cursor/closing_tests 的真实协议子进程验证通知、143 接纳、最后使用方退役；显式运行真实 Cursor 的仅握手用例验证正式 Host 路径，原生 App 另行记录。 |
| E44 | 其他 Provider 保持原连接关闭约定 | 同一 EOF 后不退出的协议 fixture 分别绑定 Codex、Claude、OpenCode、Custom，确认保持 pending 且没有收到 Cursor 通知；显示名相同仍不改变策略。 |
| E45 | Cursor 关闭通知拒停或失败后恢复 | owner 忙态既有测试及 Cursor 拒停 fixture 覆盖有界 pending、成功通知只发一次、之后自然结束与重试；acp_process::closing_tests::provider_notification_failure_keeps_native_cause_and_owned_child_for_retry 在 hook 边界注入原生通知错误，经生产 SessionController 验证原因保留、Child 存活及恢复重试，不冒充实际 OS 权限拒绝。 |
| E46 | Cursor 非本次关闭导致的异常退出 | Cursor fixture 在未通知前退出 143、通知后退出其他失败码，验证原异常诊断及重试回收；不得以 Provider 身份直接放行。 |

| E47 | 接受停止请求后仍有收束责任 | 本轮定向证据：process/ACP/Native 原 owner、reader 和必要结算测试，共同 ShutdownBatch 交付握手及真实 OpenCode 只读发现关闭；完整真实 Agent/App E2E 未执行。原计划：用生产 owner + barrier 分别暂停 Child 回收、reader/结果接收、领域保存，验证 request_stop 接受后仍 pending，最终完成才收束；通知与收束的公共报告进入真实协调消费。 |
| E48 | 关闭报告同时包含剩余资源与真实失败 | 本轮定向证据：共同报告、progress 实际消费者、ExitFailures 与 Native release 的混合报告及原 errorId；ACP 既有两项失败保留。原计划：同一批次安排健康 owner、拒停 owner 和保留原 errorId/handling_failed 的失败 owner，经过同一报告投影到进度与最终门禁，核对全部剩余项和诊断、独立关闭不短路。 |
| E49 | 关闭观察耗尽预算后仍保留所有权 | 本轮定向证据：真实 finite Child 固定截止时间和新资源隔离、监督结果交付握手、原操作 timeout、ACP 原实例及 Native 成功不重放恢复；同 request retry/返回新 request 的最终 gate 回归。原计划：受控时钟/真实 worker 握手验证同轮重复等待不延长截止时间，等待丢弃不销毁 owner，原操作超时仍是原错误；显式继续关闭仅完成剩余责任，无重复停止或业务重放。 |

## 执行与权威边界

- Rust 单元由原生模块发现，新增 Node 真进程测试位于 runtime/service-bundle/process-group.test.mjs，并接入既有 Catalog；不维护 Rust 单测文件白名单。
- 子进程测试用 ready/registration 握手与实际回收判据；源码检查、fixture 和浏览器不能证明安装版 Cmd+Q/Dock 或真实 Provider 全部工具子树关闭。
- 保留 Current Scenario catalog/basis。此表覆盖 active delta；未经独立原生/真实 Agent 验收不推广 Current、不声称 Human Accept。
- IPC 检查的基线不一致按用户决定保留；详见 validation.md，不通过修改无关断言制造通过。
