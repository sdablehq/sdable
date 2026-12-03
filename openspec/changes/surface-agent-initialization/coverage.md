# Scenario coverage

本 Change 仍 Proposed。Current Scenario 的既有绑定继续由 Catalog 保持；本表将 delta 对应到真实实现测试，不把 Proposed 新场景写入 Current scenarioBasis。实际命令、结果、失败历史和证据边界见 verification.md（内部记录未随公开源码发布）。

继承「目录失败在使用位置恢复」本次修改输入区只读语义：允许查看状态、编辑文本草稿和前往 Settings 恢复，发送仍受目录准入；该 Scenario 身份与其他约束保留。其余三个模型发现继承 Scenario 内容不变，错误传播四个继承 Scenario 内容不变。

## Proposed 与继承 Scenario 映射

| Requirement / Scenario | 实际测试与验证层 |
| --- | --- |
| 模型目录由 Host 在应用运行期发现 / 重启自动发现新增模型 | `agents::catalog::metadata::tests::restart_ignores_disk_models_and_does_not_persist_runtime_catalog`、`codex_provider_rpc_discovers_new_model_then_selection_admits_it`；Host fixture，不是原生 App 启动 |
| 模型目录由 Host 在应用运行期发现 / 目录失败在使用位置恢复 | `discovery_deduplicates_fails_closed_and_retries_without_retesting_configuration`；Composer 失败→对应 Agent Settings→同一 refresh_agent_models→就绪；Host 状态与浏览器 mock IPC 分层 |
| 模型目录由 Host 在应用运行期发现 / 配置变更淘汰过期探测 | `changed_configuration_discards_late_success_and_failure`、`external_agent_self_update_invalidates_models_and_in_flight_discovery`；Host generation |
| 模型目录由 Host 在应用运行期发现 / 目录状态不作为常态配置展示 | 继承 `agent-model-discovery.spec.ts` 的 Settings 无目录计数、使用位置加载/失败/模型选择；本轮专项 UI 不宣称 Settings 全回归已执行 |
| 模型目录由 Host 在应用运行期发现 / 启动初始化具有可见阶段和失败终态 | `agents::intents::tests::initialization_projection_distinguishes_configuration_failure_and_retry`；初始化中/失败/就绪、单 Agent 失败和另一个 ready 共存 |
| 模型目录由 Host 在应用运行期发现 / 模型目录查询允许三十秒 | `model_discovery_accepts_after_six_seconds_while_version_probe_remains_short`、`model_discovery_protocol_steps_share_one_absolute_deadline`、`model_discovery_stdout_reception_uses_the_same_execution_deadline`；生产 Provider/finite/ACP 边界使用短注入预算证明共享 deadline，默认模型预算为 30 秒；真实 Provider 30 秒超时未复现 |
| 模型目录由 Host 在应用运行期发现 / 重新初始化恢复当前 Agent | metadata 与初始化投影测试的 busy 去重/显式重试/旧结果拒绝；浏览器 production retry actions 调用同一 Host command，reject 后 finally 重读 Catalog |
| Composer 投影 Agent 运行期初始化 / 新讨论等待初始化 | `agent-initialization.spec.ts` / `draft preserves input while Settings owns Agent discovery failure and retry`；生产 ProjectEntry→Session runtime→Thread→Composer，fixture Catalog 无 ready intent 仍允许编辑文本且不发送；追加 principles、running-new-session、discussion-tab × initializing/failed 六项生产入口用例，覆盖 principlesNewSession 与两处 changeNewSession，只打开草稿、拒绝发送且零 IPC |
| Composer 投影 Agent 运行期初始化 / 初始化失败由 Settings 恢复 | 同一 UI 用例：Composer 失败状态、Settings 原因、code 90808/errorId 复制、重新初始化及失败后重读；真实 Host command 的失败身份另由进程响应测试证明 |
| Composer 投影 Agent 运行期初始化 / 已有 Session 等待和恢复 | `bound Session retains history identity draft and stopping through failure` 以及 `initialization projections preserve draft identity and existing attachments`；历史、绑定、文本、真实 runtime 图片附件与停止入口；停止命令仅至 mock IPC |
| Composer 投影 Agent 运行期初始化 / 未配置与局部失败分开 | `another ready Agent remains usable and unconfigured offers configuration`；ready Agent 调用 production submit 到 mock start_and_send_agent_message，未配置去配置、失败前往对应 Settings；不证明真实 Provider Turn |
| Failure propagation is independent of failure handling / 继承四个 Scenario | 原 Current 的完整四个 Scenario 未修改；原有 `core` 与错误传播 Catalog 绑定保留，完整 core 保留 failed/incomplete/cancelled 回执，本轮按用户明确授权采用独立 CR 与必要聚焦证据，不称整体通过 |
| Failure propagation is independent of failure handling / Agent 探测超时保留来源和处理失败 | `execution_timeout_keeps_source_identity_through_process_settlement_and_response` 的真实 finite producer→process settlement→AppResponse 保留 code/errorId，进程真实 reap；ACP 显式 close fixture 附加 handling_errors 并保留主超时；本轮结算之后的异步 retirement 不在已返回响应证明范围 |

## 展示目标与执行资格

`agents::intents::tests::unresolved_intent_preserves_human_display_target_without_send_authority` 证明未 ready 的已保存默认/显式目标仍可展示但不能授权执行。第四个 UI 用例证明 ChatDraft 保存展示快照后，另一默认候选先 ready 不会替换 Agent、effort/tier、DOM 或已有图片附件；跨 Agent 的 production submit 被拒绝且不产生 mock IPC。快照只用于展示，没有新增持久状态。

## Catalog 复用与证据范围

Rust 邻近测试由既有 `core` Definition 原生发现，不新增重复 Cargo 套件。`quality/cases/preview/agent-initialization.spec.ts` 由既有 `preview-browser` 的 `quality/cases/preview/**/*.spec.ts` 自动发现；Catalog 仅追加 Current「目录失败在使用位置恢复」「目录状态不作为常态配置展示」两个准确 binding，没有新增 Definition、执行 step 或 Current scenarioBasis。

专项 UI 最终 10 passed（9.3 秒），含原四项及三处草稿入口 × 两状态六项；应用数据和无关页面外壳为 fixture，ProjectEntry、Session runtime、draft/retry/submit actions、Thread、Composer 及样式为生产实现，Host IPC 为 mock。真实 Codex 安装 CLI 通过本次生产模型发现路径只读得到 7 个模型、421ms、无 prompt；不等同原生 App 或模型 Turn。原生启动及真实 Provider 失败/恢复仍未验证。

首次工作区发现入口由 project-opening.spec.ts 的旧版项目准备场景覆盖，Host 准备期间无目录启动请求，目录启动请求挂起时 Board 和 Session Rail 仍可呈现。Browser 使用 mock IPC，不能代替原生 Host 与真实 Provider 结果。
