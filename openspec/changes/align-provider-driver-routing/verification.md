# 06 Provider 驱动验收记录

[本次任务](tasks.md) · [冻结审计](../../../docs/plans/agent-contexts/provider-driver-parity.md) · [逐项裁决](design.md) · [过程评价](evaluation.md)

本页把已有行为、新修复、受控对照和真实厂商验证分开。文中简写的 .log 在本机 `.test-results/parity06/`。用例按 Rust 名称可复跑。行号只定位该次原始记录。不同批次大量重叠，不能累加成用例总数。

**最终判定见[双审退回后的最终记录](#双审退回后的最终记录)。** 受控目标通过，真实验收仍有未确认和未验证项。

## 受控对照

参考版本 9cd26919。真实运行 [Orca Registry](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/providers/structured-agent-registry.ts#L31-L74)、[Router](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/providers/structured-agent-session-adapter-router.ts#L39-L54)、[获取路由](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/native-chat/agent-session-wire/providers/structured-agent-session-acquisition-route.ts#L17-L169) 和提取的 [ACP 准入](https://github.com/stablyai/orca/blob/9cd269192b8e1b326e2f6ddffd0958e509ffcf59/src/main/acp/turns/acp-dispatch-rejection.ts#L29-L61)。离线执行两次，20 个场景、274 条事件一致。受控适配器提供进程、身份和投递结果。参见 reference-run/manifest.json、trace.jsonl、summary.json。没有运行完整 Orca 客户端、厂商后端或业务日志。两边用共同的行为断言比对，未做全协议字节回放。

| 参考运行 | Sdable 对照 | 判定依据 |
| --- | --- | --- |
| registry-*，未登记、重复、声明但无实现 | conflicting_registration_cannot_shadow_a_prepared_driver，SDK 重复准备、原生能力协商 | 对齐未登记和冲突拒绝。Rust 静态方法与能力收窄沿用既有机制。Orca 专属四类可选操作见 21。 |
| three-concurrent-bindings 及三个 open-send-liveTurn-cancel | 下表同场操作及异主历史拒绝 | 参考方依次获取后共存，Sdable 同时保持三轮。取消沿原请求，无二次挑选。 |
| live-overrides-fallback-agent-and-unsupported | other_connection_cannot_hide_live_steering 及 steering::negotiation | 目录不决定已有会话的实际可投性，未协商不能发。 |
| 两种 startup-fails、close-all-during-acquire | acquisition_tests、bridge_recovery_tests、no_second_open_or_delivery_across_exit_during_identity_checkpoint | 保留原清理责任。Sdable 可取消退出，但原请求不能随之复活。 |
| 三个 close-proof-ack 及 close-false-keeps-owner-kill-retains-evidence | connection_shutdown_tests、prior_group_completion、stale_group_and_force、a_late_worker | 无目标不证明关闭。Sdable 不广播关闭，不重发已成功的 SDK release。进程组和桥收尾另验，未确认时禁止新业务。 |
| acp-admission-commit、acp-admission-reacquire | resumed_admission_rejects_prepared_input_but_accepts_a_fresh_acquisition、receipts::original_input_retains_only_proven_delivery_and_native_identity_after_settlement | 写前失效零业务写入。通过准入不代表厂商已接收。 |

### 原目标的 15 格

执行 [三驱动同场测试](../../../apps/desktop/host/src/agent_runtime/supervisor/driver/independent_driver/route_tests/coexistence.rs)。三个驱动在同一个 Supervisor 内，两个真实子进程作为协议对端，第三个为 Rust 测试驱动。matrix.log 440–465 含原始调用序列。表内只说明受控结果，缺失能力正确拒绝也符合原要求。

| 操作 | ACP | Cursor SDK | 独立 Rust 驱动 |
| --- | --- | --- | --- |
| 打开 | 第一次 new 得 acp-agent，重开换进程 load 同 ID | agent 得 cursor-agent，重开携带原 agentId | local-session 两次打开，返回 remote-session |
| 发送 | hold-acp 和 again-acp 各一次 | hold-cursor 和 again-cursor 各一次，取消指定 cursor-run | hold-probe 和重开输入各一次，取消指定 remote-turn |
| 历史 | 分页不支持，全量 load。另有分页及精确轮受控用例 | 分页与全量均只续聊，无伪造回放 | 页请求与完整请求各一次，页不支持，完整读取可回放 |
| 追加 | 同场未协商，无原生写入。另跑支持时的厂商路径及失效竞争 | 一次 follow-up，claim 与 run 相符，seq 2、offset-2 | 一次 follow-up，无原生位置，不造位置 |
| 关闭 | 取消请求和会话，两个进程各一次 close | cancel 仅原 run，两次打开各一次 release | 两次生命周期各一次 close，重复清理无额外调用 |

### 逐编号核对

| P06 | 起点到本次的变化及验收证据 |
| --- | --- |
| 01 | 保留静态定义，发布时拒绝不同实例冲突及无效选择。同一配置可复用。red.log 的重复登记被接受，registry.log 改后拒绝。 |
| 02 | 保留本地键、原持有者、使用计数、并发轮互斥。三驱动同时运行，交叉历史读取被拒。 |
| 03 | 增加本次发布与轮次凭据。red.log 旧输入在退出恢复或同名 Cursor 换代后仍写出。acquisition2.log 同输入无发送，新获取仍能使用。 |
| 04 | 失败后只补偿新增部分。acquisition2.log 复现借用补偿未完成又新开。compensation.log 拒绝未结清重开。delivery.log 暴露过严拦截合法重试，matrix.log 的 incomplete_acquisition_compensation_keeps_the_exact_owner_and_bridge_until_retry 恢复通过。 |
| 05 | 保留工作区与原生 ID。cold_restore_rejects_absent_capability_or_changed_identity_before_sending 证明无恢复或返回异主时零发送。 |
| 06 | 保留模式、页、精确轮和全量的不同能力。red.log 冷精确轮在尚未请求时失败。acquisition2.log 冷读从持久身份开始，精确轮结果不取代完整历史。 |
| 07 | 原先另一个连接的负向能力会遮蔽本轮。other_connection_cannot_hide_live_steering 对照实际候选及可投投影，目录保留独立。 |
| 08 | 保留写出前停止及断开分类。补写锁内的原准入复核。stop_before_write_leaves_no_prompt_or_cancel_on_the_wire、replacing_cursor_at_identity_checkpoint、resumed_admission。 |
| 09 | 沿用原阶段与快照组合。registry-extra.log 四个冷读结果中，ACP 写后拒绝与断开均为 Dispatched，无 run，分别为明确错误和未知。Cursor 接收前断开为 Dispatching，无 run，接收后断开为 Dispatched，仍有 accepted-1，执行未知。每个输入一次调用、一轮，无重发。 |
| 10 | red.log 在切轮、换 Host、停止、关闭后仍各写一次追加。delivery.log 同场全部零次。另测等待写锁、Guard 先退出及 Cursor 输入准备期间换代。 |
| 11 | 保留真实消费位置和无位置路径。上一轮 NoRunningTurn 迟到不得释放下一轮观察，acquisition2.log 失败，delivery.log 通过。 |
| 12 | red-extra.log 复现 Cursor 取消已请求却正常结束时仍报告中断。原生驱动改以对应 run 终态判断，保留部分输出。业务层本地停止优先策略未改。 |
| 13 | 反向权限、问题、字符串 ID 通知仍走原处理器。同请求号双连接取消隔离由 same_request_id_in_two_sessions_on_separate_transports_only_replies_once_each 验证。 |
| 14 | 从仅查 ACP 改为共同查找。缺失、原持有者、冲突与查询错误分开。unbound_non_acp_owner_releases_once、unbound_release_distinguishes_conflict_lookup_failure_and_absence。 |
| 15 | 原先跳过未协商关闭仍删记录，未结清也能回收。connection_shutdown_tests 核对零次协议尝试、未退出保留、独立证明退出后才收尾。 |
| 16 | 旧组完成、强制观察和下次准备并存。delivery.log、preflight-red.log 复现。gate.log 同毫秒两个空结果仍只接受本次准备凭据。业务命令原本会重新准备，未证明界面能重放旧值。 |
| 17 | 拒绝或畸形回执保留原清理权。Cursor 桥收尾失败不重复 SDK release。release.log 的草稿重试失败，matrix.log 保留原 reservation 后重试通过。 |
| 18 | 已进入传输只结算原请求。退出后恢复准入须新获取。退休时若已完成空闲释放不再锁住旧记录。断开的 Cursor 可以准备其他会话，旧输入不重发。preflight-red.log 三条复现，gate.log 对照。 |
| 19 | 保留模型、权限与配置确认。model_switch_tests 在配置不符、拒绝或写前变化时无业务发送。 |
| 20 | 保留通知、工具、补充、图片、错误补偿与回放。见 turn_supplement_tests、notifications、session_workspace、ACP Vitest。 |
| 21 | 参照设计排除 Orca 产品语义。没有把缺少群组、标题、账户用量等记成缺陷。 |
| 22 | 保留相邻域的进程治理、队列与交互职责。运行时交界增加原实例核对，未引入第二份队列或持久化结构。 |
| 23 | 起点的 18 条只有分散证据。新增同场调用记录、身份和次数断言及失效反例。 |
| 24 | 见独立实机记录。受控结果不能替代。 |
| 25 | 取消测试优先分支，三驱动由同一 Registry 发布。ACP 和 SDK 的类型视图仍服务于专用初始化及资源管理。第三驱动只在测试构造，不新增产品入口。 |
| 26 | 原命令已有持久会话保护。red.log 直接调用控制器可将冷读模式、分页、全量导向同原生 ID 的错误 adapter。改后调用前拒绝，正确入口沿存储身份执行。 |


## 证据边界及首轮复核

- **1.2 和 5.1**　起点的全套对照存在后补，顺序单列在[过程评价](evaluation.md)。旧版事后诊断见 replay/diagnostic/README.md。终点 supplement.log 进一步断言当前连接明确 Unsupported、原因与拒绝相符且追加调用为零。
- **3.1**　受控对端记录真实管道。测试经 begin_turn_work 运行，按返回的 outcome_unknown 选择结算并从 SQLite 重新读取。队列恢复与拒绝再次认领另由 after-wide.log 的 696、827、1103 行和 core.log 的 171、179、206、274、307 行验证。未在一条用例里串起桌面调度、厂商断连、进程崩溃及再次调度后的同一条管道计数。
- **3.2**　supplement.log 17、20 行分别放行迟到的支持与不支持探测。活跃连接的可投状态保持 false 和 true，对应 0 次和 1 次实际追加。两个探测进程均没有业务写入。
- **4.3**　preflight-red.log 的四个反例先失败，gate.log 逐项修复后均通过。该批次另有工作区测试失败，见下表。
- **6.2 自定义 ACP**　custom_agent_connects_and_runs_a_turn_without_provider_dialects 用独立 Node 子进程断言保留空参数、空格、换行和环境变量。仅使用 initialize、session/new、session/prompt，不发送配置扩展。另一个短任务返回后才关闭，未接管原会话。普通会话的无关闭协商与独立退出证明由 connection_shutdown_tests 另证。

| 日志 | 通过 | 失败 | 忽略 | 过滤 |
| --- | ---: | ---: | ---: | ---: |
| source-baseline | 124 | 0 | 1 | 2682 |
| before-wide | 991 | 0 | 65 | 1751 |
| frozen 主组 | 454 | 0 | 12 | 2383 |
| supplement | 12 | 0 | 0 | 2838 |
| after-wide（额外含工作区与验收关闭） | 1060 | 1 | 65 | 1723 |
| workspace-serial | 28 | 0 | 0 | 2821 |
| Core 消息、队列、停止和投递 | 309 | 0 | 0 | 944 |
| ACP sidecar Vitest，8 个文件 | 56 | 0 | 0 | 按目录选择 |

gate.log 与 after-wide.log 各有一个工作区用例在 fixture.rs:156 注册时报告 Busy。单项复跑通过，合并 28 项串行也通过。保留原失败，未据此判断并发根因。在首轮对照中，原 1,056 个名称均在，原通过项无丢失。各阶段先失败后通过的 28 个不同名称包括实施中引入的回归与同类变体，不能换算成 28 个旧缺陷。

### 真实验收第一轮

2026-12-30，macOS，Sdable 0.2.5。隔离标识与二进制见[退回记录](retest.md)，原始索引为 `.test-results/parity06-ui/report.md`。测试在本地 WebView 上执行，窗口从隐藏调整为离屏可见后检查消息节点。空项目、合成变更由原生命令准备。所有 UI 输入均选请求批准。冷读关闭 restoreAgentHistory 且无活动连接，设备仍联网。检查了各次标记、Host 回执及界面，未捕获外部服务端的计费记录。

| 驱动 | 实际选择及结果 | 未通过或未证明 |
| --- | --- | --- |
| Codex CLI 0.155.0、受管 ACP 2.6.0 | 默认 gpt-6-luna、low。P06C9Z2、P06C9R3 及冷恢复保持 20505149，重启后 Draft 另起 6bfd9d7f。停止中断，未协商追加。 | 另跑 real_codex_without_steering_replays_the_same_native_session_after_restart，首次原 15 秒关闭检查失败。仅加诊断，保持判据后复跑通过。原因未定位。 |
| Claude Code 2.1.329、受管 ACP 0.106.0 | 只覆盖 Discuss，haiku、default，本地显示 deepseek-v4.1-flash[1M]。原生 167577e4。e94f614a 追加到 9f2a4821，边界 [673,550]。停止中断，重启 P06HERE2 原生身份不变。 | P06FIXHA 失败。直连 real_safe_steering_survives_cold_host_replay 在文本模式起点和本版、工具模式本版均在第 215 行缺时长，未执行其后回复与冷读断言。临时代理改变入口，189 行能力检查失败，只见一个 result，排除该次诊断。 |
| OpenCode 2.2.5 | 原有 ACP，opencode-go/subq-savant-1.5、low，P06OP3A 收发，运行中停止，冷启动续聊仍为 CqhkOKCi。未协商追加。 | 认证选项显示 unchecked，实际有回复。三家共同关闭无法归因到某一家。 |
| Cursor SDK 1.5.6 | 刷新认证显示 missing、authenticationRequired，零 Cursor 会话和发送。 | 未登录，未验证实际 agentId、runId、追加、停止、恢复及释放。 |

首次实机共 4 会话，14 个输入，13 轮中 9 完成、3 中断、1 失败。冷启动时 10 轮、11 输入未增，后续三次显式续聊均恢复原生会话。一次应用退出和一次返回项目列表均出现 90806，重试成功，退出码 0。保留 leaseAbsent=false 的观察，不能推出所有内部责任已解除。已观察进程组无残留。

## 双审前的第二轮复核

`verified.sha256` 的文件清单指纹为 `2b3dcbfefb1a5cf6a1490a7d88d0b900dc7190a25b91c27ac73f4c2b1c453dcf`。清单按起点运行时副本比较，另含实机测试及三个命令文件，共 66 个 Rust 文件。测试专用路径或文件头标识的 21 个，其他 45 个也可含测试。此处不包含别的上下文的工程原则文档和基础设施规划。应用标识 `com.sdable.desktop.parity06repair1230`，隔离桌面二进制 SHA-256 为 `ff21ae057db880b8b04fe542cc5f4123163be372c910046cf1275e4f3e478e6d`。

### 5.1 与 5.2

1. duration-green.log 实际跑了 29 项，0 失败、0 忽略、2833 过滤，包括三驱动同场、8 个交接反例和时长投影。上述原 15 格仍适用。
2. 桌面端第二轮 validated-wide.log 与 before-wide.log 选取同一范围，用 3 个测试线程，起点使用 4 个。按名称比对，1,056 个原样本中 991 个通过、65 个忽略，状态逐项未变。新增 54 个通过、1 个需显式授权的实机用例默认忽略。合计 **1,045 通过、0 失败、66 忽略、1,751 过滤**。其中原 18 个逐名通过。忽略项的独立运行情况只按实测记录计算。
3. validated-workspace.log 另将验收关闭与工作区恢复串行复验，28 通过、0 失败、0 忽略、2834 过滤。
4. 同一轮按名称过滤，下面各组有重叠，顺序为通过 / 失败 / 忽略。

| 连通与操作 | 结果 | 历史、交互与保留能力 | 结果 |
| --- | ---: | --- | ---: |
| sdk_contract | 16 / 0 / 0 | native_history | 8 / 0 / 0 |
| cursor_sdk::bridge_tests | 24 / 0 / 1 | acp_history | 26 / 0 / 0 |
| supervisor | 27 / 0 / 0 | session_controller::history | 75 / 0 / 3 |
| acp_turn_session | 26 / 0 / 2 | turn_supplement_tests | 6 / 0 / 0 |
| connection_shutdown_tests | 15 / 0 / 0 | acp_host::timeout_tests | 12 / 0 / 0 |
| steering | 43 / 0 / 4 | acp_transport::readers | 21 / 0 / 0 |
| connection_capabilities | 13 / 0 / 0 | notifications | 12 / 0 / 0 |
| acp_session_config | 4 / 0 / 0 | session_workspace | 8 / 0 / 0 |

在应用构建上下文中以 `--locked --offline -p sdable-desktop --features desktop-automation --lib` 编译测试，原筛选参数如下。Core 和 sidecar 本轮没有源改动，使用上表的独立实跑记录。

```text
agent_runtime::
agents::intents::
agent_availability::
agent_connection_projection::
agent_preparation::
agent_authentication::key_tests::
agents::adapter_process::tests::cli_failure_redacts host_diagnostics::tests::local_records_redact agent_connectors::npm::tests::shared_directory_install agent_connectors::candidates::tests::exact_candidate_recheck agent_connection::connection_state_tests::
agent_intents::
durable_interaction_tests::
agents::turn_protocol::visible_content::tests::
agent_turn_execution::
agent_turn_settlement::
agent_turn_registration_tests::
commands::session::ideas session_workspace::
session_message_steering::
agent_provider_route::
session_history_projection::
session_history_read::
session_message_queue::
agent_turn_submission::
--test-threads=3
```

### 5.3 分工自查

- [Registry](../../../apps/desktop/host/src/agent_runtime/supervisor/registry.rs) 的 publish、select、retire 负责同一份登记。Hosts 只是类型视图。第三驱动的构造和测试夹具仍为测试专用，不需要在后续操作增加第三通道。旧的驱动优先命中路径已移除。
- [会话驱动](../../../apps/desktop/host/src/agent_runtime/supervisor/driver.rs) 用 acquire_for 保留原会话、实例、轮次和准入。普通调用经 run、read 和 history_mode。追加查活跃轮的 steering_binding。释放查原绑定，无绑定时对已登记驱动确认唯一归属。协议方法的实现仍可使用厂商类型。会话显式恢复核验原身份及工作区，失败补偿没有移给替换者。
- [应用关闭](../../../apps/desktop/host/src/agent_runtime/connection_shutdown.rs) 仍枚举 ACP 监听器和 SDK 资源，属于进程级职责。原 ACP、Cursor 与 Rust 测试接口没有要求统一构造器或产品插件安装。保留 Codex、Claude、OpenCode、自定义 ACP 和官方 Cursor SDK。无新增业务 TS、外部依赖、队列、存储格式或权限。
- validated-checks.log 中变更规格严格校验和依赖边界通过，改动文件的 git diff --check 通过。质量边界仍报告 cursor_sdk/turn/tests.rs 和 session_controller/first_message/tests.rs 未以测试条件属性开头，均与实施前完全一致。rustfmt 只报告 commands/change/acceptance/acceptance_closing/mod.rs，逐行对比与 HEAD 同样 167 行格式差异。没有全局改写这些旧文件。链接器另有 macOS 展开表过大的警告。

### 6.1 直连复验

- 切换到生产结算后，multi-settle.log 在实时显示 3503 毫秒、冷回放未知处失败。duration-red.log 在 NotSessionUpdate 的明确时长与撤回两条路径分别见到 None 和 Some(1234)，预期相反。Core 两次均已保存正确值。原有 ControlOnly 测试未覆盖此分支。
- [实时投影](../../../apps/desktop/host/src/agent_runtime/session_controller/history/stream.rs) 对已存在的消息应用原生变化，对尚无正文的原生通知不建空事件。validated-multi.log 实际观察两个不同 UUID 均有用时，同一请求的驱动结果、生产结算、实时历史及原生冷回放均未知，追加一次、回复正文及位置一致，关闭确认。父测试校验证据，子进程执行同一个场景，仅计一项。原单结果测试对这次多结果流量的要求没有得到证明，不改写旧失败。
- Codex 的 validated-codex.log 获得回复后首次关闭等待 15.005 秒，ResourceVerification 未确认，未到达该次冷读。用原来保留的起点二进制同场再跑，baseline-codex.log 也在 closing.remaining.is_empty() 失败。起点未采集阶段。单次复跑成功不足以判为稳定，也未证明与两次桌面退出问题同因。

### 修复版 Settings

实机标记前缀为 SDABLE_。复验使用另一份空配置及新项目，应用与已核对构建哈希一致。诊断目录 `.test-results/parity06-repair-ui/`，下述行号指 observations.jsonl。

| 操作 | 结果 |
| --- | --- |
| 默认与覆盖 | Codex 的 c2dcd435 / 224c7d28 首次输入 P06RC9Z2。仅覆盖 Discuss，重启后设置仍为修订 2。Draft 的 943964a7 / 337a1ca7 实际回复 P06RDC7Y。Discuss 的 af53cb81 / cd1f829d 由 Claude 回复 P06RHA8M。原 Codex 会话再发 P06RC9R3，保持原身份。 |
| 同轮追加 | Claude 首轮 2733 毫秒。下一轮 fbb83dbb 接收 84956632，位置 [131,1243]，用户输入一次。该轮无可归属的用时，冷读同样为空。是否多 UUID 仅在独立实测中确证。 |
| 停止 | Claude ad7da13b、Codex 9ed96f52、OpenCode ee136c3e 运行中停止，均 interrupted。OpenCode 本地 e1b7cacf，原生 kqGCFCZk，首轮 P06ROP3A 正常。 |
| 切回账户 | 进程 50669，217、229、245、248 行的四会话、原生 ID、队列与轮 ID 集合一致。230 行草稿在、发送禁用，244、246 行原草稿可发送。249 行点击一次。250–253 行仅 Claude 增加 a4dbb197，原生 cd1f829d 保持，P06RFIXHA 回复可见，2378 毫秒。整个过程没有重启。 |
| 冷恢复 | 第二次退出首次完成。259、260 行四会话均断连、暂停、本地可读，仍为 11 个输入 10 轮，追加边界未变。 |
| 逐个续聊 | P06RHERE2、P06RCRJ4、P06ROPQ7 回答均可见。分别为 0b0a42a8、a07557ad、c280b8b2，保持三条原生会话。OpenCode 身份来自会话，本地回执没有原生轮次 ID。共 14 个输入，13 轮中 10 完成、3 中断，另 1 个输入同轮追加。 |
| Cursor | 官方 SDK 1.5.6 检测成功，账户 missing，连接 disconnected，动作 authenticate。未授权登录或代填凭证。无 Cursor 会话，真实业务调用未验证。 |
| 关闭 | 回到项目列表时首试 Quiescing 失败。90806 的 remaining 仅一条，Claude af53cb81、实例尾号 26676:18、阶段 resourceVerification、状态 unconfirmed。一次重试后 Inactive / closed / completed，retirement=true。历史错误保留，leaseAbsent=false。不能用重试覆盖首次失败。 |

6.1 保留未通过，6.3 保留未验证。6.2 的 OpenCode 入口、人工停止与续聊已完成，当前未确认的会话属于 Claude。6.5 已在同一进程同一会话复验。上述真实结论来自 UI、Host 和本机连接记录，无法据此核算外部服务实际消费次数。

## 双审退回后的最终记录

[两份审查及复验](reviews.md)保留了各自的初审结论。对照上表，在 P06-04、17 两处准备路径补齐归属交接。未新增产品目标。其余编号沿用逐项记录，P06-24 只对下述实测负责。

- **5.1、5.2**　prep-red.log 保留两处实际失败。改后 prep-green.log 的 49 项通过。prep-wide.log 与起点同范围 **1048 通过、0 失败、66 忽略、1751 过滤**。原 1056 项状态未变，原 18 项均通过。随后仅加强迟到测试，prep-strong.log 三项通过。没有将多次复跑相加。Core、工作区串行和 ACP sidecar 沿用前轮记录。
- **5.3**　recheck.sha256 逐一核对 67 个 Rust 文件，含测试专用文件 22 个。strong-checks.log 仍有一份与 HEAD 相同的 167 行格式差异。前轮两份原有测试文件头检查未修。业务分工审查通过，项目检查未全绿。
- **6.5 增量复验**　使用二进制 `1a3705a99d4a35edf9c066c1173a0a3b5b813873e3c603a161b260b49657ee97`，复用第二轮隔离项目。以下为本机 `.test-results/parity06-incremental-ui/observations.jsonl`。22–30 行，首次草稿 P06INCF9H 在进入切换账户步骤前遭遇页面重载，重进项目后为空，未发送。navigation.jsonl 确认重载，原因未查明。保留该异常，不能据此判断切换账户造成丢稿或证明跨重载保存。
- **原进程重新取样**　33–68 行，进程 16181 同一会话新草稿 P06INCG4V，从账户切到缺凭据的 API Key 时发送禁用，按设置提示恢复后草稿、模型和请求批准选择保留。4 会话 14 输入 13 轮不变。69 行单击一次。70–85 行仅 Claude af53cb81 / cd1f829d 多一轮 74fc4cc2，回复可见，2598 毫秒。刷新后 15 输入 14 轮。88 行本次项目首次关闭完成。没有在 UI 人为制造握手拒绝或启动材料替换，这两条有受控进程证据。
- **6.4 汇总**　6.2 和 6.5 在已测范围通过。6.1 的 Codex 关闭未确认和第二轮 Claude 首关未确认仍保留，单独的增量关闭不能覆盖多会话场景。6.3 仍缺认证，诊断和零发送可查。未协商的追加按能力不适用。6.6 两项独立审查完成，参见 [过程评价](evaluation.md)。本次无法宣称冻结范围内全部通过。

### 退出时的独立异常

增量记录 89 行应用首次退出码为 0，processes.jsonl 的最后一条无子进程，vite.json 记录测试服务停止。项目关闭状态完成与关闭期间的读取失败同时存在。diagnostics-redacted.json 记录 13:56:58.645 在 [错误目录](../../../crates/sdable-core/src/error_catalog.rs#L21) 查询失败，随后 read_session_realtime_snapshot 报 90801，hostTaskPanicked，结果未确认。notices.jsonl 还出现 20107、20513。起点 5b16a3fe 与当前 [命令](../../../apps/desktop/host/src/commands/session/session_realtime.rs#L230) 均使用同名错误域，两版 [目录](../../../contracts/errors/catalog.json) 均缺此键。未取得起点同样时序的运行记录，不能据此断定触发原因或把它算作新增驱动缺陷。快照异常留在命令错误处理范围，未改动该目录。
