# 协议与适配再核对

本次冻结 F1 以 b65e8c16b98259f6481489435f37a20cab18ebc2 加现场输入为起点。下文 Host 路径相对 apps/desktop/host/src/agent_runtime。起点、冻结与本机结果位于 .test-results/parity-protocol/。start/tracked.patch 的 SHA-256 前 12 位为 742b83c96057，start/extra.tar 为 b1d600006111，start/domain.tar 为 cd35b8d93841。06 的驱动改造、测试及交接均属起点。

## 清点和冻结

按[域任务书](../../../docs/plans/agent-contexts/protocol.md)及[当前条款](../../specs/agent-collaboration/provider-protocol/spec.md)保留以下必验条件。无历史范围审查者先独立按源码清点 05 四组、06 六组、07 三组，再比对下表。06 将注册和三路统一调用分别落在 A、E，原操作与回执合入 B。审查确认覆盖并独立核实 G1。同制品首次冻结依据当前规格，显式更换制品后重建。旧提案不覆盖现行条款。

| 编号 | 判据、触发和起点证据 | 裁决 |
| --- | --- | --- |
| 05A | [本 Change 的版本约束](specs/agent-collaboration/provider-protocol/spec.md)与现行条款 369–373 一致。v1 建会话、流、取消、load/resume 保原身份、顺序和终止原因。错误或缺失版本须明确失败、报告对端情况和本机支持版本、零业务。crates/agent-transport/src/acp.rs 的 verify_version 和 cancel_prompt、acp_transport/lifecycle.rs 的初始化、acp_transport.rs 的恢复 | G1，其余沿用 |
| 05B | isolate-rust-agent-rpc 的逐行写错原样返回和方向约束。rpc.rs 的 write_rpc、json_rpc_envelope，lib.rs 的 Routes 与 acp_transport/readers.rs 按连接关联，同号反向请求、旧回复和断连不影响新端，原等待均结束 | 沿用 |
| 05C | 本 Change 的字符串请求。readers.rs 转交原生会话，acp_host 和 Bridge NotificationHooks 保留编号与参数。超时、取消、迟到不完成新请求，16 只核交接 | 沿用 |
| 05D | 复用 [SDK 输入](sdk-replay.md)及[选择门槛](sdk-evidence.md)。独立试编 5.10.0、同组对照，核实鉴权、恢复身份、扩展和刷新错误。单条标准路径能撤旧才切换 | 既有阻断成立时否决，独立于 06/07 |
| 06A | Orca 9cd269192b8e1b326e2f6ddffd0958e509ffcf59 的 src/main/native-chat/agent-session-wire/providers/ 下 structured-agent-session-acquisition-route.ts 的 acquireSessionRoute 和 releaseSessionRoute。supervisor/registry.rs 的 publish、driver.rs 的 acquire_for 与 Acquisition::drop 保持唯一持有者、原工作区及原生身份，失败交还和退役后禁止新业务 | 沿用，08/10 提供绑定 |
| 06B | 同提交 adapter-router 的 owner、open、dispatch 及 dispatch-outcome 的 AgentSessionDispatchOutcome。driver.rs 的 run_turn_bound、steering_binding，supervisor/admission.rs、dispatch.rs 与各 Provider 负责打开、恢复、发送、权限交互、追加、停止。首写前失效不投递，区分未写、传输、接收、拒绝和未知，保留消费位置，禁止重发 | 沿用，队列结算归 12 |
| 06C | align-provider-driver-routing 的冷读约束优先。session_controller/history、driver.rs 的 history_read_mode_bound、read_native_history_page 和 read_full_history 按原绑定读取冷热历史、指定轮和分页，缺能力不能伪造空成功 | 沿用 |
| 06D | 同提交 adapter-router 的 stopSession、acknowledgeSessionRelease。driver.rs 的 release 路径及 cursor_sdk/session.rs、acp_process/protocol.rs 区分无目标、不可用、未确认、已释放，旧确认不释放新实例 | 沿用本地唯一持有者约束 |
| 06E | 本 Change 的不同驱动场景。providers、sdk_host、SessionDriver 与 independent_driver 同入口，Codex、Claude 连接器、OpenCode、自定义 ACP、Cursor SDK 保留。ACP、Cursor、第三驱动打开、发送、历史、追加、关闭只命中所选，缺能力明确，上层不加通道判断 | 沿用[原差异及删除清单](../align-provider-driver-routing/verification.md) |
| 07A | 当前规格及本 Change 的切换条款。connection_capabilities.rs 的 negotiate、for_connection、observe、transport_failed 与 acp_process/capabilities.rs 的 commit_connector_artifact 区分目录、冻结材料、当前协商和四态，旧能力不能替代新连接，换模型重算图片资格 | 沿用 |
| 07B | acp_session_config.rs 的 sent、closed、response、notification、configure_session_inner、verify_prompt 和 acp_transport.rs 的 write_cancellable。模型、推理、速度及权限按当前会话确认，拒绝、无法读回与迟到不确认、不派发，保留输入 | 沿用 |
| 07C | 当前 provider-codex、provider-claude、provider-opencode、provider-cursor 的目录和参数条款。providers/model_discovery.rs 与现有 Cursor 桥 resolveModelSelection 保留原生值和已声明维度，未核实不报生效 | 沿用，不推断云端模型 |

## 施工决定

T1 对应 G1，限写 acp_transport/lifecycle.rs 的缺失版本诊断及本 Change 记录。对端 initialize 未返回版本时，acp.rs:22–26 返回 Missing，lifecycle.rs:340–350 将整个 result 插入错误，未报告本机支持版本。diagnostics.rs:24–69 的 request_failure 只补请求上下文。protocol_tests.rs:112–188 已有可达场景。用户无法从该失败判断需要何版本。错误版本已有双方信息。沿用原来失败关闭及错误归属，缺失时报告缺失及 Host 支持值，无需输出整个握手。未更改协议、路由、存储或设置。

F1 范围复核完成，无前置阻断，执行者依据原始源码放行 T1。时间和指纹见 freeze.txt。其余项只运行已有回放、相关 Rust 回归和常规检查。双审同一候选后，在隔离应用 Settings 一条主线核对三家入口、模型、默认与 Discuss、重启原会话、追加、停止与关闭。Cursor 单列，若未认证只验阻断，真实对话留未验证。以受控执行判定故障及第三驱动，历史实测不计本轮，不增加专项验证。

## 复核结果

2026-12-30，macOS 本机，隔离 test 构建，desktop-automation，离线依赖，Rust 两个编译任务且关闭增量及调试信息。候选差异 3279ad200b53，Rust 文件由 97cd93c19a02 变为 edd3411bc698。产物 a87cfce8e7dc，测试程序 ed1695b1f545。原始记录见前述本机目录。最终追加本节和任务状态，产品与候选相同。

### 受控执行与源码

- 05A–C。按 sdk-replay.md 使用原有独立调用方及原锁文件 379013b8372a，离线执行 cargo test、cargo run 和 node hooks.mjs。replay.log 中 rpc 2 项、transport 5 项通过。两端顺序均为建 s、首段、正常结束、两次反向查询、私有更新、取消、历史、恢复。同号反向、旧端断连后新端可用，各端两名等待者都结束。版本 2 和缺版本两端均无业务调用。三份通知答复一致，仅活动请求收到结果。当前客户端复用本地 ID 的隔离由 late_reply_and_disconnect_cannot_complete_a_reused_id_on_another_connection 确认。SDK 自动生成 UUID，未强制其跨连接复用本地编号。
- 05D。候选 agent-client-protocol 5.10.0，Apache-2.0，关闭默认特性、无额外特性。完整依赖和复试场景沿用 [SDK 对照](sdk-evidence.md)。本次当前端直接返回 BrokenPipe，候选两种通知均先 Ok 再由连接报告 -32603。类型化结果丢失终端登录和 load/resume 返回的异主身份，拒绝私有状态，原始接口只能解决部分差异。否决切换。等单一通道能向原调用交付刷新错误并保留上述信息再复试。05 删除零条，保留编解码、跟踪及通用传输。
- 05A、06、07。binding.log 为 30 通过、0 忽略，自定义 ACP 子进程、重试及关闭确认。Host 第二批排队后重复编译同一目标，停止该次重复编译，host.log 保留中止记录。使用第一批刚生成的同一测试程序，从 apps/desktop/host 按原筛选运行，host-direct.log 为 407 通过、10 忽略、2449 过滤。only_the_negotiated_protocol_version_may_proceed 命中两种失败，缺版本时输出支持版本由源码核实。turn_supplement_tests、timeout_tests 和 interaction_cancellation 确认原查询、取消及断连。未新增或扩写用例。
- 06A–E。coexistence::three_simultaneous_runs_steer_cancel_read_release_and_resume_only_their_own_sessions 及 independent_driver、sdk_contract、connection_shutdown_tests 实际命中。受控 ACP 拒绝未协商追加，Cursor 进程替身返回原 run、位置并保留只续聊边界，第三驱动经同一登记和调用入口。起点已有的上层历史模式、分页、全读、执行的独立选路已由同一获取替代，追加与释放沿持有者。此次无新增删除、无产品 TypeScript 或依赖改动。
- 07A–C。connection_capabilities::tests、late_handshake_cannot_write_prompt_image_after_commit、same_artifact_reconnect_uses_current_image_restore_and_close_capabilities、acp_session_config::tests 及 model_switch_tests 全部命中，覆盖四态、重连、模型往返、写前变化、拒绝、部分结果、无法读回及原身份重试。未使用上次目录或握手充当本轮配置回执。
- 常规检查。隔离副本复用本机依赖，pnpm typecheck、OpenSpec 严格校验、改动 Rust 文件 rustfmt --check 和差异空白检查通过。build.log 和 binding.log 有 macOS 链接器异常展开表大小警告。10 条忽略涉及凭据、上游历史、录制帧及专用数据库，不算通过。旧版六域和 06 实测仅用于选场景和复用驱动。

### 一轮独立双审

两位未参与实施的无历史审查者分别核对 F1 eb706b0eb2be、candidate.diff 3279ad200b53 和产品文件 edd3411bc698，均在本轮真实验收前通过，无阻断，未触发返工。

- 范围审查者核对 05A–D、06A–E、07A–C、起点清单、参考、完整差异、ui-config.diff 与原始日志。既有路由及测试归起点，T1 无遗漏、越界或新增专项验证。
- 正确性审查者核对原始分支、错误归属、握手早退、SDK 差异、Orca 获取与释放、三驱动绑定与写前核实。确认 T1 从协议常量报告支持版本，保持失败关闭。两人均区分受控结果和实机，均未给新增提示赋予未运行的断言。

### 一条真实 Settings 主线

独立应用 com.sdable.desktop.protocoleda1，前端 127.0.0.1 端口 18763，WebDriver 使用动态端口。空白 Git 项目 P06RepairVerification。使用原有 parity06-repair-ui 驱动，路径、端口、标记和去除空提交的差异见 ui-config.diff。仅使用本机已有身份、合成提示和请求批准。下列行号指 work/.test-results/ui/observations.jsonl，标记共同前缀 SDABLE_P06EDA1。身份仅记末八位。

| 入口和选择 | 实际行为 | 证据 |
| --- | --- | --- |
| 默认 Codex CLI 0.155.0，受管 ACP 2.6.0，gpt-6-luna / low | C9Z2 首发，Discuss 单独覆盖后 C9R3 沿用 7e9aeba7，停止 STOPCZ，重启 CRJ4 仍为原身份 | 32–70、81–89、132–143、243–245 |
| Discuss Claude Code 2.1.329，受管 ACP 0.106.0，haiku / default | 新会话 HA8M，STEERH2 与 PLUSH2 同轮 80144998，追加边界冷读保留。停止 STOPHH。独立配置切至未配置认证时发送禁用且无回退，恢复原账户后原草稿 FIXHA 一次发送。重启 HERE2 仍为 7b103189 | 89–123、176–213、219–232 |
| 显式 OpenCode 2.2.5，原生 ACP，opencode-go/subq-savant-1.5 / low | 预检发现默认 Kimi，未点击发送。明确选定模型后 OP3A 收到回复，停止 STOPOP。重启目录发现失败，草稿不可发送，Settings 重试后从 0 恢复到 164 个模型，OPQ7 一次发送，原会话 LNSD2ypm | 145–169、248–273 |
| Cursor 官方 SDK 1.5.6 | 检测到未认证，阻断，无提交。未代登录，真实会话未验证 | 16、32、273 |

首次启动没有找到三家 CLI，仅为该进程补 PATH 后重启。首条 Codex 发送后页面回到项目列表，Host 已有唯一回复，重开后确认界面可见，未重复提交。Claude 的显示名称含其他模型别名，不推断云端实际模型。OpenCode 以会话绑定核对原生身份，未补造逐轮回执。三家实际 CLI 路径见 processes.jsonl 第 23–24 行。第 213、219–220 行对照，断连暂停时本地仍为 10 输入、9 轮，历史已加载，未见自动续派。第 273 行为 13 输入、12 轮，9 完成、3 中断。仅 Claude 此次支持追加。无真实厂商原始帧或计费次数证明。

**首次关闭失败，重试完成。** 第 276–277 行 Claude c4dee2af 的实例 89082:18 在 resourceVerification 返回 90806，状态未确认，保留原持有者，符合 06D 的失败归属。第 279 行界面重试后 Inactive、closed、completed，仍保留原诊断，leaseAbsent 为 false。第 280 行应用退出码 0，processes.jsonl 第 27 行未见残留子进程。前端服务按 PID 和端口核实后终止，进程退出码 143，vite.json 未更新退出标志。首次资源收束交接 08，不能据最终退出推断首次成功或全部内部租约已解除。

**裁决。** T1 已完成。05 保留当前客户端，06 受控三驱动和 07 能力及模型回归通过。实机首次关项目和首次冷启 OpenCode 目录发现失败均保留，恢复后完成主线。Cursor 真实会话、候选本地 UUID 强制复用及忽略用例仍未验证，不宣称全域无条件通过。三上下文，一条真实验收主线，零返工批次，产品 Rust +2 / −2，永久测试增量零，用量未知。
