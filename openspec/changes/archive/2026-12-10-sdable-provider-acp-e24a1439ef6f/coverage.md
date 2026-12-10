# Scenario coverage

本表逐一对应本 Change 的 181 个 Proposed/Modified Scenario。绑定的测试或探针只说明验证 owner 与最小证明入口，不代表本次已重新执行；实际执行与未执行范围见 [verification.md](verification.md)。Current 未推广，本表不改写 Current Catalog 身份或已发布摘要。

状态含义：**已覆盖** = 现有自动化测试直接覆盖该条件；**受控** = 受控实现或邻近测试覆盖，真实 Provider 全链路未在本轮重跑；**真实探针** = 相关 Change 已记录的真实 Provider/协议探针；**部分** = 只有部分条件有证据；**未推广** = 已在 active Change 实现或验证，但尚未进入 Current；**待验证** = 当前无实现或独立证据，保留为待验证差量。


## agent-collaboration/connection-preparation


### 模型发现按调用作用域交接原生资源

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 正式 Session 的能力目录已经变化 | `cursor_tests.rs::cursor_formal_session_missing_a_discovered_value_fails_before_prompt`；`acp_session_config.rs::verify_prompt` 在写出 prompt 前核对 currentValue。 | 已覆盖 |
| 同一草稿改选模型后先前查询才返回 | `agentInputReachability.browser.vitest.test.tsx` 的草稿作用域用例；Settings 迟到读由 `useAgentIntents.browser.vitest.test.tsx::shared readers keep the saved configuration when an earlier Host read arrives late` 覆盖。Composer 内 M/N 参数迟到隔离尚无独立用例。 | 部分 |
| 目录查询与草稿准备按各自作用域收束 | `acp_turn_session/tests.rs` 的 `discard_draft_transports` 用例、`cursor_tests.rs::cursor_draft_model_session_is_handed_to_the_first_turn`、`tests/closing_tests.rs::acp_discovery_close_and_reopen_use_the_original_connection_owner`。 | 已覆盖 |
| 能读取当前模型但会话只允许查看 | 尚无适配器“只读作用域”确认与页面只读投影；当前仅以 `modelSelectionEnabled` 隐藏旧会话的模型选择。列为待验证差量。 | 待验证 |

### 显式探测按实际来源更新入口

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 外部 Agent 更新或移动 | `agents::catalog` 的 App/包目录移动、声明入口与身份回归；`discover-agent-runtime-entrypoints` 已实现显式重新探测但未推广。 | 未推广 |
| 核对失败 | `commands::agent_connection::connection_state_tests::expected_runtime_unavailability_is_distinct_from_connection_success_and_errors`；保留实际异常而非字符串归因。 | 已覆盖 |
| 连接中断 | `connection_state_tests::live_connection_is_projected_independently_from_configuration` 与断连投影测试。 | 已覆盖 |
| 显式发现的来源无效或有歧义 | `agents::catalog` 的空版本、缺失/损坏声明、多候选与越界拒绝 fixture；`discover-agent-runtime-entrypoints` 修复后重试验证。 | 未推广 |

### 按所属接入的版本记录选择原生接口

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 后续场景与重启复用记录 | `agents/adapters/opencode/tests.rs::saved_version_routes_exact_command_and_cwd_without_version_probe_or_fallback`；`discover-agent-runtime-entrypoints` 记录版本探测次数为零的验证。 | 未推广 |
| 显式刷新后旧发现结果迟到 | `agent_model_discovery/tests.rs::explicit_refresh_supersedes_old_discovery_and_keeps_version_on_model_failure`、`::custom_discovery_keeps_shared_deadline_and_fences_superseded_results`。 | 已覆盖 |
| 并发刷新和运行时切换 | `agent_model_discovery/tests.rs::custom_discovery_keeps_shared_deadline_and_fences_superseded_results`（旧结果不覆盖）、`agents/adapters/opencode/tests.rs::saved_version_routes_exact_command_and_cwd_without_version_probe_or_fallback`（保存版本路由）；“切换到另一入口不借用旧大版本”尚无独立用例。 | 部分 |

### 模型目录由 Host 在应用运行期发现

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 重启自动发现新增模型 | `agent_model_discovery/tests.rs`（启动发现、失败终态、共享 deadline、刷新淘汰）与 `tests/closing_tests.rs`（关闭/中断/owner 复用）。 | 受控 |
| 目录失败在使用位置恢复 | `agent_model_discovery/tests.rs`（启动发现、失败终态、共享 deadline、刷新淘汰）与 `tests/closing_tests.rs`（关闭/中断/owner 复用）。 | 受控 |
| 配置变更淘汰过期探测 | `agent_model_discovery/tests.rs`（启动发现、失败终态、共享 deadline、刷新淘汰）与 `tests/closing_tests.rs`（关闭/中断/owner 复用）。 | 受控 |
| 启动初始化具有可见阶段和失败终态 | `agent_model_discovery/tests.rs`（启动发现、失败终态、共享 deadline、刷新淘汰）与 `tests/closing_tests.rs`（关闭/中断/owner 复用）。 | 受控 |
| 模型目录查询允许三十秒 | `agent_model_discovery/tests.rs`（启动发现、失败终态、共享 deadline、刷新淘汰）与 `tests/closing_tests.rs`（关闭/中断/owner 复用）。 | 受控 |
| 重新初始化恢复当前 Agent | `agent_model_discovery/tests.rs`（启动发现、失败终态、共享 deadline、刷新淘汰）与 `tests/closing_tests.rs`（关闭/中断/owner 复用）。 | 受控 |
| 连接完成保留同一输入的就绪目录 | 连接准备与目录事实分层由 `agent_connection`/`agent_availability` 测试覆盖；“同一输入不重复发现”尚无独立断言。 | 部分 |
| 初始化期间各发送入口一致反馈 | `ProjectEntryChatContent.idle.browser.vitest.test.tsx::已安装且认证成功但不具备会话能力的 Provider 不提供可工作输入或选择...` 与 `agentInputReachability.browser.vitest.test.tsx`。 | 已覆盖 |

### Agent 目录与安装产物由 manifest 驱动且可校验

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 从目录安装 Agent | `agents::catalog`、`agents::tests`、`custom_agent_tests.rs`；安装与所选 Node 自带 npm 由既有安装 owner 测试。 | 受控 |
| 安装使用所选 Node 运行时自带的 npm | `agents::catalog`、`agents::tests`、`custom_agent_tests.rs`；安装与所选 Node 自带 npm 由既有安装 owner 测试。 | 受控 |
| 安装产物损坏或版本不符 | `agents::catalog`、`agents::tests`、`custom_agent_tests.rs`；安装与所选 Node 自带 npm 由既有安装 owner 测试。 | 受控 |
| 目录中的 Agent 已下架 | `agents::catalog`、`agents::tests`、`custom_agent_tests.rs`；安装与所选 Node 自带 npm 由既有安装 owner 测试。 | 受控 |
| 目录之外的 Agent | `agents::catalog`、`agents::tests`、`custom_agent_tests.rs`；安装与所选 Node 自带 npm 由既有安装 owner 测试。 | 受控 |

### Agent 选择变更按实际 Runtime contract 失效

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| Human 选择 Runtime 或 Authentication | `agent_connection`、`agent_availability` 与 `settings-connection-repair.browser.vitest.test.tsx` 的配置/来源切换用例。 | 部分 |
| 重复点击当前 Runtime | `agent_connection`、`agent_availability` 与 `settings-connection-repair.browser.vitest.test.tsx` 的配置/来源切换用例。 | 部分 |
| Runtime contract 明确改变 | `agent_connection`、`agent_availability` 与 `settings-connection-repair.browser.vitest.test.tsx` 的配置/来源切换用例。 | 部分 |
| 旧的扁平选择配置仍然存在 | 旧 `customExecutables`/`apiKeyAdapters` 读取拒绝尚无独立用例；当前配置读取路径未保留双轨。列为待验证。 | 待验证 |

### Agent 连接设置在所属配置行完成接入与维护

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 首次访问不同 Agent 的展示可分别推进 | `settings-startup`、`settings-connection-repair`、`settings-agent-catalog` 浏览器用例与 `useAgentIntents.browser.vitest.test.tsx`。 | 受控 |
| 后续访问按实际配置基础呈现 | `settings-startup`、`settings-connection-repair`、`settings-agent-catalog` 浏览器用例与 `useAgentIntents.browser.vitest.test.tsx`。 | 受控 |
| 配置表按四步三列呈现 | `settings-startup`、`settings-connection-repair`、`settings-agent-catalog` 浏览器用例与 `useAgentIntents.browser.vitest.test.tsx`。 | 受控 |
| 选择来源与检测分别操作 | `settings-startup`、`settings-connection-repair`、`settings-agent-catalog` 浏览器用例与 `useAgentIntents.browser.vitest.test.tsx`。 | 受控 |
| 认证步骤归入配置表 | `settings-startup`、`settings-connection-repair`、`settings-agent-catalog` 浏览器用例与 `useAgentIntents.browser.vitest.test.tsx`。 | 受控 |
| 认证方式分行编辑 | `settings-startup`、`settings-connection-repair`、`settings-agent-catalog` 浏览器用例与 `useAgentIntents.browser.vitest.test.tsx`。 | 受控 |
| 完成、失败与修复原位呈现 | `settings-startup`、`settings-connection-repair`、`settings-agent-catalog` 浏览器用例与 `useAgentIntents.browser.vitest.test.tsx`。 | 受控 |
| 按来源身份和协议交付展示 | `settings-startup`、`settings-connection-repair`、`settings-agent-catalog` 浏览器用例与 `useAgentIntents.browser.vitest.test.tsx`。 | 受控 |
| 单一认证方式与 Provider 配置 | `settings-startup`、`settings-connection-repair`、`settings-agent-catalog` 浏览器用例与 `useAgentIntents.browser.vitest.test.tsx`。 | 受控 |
| 自定义和待支持项的首次与后续入口 | `settings-startup`、`settings-connection-repair`、`settings-agent-catalog` 浏览器用例与 `useAgentIntents.browser.vitest.test.tsx`。 | 受控 |

## agent-collaboration/intent-selection


### Agent permission intent has one central meaning

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| Native automatic review leaves a permission request | `acp_permission.rs::surface_correlates_only_published_mcp_calls` 与 `wrong_option_fails_closed_and_cancels_host_registration`。 | 受控 |
| 已发布的审查工具与剩余许可分别处理 | `acp_permission.rs::surface_correlates_only_published_mcp_calls`（仅已发布 MCP 调用）、`protocol_tests.rs::acp_permission_rejection_and_cancellation_remain_distinct`。 | 受控 |
| Provider has no native automatic reviewer | `protocol_tests.rs::permission_modes_map_to_each_connected_agent_contract` 的 Provider 支持矩阵；缺 reviewer 时在派发前拒绝。 | 受控 |

## agent-collaboration/provider-claude


### Claude 预会话模型发现

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| Human 在首条消息前选择 Claude Code 模型 | `protocol_tests.rs::claude_catalog_discovery_is_transient_and_preserves_capabilities_per_model`。 | 已覆盖 |

### Claude 同轮投递保留有序用户内容

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| Claude 运行中追加图片 | `steering` 边界/投递测试与 `input_replay/tests/steering.rs`；`deliver-steering-at-native-boundaries` 记录的真实 Claude 图文/工具探针。 | 真实探针 |

### claude 的原生权限映射

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 应用与核实所选权限 | `protocol_tests.rs::permission_modes_map_to_each_connected_agent_contract` 与 `providers/claude.rs` 的模式声明。 | 已覆盖 |

### Claude 将已发布工具范围投影到会话设置

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| Claude Reviewer projects its published surface | `acp_permission.rs::surface_correlates_only_published_mcp_calls` 与 Review Turn 工具范围测试。 | 受控 |

### claude 的输入上下文编码

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 提交带原生上下文的输入 | `acp_host/turn_supplement_tests.rs`；`restore-shared-turn-feedback` 记录的 Claude Prompt/Hook 与重开探针。 | 真实探针 |

### claude 的内部重试证据

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 重试尚在进行或已收到最终响应 | `retry_protocol_tests.rs::claude_api_retry_progress_clears_on_recovered_output_in_the_same_turn`、`::claude_terminal_retry_failure_is_not_rewritten_as_an_end_turn_success`。 | 已覆盖 |

### claude 的受管连接器制品

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 校验受管原包 | `connectors/catalog` 身份/版本校验；`unify-agent-history-read-contract` 记录的 0.79.0/0.100.0 官方原包探针。 | 受控 |

### claude 的发现来源与设置动作

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 读取本家配置 | `settings-agent-catalog`、`settings-connection-repair` 与 `useAgentIntents` 的入口/认证投影。 | 受控 |

## agent-collaboration/provider-codex


### 受管 Codex 按实际制品和后端协商安全引导

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 派生连接器以实际身份协商安全引导 | `steering/negotiation/tests.rs`（当前包身份、原始上游、空闲语义、历史证据）与 `steering/tests.rs::codex_steering_projection_and_wire_follow_the_current_connection`；`deliver-steering-at-native-boundaries` 的真实 Codex 探针。 | 真实探针 |
| 安全空闲扩展保留上游 Steering 默认行为 | `steering/negotiation/tests.rs`（当前包身份、原始上游、空闲语义、历史证据）与 `steering/tests.rs::codex_steering_projection_and_wire_follow_the_current_connection`；`deliver-steering-at-native-boundaries` 的真实 Codex 探针。 | 真实探针 |
| Codex 按实际后端接口声明能力 | `steering/negotiation/tests.rs`（当前包身份、原始上游、空闲语义、历史证据）与 `steering/tests.rs::codex_steering_projection_and_wire_follow_the_current_connection`；`deliver-steering-at-native-boundaries` 的真实 Codex 探针。 | 真实探针 |
| 后端探测失败时保留普通队列 | `steering/negotiation/tests.rs`（当前包身份、原始上游、空闲语义、历史证据）与 `steering/tests.rs::codex_steering_projection_and_wire_follow_the_current_connection`；`deliver-steering-at-native-boundaries` 的真实 Codex 探针。 | 真实探针 |

### Codex 用户历史中的内嵌图片标记原位映射为 ACP 图片

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 单独、行内或多个标记 | `providers/codex_user_history.rs`：完整/相邻标记、无效标记共存、顺序与 MIME 断言。 | 已覆盖 |
| 无效标记与有效图片共存 | `providers/codex_user_history.rs`：完整/相邻标记、无效标记共存、顺序与 MIME 断言。 | 已覆盖 |

### codex 的原生权限映射

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 应用与核实所选权限 | `protocol_tests.rs::permission_modes_map_to_each_connected_agent_contract`、`providers/codex.rs` 模式声明与 `codex_mcp` 选项测试。 | 已覆盖 |

### Codex 保留沙箱并关联当前工具审批

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| Codex Reviewer keeps native policy | `acp_permission.rs::surface_correlates_only_published_mcp_calls`、`providers/codex_mcp.rs::codex_options_keep_the_existing_order_and_reject_unknown_contracts`。 | 受控 |

### Codex 原包使用已声明的完整回放

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| Codex 原生分页与精确 Turn 阅读 | `session_controller/history` 分页/回放测试；`unify-agent-history-read-contract` 记录的真实 Codex 2.6.0 分页与 `session/load` 探针。 | 真实探针 |
| Codex 原包明确完整回放 | `session_controller/history` 分页/回放测试；`unify-agent-history-read-contract` 记录的真实 Codex 2.6.0 分页与 `session/load` 探针。 | 真实探针 |

### codex 的输入上下文编码

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 提交带原生上下文的输入 | `acp_host/turn_supplement_tests.rs`、`providers/codex_context_observation.rs`；`restore-shared-turn-feedback` 的 Codex Hook 探针。 | 真实探针 |

### codex 的内部重试证据

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 重试尚在进行或已收到最终响应 | `retry_protocol_tests.rs` 的 Codex 重试、最终失败与重复告警用例。 | 已覆盖 |

### codex 的受管连接器制品

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 校验受管原包 | `connectors/catalog`、`agents::catalog` 的上游原包身份与完整性校验。 | 受控 |

### Codex App 从包声明解析入口

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| Codex App 声明入口由显式检测确认 | `agents::catalog` App 声明/移动/多声明/歧义回归；`discover-agent-runtime-entrypoints` 的真实 App 入口探针（未推广）。 | 未推广 |

### codex 的发现来源与设置动作

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 读取本家配置 | `settings-agent-catalog`、`settings-connection-repair` 的 CLI/App 分别检测与修复动作。 | 受控 |

### Codex service tier 按实际目录映射

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| Human 为下一 Codex Turn 选择快速速度 | `agents/catalog/model_catalog/tests.rs` service tier 映射与 Turn 配置快照测试。 | 部分 |

### Codex 原生结构化交互保留工具归属

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| Codex 原生结构化提问 | `capabilities/interaction_native/tests.rs`、`acp_elicitation.rs`、`providers/codex_mcp.rs` 的原工具身份配对。 | 受控 |

## agent-collaboration/provider-cursor


### Cursor 档位读取复用或释放所属原生会话

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| Composer 草稿复用已准备的 Cursor 会话 | `cursor_tests.rs::cursor_draft_model_session_is_handed_to_the_first_turn`、`::cursor_exit_closes_a_prepared_draft_session_and_its_process`、`::cursor_exit_closes_a_connection_waiting_for_session_new`；`agentInputReachability` 三个草稿作用域用例。 | 已覆盖 |
| Settings 读取 Cursor 档位后释放资源 | `cursor_tests.rs::cursor_draft_model_session_is_handed_to_the_first_turn`、`::cursor_exit_closes_a_prepared_draft_session_and_its_process`、`::cursor_exit_closes_a_connection_waiting_for_session_new`；`agentInputReachability` 三个草稿作用域用例。 | 已覆盖 |
| 应用退出时收束 Cursor 档位选择所用连接 | `cursor_tests.rs::cursor_draft_model_session_is_handed_to_the_first_turn`、`::cursor_exit_closes_a_prepared_draft_session_and_its_process`、`::cursor_exit_closes_a_connection_waiting_for_session_new`；`agentInputReachability` 三个草稿作用域用例。 | 已覆盖 |

### Cursor 目录与会话档位映射

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| Cursor 只将速度编码在模型标识中 | `cursor_tests.rs::cursor_catalog_lists_parameterized_models_without_reading_parameters`、`::cursor_session_level_catalog_lists_models_without_switching_sessions`、`::cursor_selected_model_parameters_come_from_a_parameterized_session`、`::cursor_configuration_applies_model_then_native_parameters`、`::cursor_configuration_rejects_an_unconfirmed_native_value_before_prompt`、`::cursor_flat_options_stay_indivisible_without_inferred_capabilities`、`::cursor_formal_session_missing_a_discovered_value_fails_before_prompt`。 | 已覆盖 |
| 首条消息前选择 Cursor 模型及其档位 | `cursor_tests.rs::cursor_catalog_lists_parameterized_models_without_reading_parameters`、`::cursor_session_level_catalog_lists_models_without_switching_sessions`、`::cursor_selected_model_parameters_come_from_a_parameterized_session`、`::cursor_configuration_applies_model_then_native_parameters`、`::cursor_configuration_rejects_an_unconfirmed_native_value_before_prompt`、`::cursor_flat_options_stay_indivisible_without_inferred_capabilities`、`::cursor_formal_session_missing_a_discovered_value_fails_before_prompt`。 | 已覆盖 |
| Cursor 切换模型后确认依赖参数 | `cursor_tests.rs::cursor_catalog_lists_parameterized_models_without_reading_parameters`、`::cursor_session_level_catalog_lists_models_without_switching_sessions`、`::cursor_selected_model_parameters_come_from_a_parameterized_session`、`::cursor_configuration_applies_model_then_native_parameters`、`::cursor_configuration_rejects_an_unconfirmed_native_value_before_prompt`、`::cursor_flat_options_stay_indivisible_without_inferred_capabilities`、`::cursor_formal_session_missing_a_discovered_value_fails_before_prompt`。 | 已覆盖 |
| 目录中的选择在正式 Cursor 会话中失效 | `cursor_tests.rs::cursor_catalog_lists_parameterized_models_without_reading_parameters`、`::cursor_session_level_catalog_lists_models_without_switching_sessions`、`::cursor_selected_model_parameters_come_from_a_parameterized_session`、`::cursor_configuration_applies_model_then_native_parameters`、`::cursor_configuration_rejects_an_unconfirmed_native_value_before_prompt`、`::cursor_flat_options_stay_indivisible_without_inferred_capabilities`、`::cursor_formal_session_missing_a_discovered_value_fails_before_prompt`。 | 已覆盖 |

### cursor 的原生权限映射

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 应用与核实所选权限 | `protocol_tests.rs::permission_modes_map_to_each_connected_agent_contract` 与 `providers/cursor.rs` 的支持范围（缺自动 reviewer 时拒绝 approveForMe）。 | 受控 |

### Cursor 回放分离用户正文与附加块

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 回放 Cursor 附加块与用户同名标签 | `providers/cursor.rs::replayed_user_frame` 与 `input_replay` 邻近测试；同名标签/附加块边界尚无独立浏览器用例。 | 部分 |

### cursor 的输入上下文编码

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 提交带原生上下文的输入 | `acp_host/turn_supplement_tests.rs`；`restore-shared-turn-feedback` 记录的 Cursor ACP 文档级探针。 | 部分 |

### cursor 的发现来源与设置动作

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 读取本家配置 | `settings-agent-catalog`、`settings-connection-repair` 的 App/CLI 单次检测与账户认证投影。 | 受控 |

## agent-collaboration/provider-opencode


### OpenCode variants 逐维映射

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| OpenCode 返回结构化 variants | `agents/adapters/opencode/tests.rs::v2_preserves_identity_declared_inputs_and_executable_reasoning_variants`。 | 已覆盖 |

### OpenCode 按已确认的大版本读取模型与能力

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| v1 继续工作 | `agents/adapters/opencode/tests.rs::{saved_version_routes_exact_command_and_cwd_without_version_probe_or_fallback,live_saved_opencode_runtime_catalog}`。 | 受控 |
| v2 模型与能力完整读取 | `agents/adapters/opencode/tests.rs::{saved_version_routes_exact_command_and_cwd_without_version_probe_or_fallback,live_saved_opencode_runtime_catalog}`。 | 受控 |
| v2 接口失败 | `agents/adapters/opencode/tests.rs::{saved_version_routes_exact_command_and_cwd_without_version_probe_or_fallback,live_saved_opencode_runtime_catalog}`。 | 受控 |

### OpenCode 模型选择展示服务提供方

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 不同服务提供方提供同名模型 | `agents/catalog/model_catalog/tests.rs` 的 provider/完整 ID 映射；同名 provider 的独立选择尚无专门用例。 | 部分 |
| 单一来源及重新打开菜单 | `agents/catalog/model_catalog/tests.rs` 的 provider/完整 ID 映射；同名 provider 的独立选择尚无专门用例。 | 部分 |
| 来源无法确定或目录读取失败 | `agents/catalog/model_catalog/tests.rs` 的 provider/完整 ID 映射；同名 provider 的独立选择尚无专门用例。 | 部分 |

### opencode 的原生权限映射

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 应用与核实所选权限 | `protocol_tests.rs::permission_modes_map_to_each_connected_agent_contract` 与 `providers/opencode.rs` 的声明范围。 | 受控 |

### opencode 的输入上下文编码

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 提交带原生上下文的输入 | `acp_host/turn_supplement_tests.rs`；`restore-shared-turn-feedback` 记录的 OpenCode 2.2.5 真实 assistant-only 与冷重开探针。 | 真实探针 |

### opencode 的内部重试证据

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 重试尚在进行或已收到最终响应 | `retry_protocol_tests.rs::an_opencode_development_contract_never_becomes_a_retry_wait`。 | 已覆盖 |

### OpenCode 从同一入口核对版本和接口分支

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| OpenCode 首次显式接入确认版本 | `agents/adapters/opencode/tests.rs` 版本语法/保存版本路由/v2 读取；`agent_model_discovery/tests.rs` 的刷新淘汰用例。 | 受控 |
| 显式刷新重新确认大版本 | `agents/adapters/opencode/tests.rs` 版本语法/保存版本路由/v2 读取；`agent_model_discovery/tests.rs` 的刷新淘汰用例。 | 受控 |
| 未知版本或刷新失败 | `agents/adapters/opencode/tests.rs` 版本语法/保存版本路由/v2 读取；`agent_model_discovery/tests.rs` 的刷新淘汰用例。 | 受控 |

### opencode 的发现来源与设置动作

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 读取本家配置 | `settings-agent-catalog`、`settings-connection-repair` 的单入口检测与认证复查投影。 | 受控 |

## agent-collaboration/provider-protocol


### 本地 Agent 接入统一 ACP Host 并按协议协商能力

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| Provider 支持 Session resume | `protocol_tests.rs` 的 resume/load 协商用例与 `unify-agent-history-read-contract` 的 Claude 完整回放探针。 | 受控 |
| Provider 不支持 Session resume | `session_controller/history/tests.rs` 的绑定保留与 `unify-agent-history-read-contract` 的 resume-only 验证计划。 | 部分 |
| Provider 请求 Permission | `protocol_tests.rs::acp_permission_rejection_and_cancellation_remain_distinct`、`acp_permission.rs` 归属测试。 | 已覆盖 |
| Provider 能力不完整 | `protocol_tests.rs::acp_providers_keep_standard_shared_and_local_capabilities_separate` 与 `connection_capabilities` 测试。 | 受控 |
| 协议版本不被支持 | `protocol_tests.rs::only_the_negotiated_protocol_version_may_proceed`。 | 已覆盖 |
| 断开的旧连接收到迟到事实 | `connection_shutdown_tests.rs::retired_server_gets_eof_only_after_last_user_and_owner_survives_invalidation` 与 `steering/boundary_tests.rs::late_success_after_the_claimed_turn_finished_stays_uncertain`。 | 受控 |

### Provider 能力矩阵显式化且方言解析归属 Provider

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 初始化后能力矩阵可查询 | `protocol_tests.rs::acp_providers_keep_standard_shared_and_local_capabilities_separate`、`::every_provider_declares_the_independent_tool_invocation_capability`、`connection_capabilities` 测试。 | 受控 |
| 单 Provider 能力不要求其他 Provider 补齐 | `protocol_tests.rs::acp_providers_keep_standard_shared_and_local_capabilities_separate`、`::every_provider_declares_the_independent_tool_invocation_capability`、`connection_capabilities` 测试。 | 受控 |
| 不支持或未知不伪造事实 | `protocol_tests.rs::acp_providers_keep_standard_shared_and_local_capabilities_separate`、`::every_provider_declares_the_independent_tool_invocation_capability`、`connection_capabilities` 测试。 | 受控 |
| Provider 方言只在适配器解释 | `protocol_tests.rs::acp_providers_keep_standard_shared_and_local_capabilities_separate`、`::every_provider_declares_the_independent_tool_invocation_capability`、`connection_capabilities` 测试。 | 受控 |
| 未知不被当作不支持 | `protocol_tests.rs::acp_providers_keep_standard_shared_and_local_capabilities_separate`、`::every_provider_declares_the_independent_tool_invocation_capability`、`connection_capabilities` 测试。 | 受控 |
| 安装声明与目标声明不一致 | `protocol_tests.rs::acp_providers_keep_standard_shared_and_local_capabilities_separate`、`::every_provider_declares_the_independent_tool_invocation_capability`、`connection_capabilities` 测试。 | 受控 |
| 两家连接器返回同形的私有回执 | `steering/negotiation/tests.rs` 的当前包身份/协商矩阵与 `acp_permission.rs` 的归属校验；同名私有字段的跨家对照尚无独立 fixture。 | 部分 |

### Provider permission mapping is negotiated before prompting

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| Configure a supported Provider mode | `protocol_tests.rs::permission_modes_map_to_each_connected_agent_contract`、`acp_permission.rs::wrong_option_fails_closed_and_cancels_host_registration`。 | 已覆盖 |
| Provider omits rejects or downgrades a mode | `protocol_tests.rs::permission_modes_map_to_each_connected_agent_contract`、`acp_permission.rs::wrong_option_fails_closed_and_cancels_host_registration`。 | 已覆盖 |

### Agent 内部重试由所属 Provider 解释

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 不同 Agent 提供同一类重试事实 | `retry_protocol_tests.rs` 与 `providers/internal_retry.rs` 的 Provider 版本/证据矩阵。 | 已覆盖 |
| 未提供重试观测 | `retry_protocol_tests.rs` 与 `providers/internal_retry.rs` 的 Provider 版本/证据矩阵。 | 已覆盖 |
| 最终响应携带失败事实 | `retry_protocol_tests.rs` 与 `providers/internal_retry.rs` 的 Provider 版本/证据矩阵。 | 已覆盖 |

### Agent 连接通过原生权限访问真实 Git 资源

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 新建恢复与冷历史 | `git` 工作区/身份测试与 `agent_runtime` 会话资源断言；共享引用与 packed-refs 的跨 Provider 真实权限矩阵尚未统一验证。 | 部分 |
| Reviewer 与子 Agent 保留原角色 | `git` 工作区/身份测试与 `agent_runtime` 会话资源断言；共享引用与 packed-refs 的跨 Provider 真实权限矩阵尚未统一验证。 | 部分 |
| 共享引用与 packed refs 写权限 | `git` 工作区/身份测试与 `agent_runtime` 会话资源断言；共享引用与 packed-refs 的跨 Provider 真实权限矩阵尚未统一验证。 | 部分 |
| 原连接基础更新 | `git` 工作区/身份测试与 `agent_runtime` 会话资源断言；共享引用与 packed-refs 的跨 Provider 真实权限矩阵尚未统一验证。 | 部分 |
| 热会话复用已解析资源 | `git` 工作区/身份测试与 `agent_runtime` 会话资源断言；共享引用与 packed-refs 的跨 Provider 真实权限矩阵尚未统一验证。 | 部分 |

### 模型目录与所选参数按有效来源分别返回

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| catalog 没有声明附加能力 | `cursor_tests`/OpenCode 目录映射与 `agents/catalog/model_catalog/tests.rs` 的逐维声明测试。 | 部分 |
| 首次读取目录 | `cursor_tests`/OpenCode 目录映射与 `agents/catalog/model_catalog/tests.rs` 的逐维声明测试。 | 部分 |

### 正式派发前确认本轮工具范围与原生策略

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| Provider cannot express the projection | `acp_permission.rs::surface_correlates_only_published_mcp_calls` 与 `acp_turn_session` Review Turn 工具范围测试。 | 受控 |
| History replay does not approve | `acp_permission.rs::surface_correlates_only_published_mcp_calls` 与 `acp_turn_session` Review Turn 工具范围测试。 | 受控 |

### 按签发身份验证对话 Part 的 MCP 调用归属

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 适配器提供可验证归属 | `acp_permission.rs::surface_correlates_only_published_mcp_calls`、`protocol_tests.rs::acp_permission_allows_only_the_matching_host_owned_sdable_mcp_call_once`。 | 受控 |
| Provider 未提供归属 | `acp_permission.rs::surface_correlates_only_published_mcp_calls`、`protocol_tests.rs::acp_permission_allows_only_the_matching_host_owned_sdable_mcp_call_once`。 | 受控 |
| 归属与持久事实不符 | `acp_permission.rs::surface_correlates_only_published_mcp_calls`、`protocol_tests.rs::acp_permission_allows_only_the_matching_host_owned_sdable_mcp_call_once`。 | 受控 |
| 历史回放复现同一归属 | `acp_permission.rs::surface_correlates_only_published_mcp_calls`、`protocol_tests.rs::acp_permission_allows_only_the_matching_host_owned_sdable_mcp_call_once`。 | 受控 |
| 归属事实与 Provider 原生历史／Turn 事实分离 | `acp_permission.rs::surface_correlates_only_published_mcp_calls`、`protocol_tests.rs::acp_permission_allows_only_the_matching_host_owned_sdable_mcp_call_once`。 | 受控 |

## agent-collaboration/provider-runtime


### Session 运行资源关闭由唯一连接所有者幂等结算

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 同一连接经两个入口串行关闭 | `connection_shutdown_tests.rs`（串行关闭、并发释放、迟到结果、记录失败、逐项结果、进程身份与 zombie）与 `acp_turn_session/tests.rs`。 | 受控 |
| 根进程已回收但输出读取仍未结束 | `connection_shutdown_tests.rs`（串行关闭、并发释放、迟到结果、记录失败、逐项结果、进程身份与 zombie）与 `acp_turn_session/tests.rs`。 | 受控 |
| 多个释放入口并发关闭同一实例 | `connection_shutdown_tests.rs`（串行关闭、并发释放、迟到结果、记录失败、逐项结果、进程身份与 zombie）与 `acp_turn_session/tests.rs`。 | 受控 |
| 旧关闭结果晚于新连接建立 | `connection_shutdown_tests.rs`（串行关闭、并发释放、迟到结果、记录失败、逐项结果、进程身份与 zombie）与 `acp_turn_session/tests.rs`。 | 受控 |
| 已完成回收而必要记录提交失败 | `connection_shutdown_tests.rs`（串行关闭、并发释放、迟到结果、记录失败、逐项结果、进程身份与 zombie）与 `acp_turn_session/tests.rs`。 | 受控 |
| 单个连接失败仍保留其余关闭责任 | `connection_shutdown_tests.rs`（串行关闭、并发释放、迟到结果、记录失败、逐项结果、进程身份与 zombie）与 `acp_turn_session/tests.rs`。 | 受控 |
| 临时能力发现关闭遇到有效用户身份变化的子进程 | `connection_shutdown_tests.rs`（串行关闭、并发释放、迟到结果、记录失败、逐项结果、进程身份与 zombie）与 `acp_turn_session/tests.rs`。 | 受控 |
| 根进程已退出但尚未回收时仍有所属资源 | `connection_shutdown_tests.rs`（串行关闭、并发释放、迟到结果、记录失败、逐项结果、进程身份与 zombie）与 `acp_turn_session/tests.rs`。 | 受控 |
| 单个成员观察失败仍保留其他已确认事实 | `connection_shutdown_tests.rs`（串行关闭、并发释放、迟到结果、记录失败、逐项结果、进程身份与 zombie）与 `acp_turn_session/tests.rs`。 | 受控 |
| 连续归属保留时显式重试能完成关闭 | `connection_shutdown_tests.rs`（串行关闭、并发释放、迟到结果、记录失败、逐项结果、进程身份与 zombie）与 `acp_turn_session/tests.rs`。 | 受控 |
| 资源交接后旧草稿页面卸载 | `agent_connection/mod.rs::discard_draft_transports` 与 `acp_turn_session/tests.rs` 的草稿释放用例；`cursor_tests.rs::cursor_draft_model_session_is_handed_to_the_first_turn` 证明交接后正式会话继续使用原绑定。 | 受控 |

## agent-collaboration/provider-sessions


### 会话恢复保留原身份并明确可重试失败

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 模型切换恢复失败保留原 Provider 身份 | `session_controller/history/tests.rs::failed_load_keeps_known_live_content_and_retries_only_when_requested`、`::occupied_history_retains_binding_content_and_admission_until_explicit_recovery`；`unify-agent-history-read-contract` 的恢复验证。 | 受控 |
| 历史读取失败后展示原因并显式重试 | `session_controller/history/tests.rs::failed_load_keeps_known_live_content_and_retries_only_when_requested`、`::occupied_history_retains_binding_content_and_admission_until_explicit_recovery`；`unify-agent-history-read-contract` 的恢复验证。 | 受控 |
| 闲置回收后恢复原会话 | `session_controller/history/tests.rs::failed_load_keeps_known_live_content_and_retries_only_when_requested`、`::occupied_history_retains_binding_content_and_admission_until_explicit_recovery`；`unify-agent-history-read-contract` 的恢复验证。 | 受控 |

## agent-collaboration/session-history


### 原生历史按绑定与请求范围返回

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 未接通的 Provider 不建立兼容回退 | `session_controller/history/tests.rs::failed_load_keeps_known_live_content_and_retries_only_when_requested`、`provider_change_invalidates_previous_page_cursor`；`unify-agent-history-read-contract` 的“无 load 回退”验证计划。 | 部分 |
| 连接只能整段回放 | `unify-agent-history-read-contract` 记录的 Claude `session/load` 完整回放探针与 Codex 分页能力协商；Host 在无分页能力时报告范围不可用。 | 真实探针 |

### 回放的用户输入绑定 Core 已接纳提交

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| Framed input survives restart and chunked replay | `input_replay/tests/attribution.rs::claude_replay_keeps_a_message_split_across_intervals_unknown`、`session_controller/history/input_match_tests.rs::appended_verified_input_boundary_survives_finish_and_page`。 | 已覆盖 |
| User text contains transport-looking content | `input_replay/tests/{attribution,steering,continuation_details}.rs`、`session_controller/history/input_match_tests.rs`、`input_replay.rs::project_claimed_input`。 | 已覆盖 |
| Multiple Sessions or consecutive inputs are replayed | `session_controller/history/input_match_tests.rs::matched_input_turns_survive_cold_reload_duplicate_snapshot_and_earlier_pages`、`input_replay/tests/attribution.rs::claude_replay_keeps_same_turn_appended_inputs_attributed_and_ordered`。 | 已覆盖 |
| Old and framed inputs are adjacent without an assistant reply | `input_replay/tests/{attribution,steering,continuation_details}.rs`、`session_controller/history/input_match_tests.rs`、`input_replay.rs::project_claimed_input`。 | 已覆盖 |
| A predefined or image-only input is replayed | `input_replay` 的预设/图片路径与 `codex_user_history` 标记展开；真实重开探针见 `restore-shared-turn-feedback`。 | 部分 |
| 格式与隐藏上下文变化不阻断阅读 | `input_replay.rs::frame_claim_matches`/`verified_input_matches` 的旧帧与正文边界测试、`input_match_tests.rs`。 | 已覆盖 |

## agent-collaboration/session-interactions


### 临时交互只回应仍有效的原请求

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 原生问答与持久治理请求有不同生命周期 | `acp_permission.rs::cancelled_request_rejects_late_answer`、`capabilities/durable_interaction_tests` 的跨 Turn 持久问题。 | 受控 |
| 在原生请求有效时回答表单 | `capabilities/interaction_native/tests.rs` 的 schema 校验/一次回应与 `acp_elicitation.rs` 过期拒绝。 | 受控 |

## agent-collaboration/turn-admission


### 同轮投递资格绑定当前连接与目标 Turn

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 缓存能力随连接与 Turn 更新 | `steering/tests.rs::steering_outcomes_never_treat_ambiguous_delivery_as_retryable`、`steering/negotiation/tests.rs`、`steering/boundary_tests.rs`、`connection_capabilities` 测试。 | 受控 |
| 内置 Agent 的显式 Steer 接入 | `protocol_tests.rs::every_provider_declares_the_independent_tool_invocation_capability` 的构建契约与 `steering/negotiation/tests.rs` 的实际协商。 | 受控 |
| 不支持或当前不可引导 | `steering/tests.rs::steering_outcomes_never_treat_ambiguous_delivery_as_retryable`、`steering/negotiation/tests.rs`、`steering/boundary_tests.rs`、`connection_capabilities` 测试。 | 受控 |
| 新契约只经新初始化生效 | `steering/negotiation/tests.rs::current_package_identity_is_required_even_when_the_peer_declares_the_contract`、`historical_version_evidence_does_not_grant_or_revoke_the_current_contract`。 | 已覆盖 |
| 接入缺少空闲时的投递保证 | `steering/negotiation/tests.rs::raw_upstream_steering_never_authorizes_mid_generation_delivery`、`historical_version_evidence_does_not_grant_or_revoke_the_current_contract`。 | 已覆盖 |

### 同轮输入按原认领结算与恢复

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| Human 引导待发送消息 | `steering/delivery_tests.rs::confirmed_steering_is_readable_once_without_starting_another_turn`、`steering/boundary_tests.rs::steering_captures_published_unicode_ranges_and_keeps_each_boundary_after_updates`。 | 受控 |
| 主 Composer 选择本次跟进方式 | `ProjectEntryChatContent.idle.browser.vitest.test.tsx::收到持久运行 Turn 后空输入可停止，Enter 默认 Steering 当前轮` 与 `steering/tests.rs`。 | 已覆盖 |
| 运行中默认 Steering | `steering/delivery_tests.rs::confirmed_steering_is_readable_once_without_starting_another_turn` 与 `deliver-steering-at-native-boundaries` 的真实 Codex/Claude 探针。 | 真实探针 |
| 能力不可用时回退队列 | `steering/delivery_tests.rs::confirmed_idle_does_not_restart_an_explicitly_stopped_queue` 与 `steering/tests.rs::steering_outcomes_never_treat_ambiguous_delivery_as_retryable`。 | 受控 |
| 多消息顺序与在途排斥 | `steering/delivery_tests.rs::in_flight_steering_preserves_later_messages_and_checks_their_revisions`。 | 已覆盖 |
| 原 Turn 在引导前结束 | `steering/delivery_tests.rs::confirmed_idle_requeues_the_same_input_in_fifo_after_the_original_turn_settles`、`::confirmed_idle_does_not_restart_an_explicitly_stopped_queue`。 | 已覆盖 |
| 投递结果未知与恢复 | `steering/delivery_tests.rs::unconsumed_and_unknown_steering_keep_input_without_a_success_message`、`steering/boundary_tests.rs::late_success_after_the_claimed_turn_finished_stays_uncertain`。 | 已覆盖 |
| 同一输入在普通发送与同轮投递中的效果 | `steering/delivery_tests.rs` 的普通/引导共用输入身份断言与 `input_replay/tests/steering.rs`；真实图片/工具探针见 deliver-steering。 | 真实探针 |
| 结算成功后原生收尾失败 | `steering/delivery_tests.rs::failed_delivery_commit_cannot_publish_a_success_message`、`acp_permission.rs::response_write_error_reaches_original_turn_without_replaying_answer`。 | 受控 |
| 前一段回复结束但尚无本条追加的位置依据 | `steering/output_barrier.rs` 输出屏障与 `steering/boundary_tests.rs::pending_steering_retains_history_ownership_after_the_turn_guard_is_released`；Host 在适配器给出有效位置前不发布锚点。 | 受控 |

### 每次 Turn 固定已准入输入的模型能力

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| Human 为下一 Turn 选择快速速度 | `agents/catalog/model_catalog/tests.rs` 的 service tier 声明与 Turn 快照持久化断言。 | 部分 |
| Human 切换到不支持当前能力值的模型 | `agents/intents/tests.rs` 与 `agents/catalog/model_catalog/tests.rs` 的清除/归一化用例。 | 受控 |
| Human 在 Agent 输出期间选择下一 Turn 的模型能力 | `agents/intents/tests.rs` 的输入快照与运行中 Turn 隔离；`session_controller` 的 Turn 快照测试。 | 部分 |
| 请求未声明的模型能力 | `agents/catalog/model_catalog/tests.rs`、`agents/intents/tests.rs` 的未声明能力拒绝。 | 受控 |
| 一个 Session 切换模型不改变另一个 Session | `agents/intents/tests.rs` 的 Session 隔离与 `acp_session_config/tests.rs` 的逐 Session 观测。 | 部分 |

### Agent input preserves user and Harness source boundaries

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| A normal or governed Turn is sent | `acp_host/turn_supplement_tests.rs`、`providers/codex_user_history.rs`；`restore-shared-turn-feedback` 的原生上下文/重开验证。 | 真实探针 |
| A later Turn refreshes its context | `acp_host/turn_supplement_tests.rs`、`providers/codex_user_history.rs`；`restore-shared-turn-feedback` 的原生上下文/重开验证。 | 真实探针 |
| Provider 按其公开入口交付内置上下文 | `acp_host/turn_supplement_tests.rs`、`providers/codex_user_history.rs`；`restore-shared-turn-feedback` 的原生上下文/重开验证。 | 真实探针 |
| A Provider has no verified native context channel | `acp_host/turn_supplement_tests.rs`、`providers/codex_user_history.rs`；`restore-shared-turn-feedback` 的原生上下文/重开验证。 | 真实探针 |
| 未接纳的补充不进入下一轮 | `acp_host/turn_supplement_tests.rs`、`providers/codex_user_history.rs`；`restore-shared-turn-feedback` 的原生上下文/重开验证。 | 真实探针 |
| 首条指令交付后同轮普通跟进独立处理 | `acp_host/turn_supplement_tests.rs`、`providers/codex_user_history.rs`；`restore-shared-turn-feedback` 的原生上下文/重开验证。 | 真实探针 |
| 首条关联失败或取消后收到回调 | `acp_host/turn_supplement_tests.rs`、`providers/codex_user_history.rs`；`restore-shared-turn-feedback` 的原生上下文/重开验证。 | 真实探针 |
| SDK 要求拆分一次提交 | `acp_host/turn_supplement_tests.rs`、`providers/codex_user_history.rs`；`restore-shared-turn-feedback` 的原生上下文/重开验证。 | 真实探针 |

### 已绑定对话按新 Turn 快照应用受支持的模型配置

| Scenario | 验证入口 | 状态 |
| --- | --- | --- |
| 已有对话切换模型并继续交流 | `acp_session_config/tests.rs`（确认不符即阻止 Prompt）、`cursor_tests.rs::cursor_configuration_*`、`session_controller/history/tests.rs` 恢复路径。 | 已覆盖 |
| 已有对话只调整推理强度或速度 | `acp_session_config/tests.rs`（确认不符即阻止 Prompt）、`cursor_tests.rs::cursor_configuration_*`、`session_controller/history/tests.rs` 恢复路径。 | 已覆盖 |
| 会话配置失败后显式重试 | `acp_session_config/tests.rs` 的确认不符/部分成功阻止 Prompt 与 `cursor_tests.rs::cursor_configuration_rejects_an_unconfirmed_native_value_before_prompt`。 | 已覆盖 |
| 当前运行时不支持所选模型切换 | `acp_session_config/tests.rs`（确认不符即阻止 Prompt）、`cursor_tests.rs::cursor_configuration_*`、`session_controller/history/tests.rs` 恢复路径。 | 已覆盖 |
| 原连接失效后恢复原对话 | `acp_session_config/tests.rs`（确认不符即阻止 Prompt）、`cursor_tests.rs::cursor_configuration_*`、`session_controller/history/tests.rs` 恢复路径。 | 已覆盖 |
| 模型可选但正式会话仍使用原值 | `cursor_tests.rs::cursor_formal_session_missing_a_discovered_value_fails_before_prompt`；`acp_session_config.rs::verify_prompt` 在 prompt 写出前报告配置不符。 | 已覆盖 |

## 数量

| 状态 | Scenario 数 |
| --- | --- |
| 已覆盖 | 46 |
| 受控 | 82 |
| 真实探针 | 21 |
| 部分 | 26 |
| 未推广 | 4 |
| 待验证 | 2 |
| 合计 | 181 |
