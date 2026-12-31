# 06 Provider 驱动对齐审计

## 1　起点与判定范围

要验证的是 **一个会话的操作能否始终到达本次获取的驱动，并如实带回原生身份、能力与结果**。从[协议与适配 06](protocol.md)、[会话路由取舍](../agent-foundation-assessment.md#一次会话如何贯穿四项能力)、[原变更的行为要求](../../../openspec/changes/verify-agent-driver-contract/specs/agent-collaboration/provider-protocol/spec.md)确定分母。考察获取、打开或恢复、发送、历史模式与读取、追加、交互回应、取消、关闭与释放。覆盖缺能力、异步失败、换代和晚到。用第三驱动检验上层是否还需通道判断。08 提供运行绑定，10 管原生会话，12 管投递结算。三者与驱动交界处都要核查。

### 来源固定

[stablyai/orca 的固定树](https://github.com/stablyai/orca/tree/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire) 为 `9cd269192b8e1b326e2f6ddffd0958e509ffcf59`。下表按该树行号定位。W 为 `src/main/native-chat/agent-session-wire/`，P 为其下 `providers/structured-agent-session-`，文件省略 .ts。

| 代号 | 固定片段 |
| --- | --- |
| A | [P adapter 57–400](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/providers/structured-agent-session-adapter.ts#L57-L400)，含 P adapter-account 9–32、adapter-permission 5–45、adapter-stop 15–114 |
| R | [P adapter-router 23–382](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/providers/structured-agent-session-adapter-router.ts#L23-L382)，P adapter-router.test 1–13，src/shared/bots/groups/bot-group 的 isBotGroupMemberSession |
| Q | [P acquisition-route 10–169](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/providers/structured-agent-session-acquisition-route.ts#L10-L169)，W startup/structured-agent-session-provider-open-contract 11–43 |
| G | W providers/structured-agent-registry 7–74、structured-agent-definition 7–58 |
| I | P dispatch-input 9–114、[dispatch-outcome 6–29](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/providers/structured-agent-session-dispatch-outcome.ts#L6-L29)，W delivery/structured-agent-session-delivery-loop 1–435 作消费侧校验 |
| E | P adapter-errors 1–101，W acquisition/structured-agent-session-acquisition-errors 1–27、termination/structured-agent-session-provider-exit-proof 1–72，src/main/provider-process/provider-error-chain 1–23、src/shared/errors/error-message 1–3 |
| X | src/main/acp/session/acp-structured-session-adapter 46–366、src/main/acp/turns/acp-dispatch-rejection 1–61，检查具体驱动的行为 |

本地证据目录 `.test-results/parity06/`。上表 21 份原文在 orca/，Git blob 见 github-blobs.json。另经 GitHub 按同一提交直接查阅下列依赖及测试，可由路径和 blob 复取。

| 代号 | 路径 | Git blob |
| --- | --- | --- |
| S | W startup/structured-agent-session-startup-attempt-contract.ts 14–79 | `852fdd2146a2a4ef7976ce478138b7e1b90b965f` |
| C | src/shared/agent-session/capabilities/agent-session-capabilities.ts 1–31 | `1859b91be0d84ebce4a2c91f6dd6f84858f694b7` |
| G+ | src/shared/agent-session/lifecycle/records/agent-session-stored-agent.ts 1–23 | `d7173ac5265eea7940d476de02b2b6ff10ba0979` |
| V | W host/testing/structured-agent-session-unsent-codex.test.ts 63–284 | `0bc7c3987046159d6ff744f91e555ed88bd0bdcd` |

审计单位是上述驱动接口、继承、路由实现及直接输入输出。测试和具体 ACP 实现用于辨别必选语义与可选实现。不从接口推断每家原生驱动已实现，不声称运行过 Orca。

### 目标固定

Sdable 从 `5b16a3fe0253f18571292ffc3ab526599ceb480f` 加未提交的工作树起算。下文 Rust 路径默认相对 `apps/desktop/host/src/agent_runtime/`，按快照行号。以 start/agent_runtime/ 和 start/steering_history_live_tests.rs 为准。后者对应 quality/cases/rust/desktop/agent_runtime/ 同名文件。九份差异文件在工作树与快照均匹配 start.sha256，含新增文件，不能只看 start.patch。快照外引用以该提交为准。

| 证据 | SHA-256 |
| --- | --- |
| start.sha256 | `d83cd665401d3dbff45b209d647d7594c797855eb5ea373d47dd5fa40e5b93e1` |
| start.patch | `592358408e2cc4611a5ea7449398c91594e985ff83218539bf48583f145fc654` |
| start/ 284 份 | `1507bb7b3ca2917e5bc93ded6d2b293e9d7ccf3786d7b09276acc8e85fc2feef` |
| orca/ 21 份 | `9b8d45b130ecb8b018ac61a4e6e7069e5f57e5e48f907611d298329763ed5b90` |
| baseline.log | `b41b892573f127876b1e06bc74d014d2e9047a036e1472e24c16a76627fdb7e3` |

目录指纹在证据目录内按 `shasum -a 256 $(find start -type f | LC_ALL=C sort) | shasum -a 256` 重算，来源替换 start 为 orca。baseline.log 记录 18 通过、2789 过滤，含 SDK 合约、受控 Cursor 与第三驱动。仅作改造前样本。[旧实测](verification.md)的 Cursor 到未登录为止，不能替代本次真机验证。原任务的勾选不作为本次等价证明。

## 2　先列全，再决定范围

### 从 Orca 查向 Sdable

从 A 的交叉类型展开，顶层成员共 **88** 个，主体 60，Stop 12，Permission 9，Account 7。下表按成员归类，每个成员只列一次。带 * 的成员在 A 声明但 R 没有同名转发。未标 * 也不代表所有驱动都实现。R 的独立入口 closeAll 和私有分派规则单列。D 代表 supervisor/driver.rs，U 代表 supervisor.rs，T 代表 steering.rs。

| 组 | 成员与源位置 | 路由语义及目标入口 |
| --- | --- | --- |
| O1 | A197–205 supportsCreate、supportsLocation、acquire、releaseAcquisition、hasOwnedAcquisition、stoppedAcquisition | R33–50、308–321 按登记检查地点，缺失返回 false。Q 区分获取、拥有和已停回执。preparation.rs 206–370、D174–355 |
| O2 | A196、206、291–300 open、dispatch、holdsLiveProviderProcess、endedBeforeAcquire、startupEnding、retireStartup | R52–54、187–201 活跃者接手打开和发送。启动结局可能晚于路由删除，以精确代次跨适配器查找及退休。D428–472、acp_turn_session.rs、cursor_sdk/session.rs、acp_process.rs |
| O3 | A249–289 holdsDispatch、usageLimitResetRead、confirmIdle、reconcileStaleChildWork、liveTurnId、steeringMode、takesSendNow、queueBoundaryState、requiresModelTransitionRestart、requiresCliUpgradeRestart、capturePendingOutput、heldSends | R164–186 缺失按字段返回 false 或未提供。空闲 idle/busy/unknown，Turn 标识/空闲 null/未知，追加 inject/queue，边界 drain/hold，升级可 pending，已持有输入集合缺失时保守处理。T468–542、session_controller/idle_reclamation.rs、acp_host/idle.rs、Core 队列 |
| O4 | A207–248、352 rewindSupport、prepareRewind、recoverRewind、rewind、forkForRewind、compact、changeThreadGoal、copyConversation | R90–112、136–146、154–156、267–273。回退按活跃或记录能力，群组只读否决，未实现返回 unsupported。压缩缺失抛错，目标变更拒绝，复制由登记驱动执行。acp_turn_session.rs 42–53、providers/context_compaction.rs、D144–159 |
| O5 | A302–305、318–340 readCommands、commandsPending、refreshCommands、atRestCommands、setOption、canSetOptionWhileIdle、noteModelPick、captureMessageSteeringInputs、projectOptions、readOptions | R212–234、238–257。静态命令按记录 read/snapshot/settled/onChange，缺 snapshot 返回非 pending，订阅逐个退订。实时读写找活跃者，缺读取抛错，缺编译信息返回 codex-unavailable。acp_session_config.rs、acp_contract.rs、providers/model_discovery.rs |
| O6 | A181–195、306–317 readAccountUsage*、manageMcp*、mcpApps*、approveAutoReviewDenial*、answerPrompt | MCP 的 callTool/readResource 只用运行实例。R236 交互按有效回调认领、准备、提交再回复，可报 handedOff。acp_host.rs 454–469、acp_transport/readers.rs、capabilities/interaction_native.rs、acp_mcp_bridge/ |
| O7 | A341–350、353–379 generateText、catchUpGoneRun*、proveGoneRunUsageLimit*、renameProviderSession、nameProviderConversation、stopProviderNaming、promptSuggestionInterestChanged、promptSuggestionReaderExpected*、prepareChatDelete | R113–134、259–265、275–276。独立文本需登记能力，命名可按静态记录，停止命名和兴趣变化广播，删除只找活跃者。observation.rs、providers/mod.rs 433–439、session_controller/history/、change_cleanup.rs |
| O8 | A380–395 closeSession、forceCloseSession、disposeSession、acknowledgeSessionRelease | R280–306、345–350。强制或销毁可回落同驱动普通关闭。获取中转释放，无路由普通关闭返回 false。D301–355、U291–324、connection_shutdown.rs 12–19、213–315 |
| O9 | Stop 50–94 stopBackgroundTasks、backgroundTaskStops、cancelTurn、supportsTurnInterrupt、interruptTurn、awaitStoppedRequestEnd、routePromptCancel、dismissPrompt | R148–162、203–210，Q138–157。无 interrupt 方法则不支持，缺活跃目标返回未取消。区分指定任务逐个确认、整轮取消、仅中断和问题 dismiss/stop。acp_host.rs 600–667、cursor_sdk/turn.rs 129–216、acp_permission.rs、acp_elicitation.rs |
| O10 | Stop 96–114 promptCacheClock、awaitsSchedule、relayOpenWork、keptLaunchOutgrown | R169–178 缺时钟和中继工作返回 null，定时任务默认 false，保留连接的工具更新可 pending。supervisor/idle_closes.rs、session_controller/idle_reclamation.rs |
| O11 | Permission 5–45 permissionModeRequiresAcquisition、applyPermissionMode、permissionPickedWhileStarting、runningPermissionMode、permissionModeRefusedByPolicy、permissionModePickRefused、settlePermissionTransition、settlesPermissionTransition、permissionReplacementUnverifiable | R56–60、66–88。活跃状态读写，缺 settle 默认 true，能否 settle 另看实现，未核实替换默认 false。permission.rs、acp_contract.rs 18–43、acp_session_config.rs、cursor_sdk/turn.rs 36–40 |
| O12 | Account 9–27 launchAccountKey、launchAuthRetired、launchAuthSwitched、reconcileAtRestHistory*、proveExternalHistoryAdvance*、forgetAtRestHistory*、readOwnTitle | R62–64、278 缺账户或标题返回 null，退休和切换默认 false。静态历史对账、外部推进证明与遗忘独立于运行路由。preparation.rs、U103–174、session_controller/history/local.rs、native_history.rs |

### 路由外形之外的输入、状态、失败与测试

| 组 | 源码事实 | 目标核对点 |
| --- | --- | --- |
| O13 | G、G+、C。登记按 agent 唯一，未知返回 null，重复或声明但缺必要方法则拒绝。校验非 portable fork 的 copy、compact、threadGoal、非 portable 且无 forkForRewind 时的 rewind + recover。记录固定 handleTransport 和目录变量或 OpenCode locator | execution_binding.rs、preparation.rs、providers/mod.rs、connection_capabilities.rs |
| O14 | C 的 rewind/portableRewind、fork(checkpoint/tip/portable)/portableFork、compact/compactInstructions/compactBesideBackgroundTasks、mcpServers、threadGoal、contextUsage、imagePrompts、steering、approvalEnforcement。G 另含 liveSteering、每次启动的指令、后台唤醒三态、受管程序/宿主程序/自有登录、静态选项键、模型回退/变体/记录/推理档 | providers/、connection_capabilities.rs、agent_input.rs、preparation.rs、acp_session_config.rs |
| O15 | A57–69、145–160，S、Q17–65。固定 identity、attemptId、fence、spawnToken、地点/目录/账户、选项、授权、事件与工作观察、取消、重启账户核实、重附着、阶段和 onSpawned。仅同时给 attemptId 和 launch 才建回执。先记进程再回调，以最终进程更新。返回进程、启动 link、代次和实际账户证明。启动上限及退出宽限明确区分超时和违约 | D174–299、preparation.rs 13–65、acp_host.rs 192–295、acp_process.rs 189–235、cursor_sdk/session.rs 172–273 |
| O16 | R352–381、Q10–64、X76–110。acquiring → live，找不到活跃 owner 抛错，能力可退回登记。获取失败仅当前路由且不再拥有时删除。X 先停旧子进程，未证实则报错。Q 写入 Map 本身没有排他检查 | D203–299、acp_turn_session.rs 277–351、sdk_contract/tests.rs 570–776 |
| O17 | Q 中的 open 合约、A86–143。打开核对 session/fence/generation/signal，带权限回调、首次降级、启动 MCP 和账户。返回是否新会话、原生 link、实际选项、目录、追加模式、权限回退或未确认。starting/ready，事件 options-reported 带前后选择、retiring 禁新输入、ended 区分意外/请求、失败、关闭来源、丢失结果、根与工作负载、观测时间、启动未答及重附着前结束 | acp_transport.rs 426–554、acp_session_config.rs、acp_process.rs、cursor_sdk/session.rs、cursor_sdk/turn.rs |
| O18 | I、X111–190、acp-dispatch-rejection 12–61。session/clientMessage/liveTurn、正文和前缀、选项、请求时间、fence、signal、准备和快照、写前回调、准入和当前性。批次绑定、手选追加只在内存，异常保留。附件和选项等待后重查对象、关闭与目标 Turn。未达拒绝与已交传输分开 | D37–45、443–471、agent_input.rs、dispatch.rs、T、session_controller/turn_work.rs |
| O19 | I 结果 accepted 带 providerIdentity，命令可为 null。accepted/rejected 可带 answeredInTurn，accepted/admitted 可带 ranOptions。admitted 待确认，rejected 带原因，unknown 带原因且不自动再发。A71–82 命令另有输入、输出、运行项及可选指令和 idle。投递循环 108–174、253–339 等待后复核所有权、停止和工作 | acp_host.rs 547–629、724–954，cursor_sdk/turn.rs 77–140、cursor_sdk/receipts.rs、T391–465、Core 消费侧 |
| O20 | E。区分获取拒绝、历史过大、问题已失效/答案不可构造、启动前未产生进程（账户覆盖/切换/不支持、目录或配置失败、其他账户历史、程序缺失/无法运行、未安装、终端占用、准备失败），保留内层账户限制。清理失败组合原始错误，区分进程已退出、只证实根退出或 kill 已递交、未证实 | acp_turn_session.rs 277–315、acp_transport/diagnostics.rs、cursor_sdk/session.rs 56–101、259–270、acp_process.rs、connection_shutdown.rs |
| O21 | Stop 15–44、X195–225。pause / interrupt 分别有确认、不需、未证实。root / workload 各自可未证实，保留诊断、错误列表、实际 turnId、可能尚未打开与已无运行轮。X 拒绝不同活跃轮，提示取消和整会话停止有别 | dispatch.rs、acp_host.rs 600–667、cursor_sdk/turn.rs、session_controller/project_stop.rs |
| O22 | Q68–136、159–169，R293–350。releaseAcquisition 缺路由逐个尝试，与 closeSession 不同。无归属释放返回 false，回执区分 stopped/kill-delivered，重复调用复用或重抛。带回执按对象匹配再确认，未带时可直接删除。closeAll 合并并发调用，成功后保留 stopped 并永久拒绝获取，失败清除等待可重试。X325–363 另有延迟写和共享进程清理 | D301–355、U291–324、acp_host/lifecycle.rs、cursor_sdk/session.rs、connection_shutdown.rs、supervisor/idle_closes.rs |
| O23 | R.test 只验证普通与只读群组 rewind。V 按拒绝、无 socket、断开、裸拒绝、含混、同账户/换账户/重新认证、下一次启动和再拒绝检查启动与 dispatch 次数。测试不能外推所有提供方 | supervisor/driver/independent_driver.rs、cursor_sdk/bridge_tests/driver.rs、sdk_contract/tests.rs、acp_turn_session/acquisition_tests.rs、steering_history_live_tests.rs |

### 从 Sdable 反查

| 组 | 目标边界及独有事实 | 对照 |
| --- | --- | --- |
| S1 | D6–45 全部七方法 owns/release/history_mode/read/run/steering/steering_capability。D47–172 分别实现 ACP 与 SDK。D220–237 从测试、SDK、ACP 取已准备实例。U13–74 另汇集进程、活跃会话、两种运行宿主及闲置释放。U76–247 维护连接器、登录、探测、认证、状态 | O1、O2、O13、O15 |
| S2 | D174–355 用本地 session、adapter、弱 owner、使用计数、执行中、关闭中和释放失败。进入与 Drop、旧实例弱引用失效、同一轮并发、锁错误、关闭失败重试均能改变结果。preparation.rs 133–180 和 U382–464 可从映射移除或替换 Host。acp_host/draft_transport.rs 11–50、126–162 在业务获取前就可占有连接 | O1、O16、O22 |
| S3 | D356–403、native_history.rs 244–348、acp_history.rs 8–86。模式、分页、精确轮、全量、只续聊、不可用、忙碌、历史合并和原身份校验。Cursor 在 cursor_sdk.rs 249–255 只续聊。离线历史由 session_controller/history/local.rs 读取 | O7、O12 仅相关，R 无三项通用历史入口 |
| S4 | D428–472、observation.rs、session_controller/turn_work.rs 196–290。run 里打开和发送，透传身份/标题/路径、fork、权限/提问、根目录、模型/推理/服务档、图文和偏移、取消、工具、Rework 与三个回调。agent_input.rs 228–328 转发通知、结构化输出和补充。ACP 按新建/复用/load/resume 分流，Cursor 以 agentId 和 runId 分工，SDK 拒绝 Rework | O2、O4、O17–O21 |
| S5 | U466–481、D239–260、T12–307、468–542。声明、兼容、可投、观察序号、锁忙、内容不可用、无运行轮、原执行结束、注入、错误和位置。Codex postModelRequest、Claude claudeHooks、OpenCode 消息切换、Cursor cut。../commands/session/session_message_steering.rs 73–185 准备后执行、结算后释放边界 | O3、O18、O19 |
| S6 | U249–324、connection_shutdown.rs 11–123、213–315、session_controller/change_cleanup.rs、supervisor/idle_closes.rs。普通会话移除、单会话停机、组关、强关、变更清理、空闲关闭提交、应用退出不同。ACP 进程完成与会话关闭分开。Cursor Open/Opening/Releasing/RetryRelease/RetryBridge 及 release_all 路径不同 | O8–O10、O20–O22 |
| S7 | providers/mod.rs 37–110、180–232、288–333、406–439。五类定义，输出、ACP 名称/客户端能力、共享权限与模型映射、本地启动/Node/预热残留/认证/补充、协商与目标版本、闲置与访问诊断、元数据/工具投影、等待/推理默认、终态与关闭。继承 providers/model_discovery.rs 85–174 的发现、目录、参数、访问和草稿读数 | O5、O11–O15、O20 |
| S8 | providers/mod.rs 110–179、232–288、334–402。原生事实/观察、文本及帧回放、工具身份与审批展示、通知定位、问题、恢复、指令结果、位置可信度、追加、消息拦截、阶段/活动/推理、纠正和委托。观察接口按原生、轮次及重试区分控制与可见变化 | O4、O6、O9、O17–O21 |
| S9 | connection_capabilities.rs 6–65、243–417。支持/不支持/未知/失败，附来源和理由。19 项包括追加、恢复、关闭、图片、轮次、时长、三种历史、消息阶段、提问、MCP 身份、压缩、内部重试及等待、原生工具策略、受管委托、闲置关闭和模型发现 | O3、O5、O13、O14 |
| S10 | 基线 18 项覆盖 SDK 身份/流式/恢复/并发/错误/取消、换宿主后重新查找、受控 Cursor 和 Probe。Probe 在 dispatched 内取追加连接，断言调用序列与不支持分页，直接传 closed=true。另有 ACP 超时、撤销、复用、历史、反向请求、队列、闲置和实机用例，不能由这 18 项推出已执行 | O23 |


## 3　稳定差距表

P06 编号只增不复用。基线列记录静态或既有证据能支持的结论。**差距**指边界明确缺一项语义，**待证**指存在风险窗口但尚未证明产品误投，**已有**按本行行为可复用，**本地**和**域外**分别注明额外约束和不共享的需求。已有仍需回归。验收不能通过改小分母得到。

补充证据为同提交 reference-run/，见 manifest.json（还含 W delivery/structured-agent-session-input-admission.ts，blob `34057ab30c2c837434ee7b13f152f4aff66c1a76`）。run.cjs 第 50–83 行将驱动固定为替身，调用真实 G、R、Q 和部分 ACP 函数。summary.json 记 20 项、274 条事件，trace.jsonl SHA-256 为 `088631c7a5734612dbd0f732c263b060ae6dc1b504d04c468ab74ac620134a72`。以下 RR 指该离线记录。三个绑定依次获取后共存，未证明同时竞争同一键。四种结果由替身提供，只证明路由透传。实际客户端、旧会话恢复和最终投递不能从此推出。

| 编号 | 源 → 目标 | 基线事实与差异 |
| --- | --- | --- |
| P06-01 | O1、13 → S1、7 | 已有。未知或未准备入口拒绝，厂商和自定义 ACP、Cursor 保持各自接入。G 的重复登记/可选方法校验见 RR registry-*，Sdable 为静态定义及运行时准备，非同一种登记机制。 |
| P06-02 | O1、2、16 → S1、2 | 已有。D262–299 在进入驱动前占位，拒绝同键异主、并发轮及关闭中复用。已有 owner 升级成功时按 Arc 身份比对，非仅比名称。SDK 570、677 和 Probe 验到基本分派。 |
| P06-03 | O15–17 → S2、4 | 待证。D174–216、272–287 只记弱 Host，没有本次获取标识。旧 Host 消失可重建，单 Host 也可换 server。acp_host.rs 218–250 和进程图有额外保护。须查清旧操作在打开等待期间失效后会否继续写，不能仅凭字段不同判断出错。 |
| P06-04 | O1、2、16、20 → S2 | 已有部分。ACP 按新建连接、借用、新得句柄补偿，Cursor 打开失败撤桥并留重试。D212 按 owns(false) 清理。若获取失败且资源仍属本次，Q 保持 acquiring 且 R 拒绝 dispatch（RR startup-fails-with-owner）。D 没有区分仅留待清理和已可用，需验证残留不可执行业务，借用失败不冻结健康旧会话。 |
| P06-05 | O2、15、17 → S4 | 已有。acp_transport.rs 426–554 明确拒绝返回其他 ID 或不支持恢复，cursor_sdk/session.rs 182–256 核对 agentId 与 cwd。turn_work.rs 78–123 约束本地原生身份。打开与发送可在 run 内连续发生。 |
| P06-06 | O7、12 → S3 | 本地。原生模式、分页/精确轮、全量同走 D。Cursor ResumeOnly，Probe 缺分页。原生缺口与本地历史分开，R 无通用 readHistory。 |
| P06-07 | O3、13、14 → S5、9 | 差距。R360–369 优先活跃者，RR live-overrides-fallback-agent-and-unsupported。U466–481 在驱动未给结论时查 adapter 级初始化信息，T475、511 先查共享判断再取本会话连接。缺失、别的会话和当前连接的结论需分开验证。 |
| P06-08 | O18、19 → S4 | 已有。ACP 在 with_admission 内验证存活、配置和写前取消，Dispatch::write 区分 Stopped 与可能已写。Cursor exchange 检查未发证明和缺失响应，拒绝、断开和未知已有路径。RR acp-admission-* 验证准入则一次提交，换代不提交。 |
| P06-09 | O18、19 → S4、5 | 差距。D42–44 的 dispatched() 无参，ACP 刷新后调用，Cursor 收到 accepted + runId 后调用。后者另发带 runId 的快照。驱动共同边界的单次回调无法独立表达两种证据，失败还要结合 outcome_unknown、实际写出及终态判断。尚无依据认定 Core 已误结算。 |
| P06-10 | O3、18 → S5 | 差距。X166–188 在实际准入复核 liveTurnId。T130–219 的 ACP 句柄仅捕获 server 和 session，命令 84–103 在获取后异步准备。原轮结束、同一连接开始下一轮时，OpenCode 甚至在 deliver 才建 watch。事后降级未知不能阻止写错轮。Cursor 在 cursor_sdk.rs 383–394 已对 runId 复核。 |
| P06-11 | O3、18、19 → S5 | 已有。四条追加路径按各自回执和消费位置判断。Cursor 缺位置仅 lookupOnly，原轮结束、不支持内容、未确认与成功分开，T409–464 在原轮结束后降为未确认。 |
| P06-12 | O9、21 → S4 | 已有。取消由原请求通道进入实际驱动。ACP 发请求与会话取消，Cursor 带 runId，超时/写失败保留未知。X195–213 也区分取消发起与最终结束。 |
| P06-13 | O6、9、11、20 → S4、8 | 已有。权限和问题回应沿原会话处理器、请求和轮次，acp_transport/readers.rs 32–128 还隔离反向通知、重复 ID 和取消。SDK 不因此获得同种能力。 |
| P06-14 | O1、8、22 → S2、6 | 差距。R298–304 无路由关闭返回 false，Q101–105 只有获取清理才遍历。D311–340 弱 owner 消失或未发现资源均返回 Ok，缺绑定仅遍历 ACP，未涵盖已登记的其他驱动。无法用返回值区分空清理和确有关闭。草稿等未绑定资源确实存在。 |
| P06-15 | O8、20、22 → S6、9 | 差距。acp_transport.rs 556–559 缺协商时跳过 close 却返回 Ok，acp_host/lifecycle.rs 35–64 可继而删记录。76–102 清理已关闭索引会跳过未结清实例并返回 Ok。D348 即删除绑定。Cursor 普通释放已核对响应与桥。 |
| P06-16 | O8、22 → S2、6 | 待证。RR *-close-proof-ack 只认原回执对象，重复关闭不再调驱动。D301–355 以 session 和 closed 布尔值发起释放，旧完成通知能否碰到同键新实例须跨调用者查证。现有进程及闲置路径有 instance 检查，不能据 D 单独推断已误关。 |
| P06-17 | O8、20、21、22 → S2、6 | 已有部分。D308、350 释放中或失败阻止新工作，可重试原 owner。Cursor 区分 RetryRelease/RetryBridge。RR close-false-keeps-owner-kill-retains-evidence 的 false 后仍可投递，kill 后拒绝。Sdable 另要求未结清不切主，根进程退出不代表整组结束。 |
| P06-18 | O2、8、10、22 → S1、6 | 交界待证。RR close-all-during-acquire 阻止迟到复活。Sdable 有应用退出栅栏和恢复准入，connection_shutdown.rs 78–107 分管监听器、SDK。cursor_sdk.rs 216–247 的 release_all 丢弃单项结果，不能拿来证明某次会话关闭成功。 |
| P06-19 | O5、11、13、14、17 → S7、9 | 本地。能力有来源及四态，实际配置、权限按原会话核实。R 的缺省值与 Sdable 状态并非逐字段同义。 |
| P06-20 | O6、14、17–20 → S4、7、8 | 本地。补充、授权范围、结构化输出、工具、委托、Workspace 与 Observer 的原生事实依赖原连接和输入标识。错误保留主因及补偿。 |
| P06-21 | O4、5、6、7、12、14 → S3、7、8 | 域外。远端位置、账户/额度、MCP 面板与 App、自动审批复议、回退/复制、压缩命令、目标、静态命令、独立文本、标题/建议、删除准备、外部日志追平和群组规则均有独立产品语义。 |
| P06-22 | O3、9–11、15–17、19、21、22 → S2、6、9 | 域外。保留进程重附着、中继、后台任务控制、定时/缓存、自动更换 CLI 或账户、启动时间常数、即时权限切换、日志持有及批量投递策略属相邻职责。 |
| P06-23 | O23 → S10 | 证据差距。现有 18 项没有同一套操作在三种驱动共存时的逐项记录，也未验证持有旧句柄后换轮、未协商关闭及迟到释放。RR 不能填补目标证据。 |
| P06-24 | O23 → S10 | 证据差距。基线无本次真实厂商验收、原生 ID 和关闭证明。受控进程和 SDK 合约替身不能证明真实 Cursor 已认证和收发。 |


### 第 3 阶段后复核，实施前增补

上表保留。以下两项分别澄清 S1、S3 的证据，并不改变原有历史和扩展性目标。

| 编号 | 反查结果 | 判定 |
| --- | --- | --- |
| P06-25 | O1、13、23 → S1、10。U14–15、D221–226 为 cfg(test) 的优先返回，Probe 直接赋值。另一个 sdk-contract 在 ../agents/catalog/integration.rs 146–162、285 登记，sdk_contract/tests.rs 39–59 走 prepare，但仍属于 SdkHost。RR 三个替身都经 Registry | 证据差距。已有 Probe 可证明上层委托，无法证明独立驱动经同一登记与获取逻辑，也无法覆盖 D318 的无绑定清理。原目标是第三测试驱动，无需让用户安装第三套正式通道。 |
| P06-26 | O7、12 → S3。../commands/session/session_history_read/mod.rs 80–115、146–188、233–258 接收 session_id，通过 ../commands/projections_and_capture.rs 294–309 读存储的 adapter。session_controller/history/exact_turn.rs 14–75 也读持久会话。history/access.rs 28–124 另收 adapter，分页复核 ID 与目录，全量从存储取 ID 并核目录，模式只取权限。冷启动时 D275 可首次建绑定 | 调用者已有保护，未证实界面误投。内部边界未排除独立参数冲突。须证明首次确定模式和后续读取同属原记录，不能用两个驱动恰好返回相同的原生 ID 作证明。 |

## 4　实施前裁决

逐项取舍及偏差见[本次设计](../../../openspec/changes/align-provider-driver-routing/design.md)。[执行与验收](../../../openspec/changes/align-provider-driver-routing/tasks.md)按上述编号记录。若新增证据推翻判定，另记原编号、反例、修订理由和受影响的复验项，保留原表及失败记录。实现者不可因测试未过、环境不足或接口已有别名改写验收条件。
