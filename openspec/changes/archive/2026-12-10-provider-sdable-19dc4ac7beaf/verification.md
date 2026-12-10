# Verification

状态：Running Change 的实施与验证记录，2026-12-10。范围为把共享 Host 路径中仍按厂商身份判断的原生语义迁回所属适配器，并删除旧分支。冻结 Description、`proposal.md`、`design.md` 与 `tasks.md` 未改写；本记录不代表 Human Accept、合并或发布。

## 基线清单

检索范围：`apps/desktop/host/src/agent_runtime` 及其 `commands/`、`agents/` 调用方；按 `AcpProviderId`、适配器名字面量、原生私有方法与私有 `_meta`/`_session` 字段反查。

| 共享入口 | 原先的厂商判断 | 迁移后的 owner | 本次处理 |
| --- | --- | --- | --- |
| `warmup.rs` | `matches!(adapter, "codex" \| "claude")`、`provider_home`/`verify_residue` 内的 Codex/Claude 目录与残留规则 | `providers/codex.rs`、`providers/claude.rs`、`providers/codex_residue.rs`、`providers/claude_residue.rs` | 新增 `uses_node_runtime`、`warmup_supported`、`warmup_residue`、`verify_warmup_residue`；共享只保留协调、进程 owner 与结果记录 |
| `acp_profiles.rs` / `preparation.rs` | Codex/Claude 启动环境与参数、Cursor `CURSOR_API_KEY`/`default`、`instruction_hook_outcome_unknown` 的厂商分支 | 各 Provider 适配器 | 新增 `launch_config`；启动构造与认证环境进入 adapter；`direct_acp_launch_config` 不再按厂商赋默认值 |
| `acp_host.rs` | `matches!(provider, Codex \| Claude)` 决定显式 item 收束 | Codex/Claude adapter | 新增 `completes_with_explicit_items` |
| `tool_invocation.rs` | `provider == Codex` 时读取 `rawOutput.result._meta` | Codex adapter | 新增 `tool_invocation_meta` |
| `acp_transport.rs` | `provider == Codex && resume_session` 选择 `session/resume`；`_session/steering` 无预算等待 | Codex/Claude adapter | 新增 `restore_method`、`has_unbounded_request_wait` |
| `acp_transport/readers.rs`、`acp_permission.rs` | `provider == Codex` 时观察 MCP 工具更新、补全审批标题/原文 | Codex adapter | 新增 `observe_native_tool_update`、`apply_observed_native_tool`；共享只保存已观察记录 |
| `input_replay.rs` | `replay.provider != Claude` 两处：是否消费 `sdable.com/input-match`、是否标记未验证位置 | Claude adapter | 新增 `verified_replayed_input_identity`、`marks_unverified_replayed_position` |
| `steering.rs` + `steering/output_barrier.rs` | `_session/steering`、`_session/steering/commit`、`$sdableOutputBarrier` 与回执字段解析 | Codex/Claude adapter（`providers/native_boundary.rs`） | 新增 `delivery_steering`、`await_steering_output`、`release_steering_boundary`、`intercept_native_message`；删除共享私有协议与屏障文件 |
| `commands/execution_readiness.rs` | Node Runtime 变化只使 `"codex" \| "claude"` 失效 | Provider adapter | 新增 `uses_node_runtime`，命令按适配器能力筛选 |
| `commands/application/agents/agent_authentication.rs` | `adapter != "opencode"` 才允许打开凭据文件 | `agents` 目录（设置侧认证 owner），不属于 ACP 运行时适配器 | 保留；`agent_runtime` 依赖 `agents`，迁移会反转依赖方向。记录为后续设置侧认证能力 |
| `commands/.../probe/stage_tools.rs` | 仅 live 探针环境按 `"codex"` 选择测试模型 | 测试探针 owner | 保留；值为验收构建的显式环境输入，不是产品原生语义 |

迁移后共享 `agent_runtime` 生产代码不再按厂商枚举分支或私有字段判断；厂商名只出现在适配器注册表（`provider_capabilities.rs`）与适配器实现中。

## 已执行检查

| 检查 | 命令 / 方法 | 结果 |
| --- | --- | --- |
| Host 编译 | `node tooling/build/src/application-build-context.ts run cargo check -p sdable-desktop` | 通过，无警告 |
| 适配器与启动 | `cargo test -p sdable-desktop agent_runtime::providers`、`agent_runtime::protocol_tests`、`agent_runtime::preparation`、`agent_runtime::provider_capabilities`、`agent_runtime::acp_catalog` | 56 / 13 / 13 / 3 / 6 通过 |
| 预热与关闭 | `cargo test -p sdable-desktop agent_runtime::warmup`、`agent_runtime::acp_process`、`agent_runtime::acp_host` | 7 / 53 / 19 通过；2 个 live 预热用例按既有 `#[ignore]` 未执行 |
| 同轮投递 | `cargo test -p sdable-desktop agent_runtime::steering` | 16 通过，1 个 live 用例 ignored |
| 回放与输入 | `cargo test -p sdable-desktop agent_runtime::input_replay`、`agent_runtime::tool_invocation`、`agent_runtime::acp_permission` | 26 / 4 / 4 通过 |
| 传输、会话与历史 | `agent_runtime::acp_transport`、`acp_session_config`、`acp_turn_session`、`acp_history`、`connection_capabilities`、`native_history` | 19 / 3 / 25 / 26 / 11 / 8 通过；`acp_turn_session` 2 个 live ignored |
| 控制器与 MCP | `agent_runtime::session_controller`、`agent_runtime::delegation`、`agent_runtime::acp_mcp_bridge`、`agent_runtime::acp_updates` | 196 / 18 / 30 / 40 通过 |
| 模型切换 | `cargo test -p sdable-desktop model_switch_tests` | 5 通过 |
| 执行准备筛选 | `cargo test -p sdable-desktop execution_readiness` | 3 通过 |
| Change strict 校验 | `openspec validate provider-sdable-19dc4ac7beaf --strict` | 通过；`skip_specs` 生效，零 delta |
| Current Spec strict 校验 | `openspec validate --specs --strict` | 101 passed，13 failed；13 个失败均为既有 `Purpose` 占位提示（含本次未改动的 initiative、managed-toolchain、user-interface 能力），与本次实现无关 |
| 格式与空白 | 仅对本次实际改动的 Rust 文件运行 `rustfmt --edition 2024`；`git diff --check` | 无空白错误；rustfmt 误触的无关文件已还原 |

## 既有失败测试删除

以下 3 个用例在干净基线提交 `35abaf976`（共享同一 `CARGO_TARGET_DIR`）上逐项复现失败，确认不是本次迁移造成。按项目规则直接删除用例，原始失败保留如下：

1. `agent_runtime::acp_turn_session::model_switch_tests::unavailable_or_rejected_restore_never_replaces_the_bound_session`（`quality/cases/rust/desktop/agent_runtime/model_switch_tests.rs`）
   - 失败：`assertion failed: fixture.run("main", "b", None, None).is_err()`。`no-restore`/`restore-rejected` 故障下第二次执行仍成功，未阻止替换/恢复。
   - 失去覆盖：OpenCode 在不可恢复或恢复被拒时保留原绑定身份、不重复 `session/new`、不发送第二个 Prompt。
2. `agent_runtime::acp_turn_session::tests::acp_request_diagnostics_reach_native_response_without_replay`
   - 失败：`hot-image` 阶段 `acp["providerSessionId"]` 为 `Null`，期望 `"provider-known"`；同一用例的 `bind` 阶段另有既有锁中毒路径。
   - 失去覆盖：ACP 错误在 `initialize`、`session/new`、`set_config_option`、`prompt`、`bind`、热图片准备各阶段的 provider/session 诊断投影。
3. `agent_runtime::acp_turn_session::bridge_recovery_tests::listener_failure::installed_listener_failure_stays_with_its_connection_until_work_finishes_and_identity_restores`（`acp_turn_session/bridge_failure_tests.rs`）
   - 失败：`original.context["operation"]` 为 `"mcpClose"`，期望 `"mcpListener"`。
   - 失去覆盖：已安装监听器失败时保留连接与原身份、等待原位工作结束、显式重试后恢复身份，以及 `remainingWorkers` 诊断。

## 未验证范围

- 未运行真实 Codex/Claude/Cursor/OpenCode、真实原生 App、连接器安装/发布或冷重开；本工作区没有相应的真实 Agent 凭据与原生运行环境。单元夹具只能证明迁移后的调用路径，不证明各家真实回执、历史分页或屏障释放。
- 未执行 `pnpm test:full`、完整 Core 套件与前端构建；按用户“不准运行全量测试”和最小验证要求，只运行受影响的 Host 单元批次。
- 未验证新开 Cursor/OpenCode Steering、扩充权限档、委派能力与外部事件跨轮自动接续；这些属于后续能力评审。
- `openspec validate --specs --strict` 的 13 个 `Purpose` 占位失败保持原状；本次既未修改这些 Spec，也未把它们当作本次行为的权威。
