# 冷恢复沿用最后一个持久 Turn 的权限

日期：2026-10-17。基线：`bc21bc5dbe40a99d121bd7f6d373b865060c5302`。隔离分支：`codex/restore-session-history-permission`。本记录保留最初工程修复和验证结果。用户随后要求直接合并并局部推广 Current；本次 Current 范围及未完成验证见推广记录。这不代表原生 App、Human Accept 或发布。

## 问题与最小修复

| 现象与触发条件 | 根因及证据 | 责任边界 |
| --- | --- | --- |
| App 重启后打开已有 Session，随后以原权限续聊，可能进入不必要的 ACP normal close 并返回 owner retained。 | Core Turn 已保存权限；`AcpHost::read_history` 缺少内存 Session 记录时固定选择 `requestApproval`。后续 Turn 携带不同的真实权限时，既有连接获取规则要求先关闭旧进程。 | `SessionController::read_agent_history` 读取持久快照，runtime 透传，ACP Host 仅在没有内存记录时采用。normal close 与唯一写入者规则不变。 |

读取最后一个 Turn 复用 Core 的 `turns_for_session`，按 `started_at_ms`、Turn ID 的既有顺序选取，不筛选成功结果。最后一个失败或中断 Turn 仍携带最后接纳的权限选择。缺少 Turn 或最后一个 Turn 没有权限字段时保留 `requestApproval`；不从更早 Turn 猜测。已有内存 Session 记录优先。Core 锁在 Provider 启动前释放，历史与 Turn 的互斥沿用现有 lease。

后续 Turn 仍以自己的权限快照执行；显式切换权限时仍遵守原有连接替换与唯一写入者规则。没有增加数据库字段或迁移。Claude 关闭、normal close 超时和错误投影不在本次范围。

## Spec 与回归映射

扩展 `agent-conversation / ACP 历史读取独立于 Turn 执行` 的既有 delta。严格校验还发现同一 Change 的 `agent-connection` MODIFIED Requirement 漏继承三个 Current 恢复场景；按 Current 原文补齐，未修改其语义。

| Scenario | 实现验证入口 |
| --- | --- |
| 冷恢复沿用最后一个持久 Turn 的权限 | `acp_history::permission_tests::cold_history_uses_latest_persisted_permission_and_retries_same_identity`：SQLite 落盘后重新注册 Store，最后一个失败/中断 Turn、时间及 ID 排序、首次失败和原身份重试。 |
| 历史恢复与同权限续聊复用连接 | `acp_history::permission_tests::history_reuses_live_permission_and_same_permission_turn_connection`：已有内存权限、同权限续聊不关闭连接、显式切换权限；既有真实 `real_codex_restart_loads_history_and_continues_bound_session` 改经 SessionController 冷恢复 `approveForMe`，验证同一连接继续。 |
| 旧 Turn 没有权限快照 | `acp_history::permission_tests::cold_history_without_last_turn_permission_keeps_legacy_default`：无 Turn，以及更早 Turn 有权限但最后一个 Turn 无字段。 |

新测试在 ACP history owner 附近由 Rust 原生模块发现；真实 Codex 路径继续位于 `quality/`，加入既有 `codex-live` Definition，其 Provider 调用预算覆盖新增两次 Prompt。调用签名变更同步适配原有历史、输入回放和上下文准备测试。映射不表示测试已执行。

## 实现阶段验证结果（局部推广前）

所有构建产物隔离在 `.test-results/cold-history-permission/`。使用仓库现有 `application-build-context.ts --env test`，Node 依赖与运行时资源从相同基线的现有安装只读复用。

| 检查 | 实际结果 |
| --- | --- |
| `cargo check --offline --manifest-path apps/desktop/host/Cargo.toml --lib --no-default-features` | 通过；保留既有 unused/dead-code 警告。 |
| `cargo test --offline --manifest-path apps/desktop/host/Cargo.toml --lib acp_history::permission_tests --no-default-features -- --nocapture` | 编译失败，测试未执行。修正本次新增夹具的 TurnId 格式化后，剩余 29 条错误均来自下列未修改的基线测试文件。 |
| 真实 Codex 冷恢复与同权限续聊 | 未执行；依赖同一 Host 测试目标，受编译阻塞。 |
| OpenSpec strict | `delegate-conversation-history-to-agents` valid，零诊断。 |
| Proposed coverage | 139/139 个实际 Scenario 均有精确地址映射。本次新增 3 个场景及补继承 3 个场景的 Definition 引用均有效。 |
| active Proposed 的 Definition 引用有效性 | 仍有 110 处失效引用，涉及 `agent-adapters`、`module-errors`、`session-runtime`、`styles`；与 HEAD 基线逐项一致，本次没有新增。 |
| Catalog 定义验证 | `validateDefinitions` 零诊断。 |
| Current coverage 投影 | `node quality/run-test-plan.ts coverage` 退出 0；只表示投影成功，不代表所有 Current Scenario 已有绑定或已执行。 |
| 文件规模、修改文件 Rust 格式、Git 差异 | 通过。 |

最初两次构建分别缺少隔离工作区的打包运行时资源与 npm registry 脚本，补齐只读构建输入后已消除；这些环境准备失败不计为测试执行。

## 阻塞问题与范围

本次必要回归被已有测试接口不一致阻断。七个文件与基线完全相同；未为形成通过结果跳过测试、修改断言或关闭模块。仅进行了判断阻塞所需的编译及调用位置核对，未延伸调查或修复。

- `quality/cases/rust/desktop/agents/catalog/metadata_tests.rs`、`apps/desktop/host/src/agents/tests.rs`、`commands/agent_availability/tests.rs`、`commands/agent_connection_projection/tests.rs`：既有测试构造缺少 `diagnostic` 字段。
- `apps/desktop/host/src/commands/acceptance_preflight/tests/diagnostics.rs`：仍调用不存在的 `validate_accept_openspec`。
- `apps/desktop/host/src/commands/startup_execution/tests.rs`、`startup_execution/live_agent_tests.rs`：提供的 future 返回类型与 `inspect_components` 当前签名不符。

Human 于 2026-10-17 最初选择等待基线修复；随后要求合并并推广，并在再次确认基线尚未修复后明确指示「直接合并，基线修复你不管」。本轮据此保留上述编译失败及未执行验证，使用已完成的生产编译、Spec、coverage、Catalog 与格式检查收束工程提交。没有修复、跳过或改写这七个基线测试文件，也没有将 Host 回归或真实 Codex 路径记为通过。本次只推广三个权限场景；其他历史治理差量、原生 App、Ready、Human Accept 与发布保持各自边界。
