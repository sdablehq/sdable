# Verification

状态：Running Change 的实施与验证记录，2026-12-11。范围是为 Provider 增加 ACP 与官方 SDK 两种执行路径的公共绑定与 Host 装配，并用一个可执行的 SDK 契约实现验证同一入口。冻结的 `proposal.md`、`design.md`、`tasks.md` 与 Spec 差量未改写；本记录不代表 Human Accept、合并或发布。

## 实施结果

| 责任 | 实现 |
| --- | --- |
| 接入路径注册 | `AgentConnectionProtocolKind` 增加 `OfficialSdk`；`agent_runtime/execution_binding.rs` 按 `AgentIntegrationDefinition.connection_protocol` 选择 `Acp` 或 `OfficialSdk`。测试构建注册 `sdk-contract` 实例，生产构建不新增可见 Provider。 |
| Host 装配与持有 | `AgentRuntimeSupervisor` 新增 SDK 绑定表；`prepare` 按注册路径建立绑定，`invalidate`、`drop_session`、`release_closed_sessions` 与 `owned_session_ids` 同时结算 ACP 与 SDK 资源；`PreparedAgentConnection` 记录所属绑定以判断准备是否仍为当前实例。 |
| 业务操作沿原绑定 | 发送、取消、历史读取与恢复在 supervisor 按原适配器持有的绑定分派；SDK 路径没有已验证的 Steering 合同时 `steering_supported` 返回 false，Host 不会把同轮追加送给该绑定。 |
| SDK 契约实现 | `agent_runtime/sdk_contract.rs` 实现官方客户端形态的会话契约：会话身份与 Workspace/权限核对、恢复、单次提交拆成有序原生项、文本流、结构化工具生命周期、显式终态失败、断连未知、并发执行拒绝、历史 resume-only、资源释放。 |
| 期限语义 | 普通 Turn 只等待 terminal response、传输失败或显式取消；首次成功取消后按 `Instant` 单调时钟最多等待 30 秒，迟到输出与重复取消不续期；取消写入失败立即返回未知。 |
| 页面入口 | `useComposer` 的选模结果应用抽为 `requestedSelectionUpdate`；迟到结果只在与当前草稿选择仍匹配时写入，Settings 一次性查询与草稿查询返回同一 `AgentModelParameters`，页面无需选择 beforeNew/afterNew。前端 `connectionProtocol` 类型接受 `officialSdk`，既有页面仍只消费 `delivery` 与业务结果。 |

## 已执行检查

| 检查 | 命令 / 方法 | 结果 |
| --- | --- | --- |
| Host 编译 | `application-build-context run cargo check -p sdable-desktop` | 通过 |
| SDK 契约与注册装配 | `cargo test -p sdable-desktop --lib agent_runtime::sdk_contract` | 12 passed；含经 `SessionController` 完成 Turn、持久化 Provider Session 并投影增量更新 |
| ACP 发送与权限回归 | `... agent_runtime::controller_tests::native_acp` | 4 passed |
| 同轮投递与迟到事实 | `... agent_runtime::steering` | 17 passed，1 ignored（真实 Agent） |
| 准备与临时资源 | `... agent_runtime::preparation` | 13 passed |
| ACP Host 与取消期限 | `... agent_runtime::acp_host`、`... agent_runtime::acp_host::timeout_tests` | 19 / 10 passed |
| 协议与连接能力 | `... agent_runtime::protocol_tests`、`... agent_runtime::connection_capabilities`、`... agent_runtime::provider_capabilities` | 13 / 12 / 3 passed |
| 选模与草稿交接 | `... agent_runtime::acp_turn_session::model_switch_tests`、`... agent_runtime::cursor_tests` | 5 / 14 passed |
| Settings 一次性发现 | `... commands::agent_model_discovery`、`... agent_runtime::providers::model_discovery` | 8 passed + 1 ignored / 3 passed |
| 注册定义与可用性 | `... agents::catalog`、`agents::catalog::availability`、`agents::catalog::metadata`、`agents::intents`、`commands::agent_availability`、`commands::agent_connection_projection`、`commands::agent_connection` | 55/4/26/21/11/15/17 passed，既有 ignored 保持 |
| Clippy | `cargo clippy -p sdable-desktop --lib --no-deps -- -D clippy::disallowed_methods -D unused_must_use -D unfulfilled_lint_expectations` | exit 0；仅既有 warning，以及 SDK 契约中仅供测试构造的枚举变体 |
| 页面选模结果 | `vitest run --config quality/vitest.config.ts --project apps/desktop apps/desktop/src/features/projects/composerSelection.vitest.test.ts` | 3 passed |
| Change 校验 | `openspec validate provider-acp-sdk-9b60ee2e7926 --strict` | valid |
| 格式 | 对新增 Rust 文件 `rustfmt --edition 2024 --check`；`git diff --check` | 通过 |

## Scenario coverage

| Scenario | 证据 |
| --- | --- |
| ACP 接入按本连接协商结果启用能力（含失败关闭、草案开关、重建、升级、并发准备） | 既有 `agent_runtime::protocol_tests`、`acp_host`、`connection_capabilities` 通过；本次未改变 ACP 协商实现。 |
| Provider 支持/不支持 Session resume | SDK 契约 `resume_uses_the_original_identity_and_rejects_a_different_workspace`：相同身份与 Workspace 恢复同一 Provider Session；Workspace 不符保留诊断且不新建；历史报告 resume-only。 |
| Provider 请求 Permission | 既有 `controller_tests::native_acp` 与 `acp_host` 权限回归通过；SDK 契约不声明原生权限请求，因而不向该绑定派发。 |
| Provider 能力不完整 | `missing_chat_capability_keeps_detection_only_and_does_not_dispatch`：缺 Stop 时不派发、不创建会话、不记录投递。 |
| 协议版本不被支持 | 既有 ACP 协商回归覆盖；SDK 契约由注册路径与能力事实决定，不借用 ACP 版本。 |
| 断开的旧连接收到迟到事实 | 既有 ACP 迟到回执测试通过；SDK 契约的绑定状态按实例持有，替换实例时释放旧会话。 |
| 同一业务动作在不同运行绑定上执行 | `streams_split_submission_and_keeps_the_provider_identity` 经 supervisor 同一入口完成 SDK Turn；`controller_turn_uses_the_sdk_binding_and_persists_its_identity` 经 `SessionController` 的 `begin_turn_work`/`run_turn_with_rework` 完成同一条业务路径并持久化 Provider Session；`registered_official_sdk_path_assembles_an_sdk_binding` 证明注册路径建立 SDK 绑定且不启动 ACP Host；ACP 路径由既有 controller/native 测试回归。 |
| 普通 Turn 执行与取消结算使用不同期限语义 | `cancellation_deadline_starts_on_the_first_request_and_ignores_late_output`、`failed_cancel_write_is_unknown_without_waiting_for_the_deadline`、`acknowledged_cancel_keeps_partial_output_as_interrupted`；ACP 由 `acp_host::timeout_tests` 回归。 |
| 正常活动跨越原累计期限 | SDK 契约静默 Turn 不开始期限；ACP 既有 `normal_stream_and_silent_tool_do_not_start_cancellation_deadline` 通过。 |
| 最终响应携带失败事实 | `terminal_failure_stays_explicit_instead_of_unknown`：显式失败保留已知终态，不改写为未知。 |
| SDK 要求拆分一次提交 | `streams_split_submission_and_keeps_the_provider_identity`：同一 submissionId 下指令项先于用户项，`on_dispatched` 只调用一次，用户只看到一次提交。 |
| 连接断开后输入不重投 | `disconnect_after_dispatch_is_unknown_and_does_not_redeliver`：派发一次、投递记录一次、结果未知，无自动重发。 |
| 同一绑定并发执行 | `concurrent_turn_on_the_same_binding_is_rejected`：原执行未结束时拒绝第二个 Turn。 |
| 建会话前选模、建会话后查配置、改选迟到、草稿交接释放 | `composerSelection` 3 项通过；Host 侧草稿交接与释放由 `cursor_tests` 既有 read-only 草稿用例覆盖；Settings 一次性查询关闭由 `commands::agent_model_discovery::closing_tests` 覆盖。 |

## 未验证范围

- 没有真实 Cursor 官方 SDK、SDK 凭据或原生运行环境；本次交付的是可执行的 SDK 契约实现，真实的 Cursor SDK 映射与端到端验收仍归后续成员方案。`sdk-contract` 注册只在测试构建可见。
- 按 Human 指令未运行全量测试、真实原生 App、连接器安装/发布或全仓类型检查。
- 本工作区通过符号链接复用主检出的 `node_modules`。浏览器测试项目在初始化 iframe 时因依赖解析失败未能运行，因此页面选模的迟到结果验证改为对抽出的纯函数做 node 测试；`useComposer` 的释放时序未在此环境直接执行，草稿交接后的释放由 Host 侧 `cursor_tests` 覆盖。
- `apps/desktop` 的 `tsc` 在符号链接安装下无法解析 `vite/client`，未得到有效的类型检查结果；改动的 TypeScript 文件由 vitest 转译与 node 测试执行。
- SDK 契约没有异步迟到事件通道；“旧绑定迟到事实不结算新操作”由 ACP 既有测试与本实现的实例级资源释放保证，未构造独立的 SDK 迟到事件用例。
