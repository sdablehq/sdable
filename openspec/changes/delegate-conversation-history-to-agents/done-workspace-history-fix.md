# Session 历史读取与执行工作区存续解耦

日期：2026-10-13。修复位于隔离分支 `codex/done-session-history`，基线 `bf77eada0`。本记录属于现有 Change 的工程诊断和验证；不推广剩余 Proposed、不代表原生 UI 验收或发布。

## 有边界的问题归集

| 现象与触发条件 | 证据与根因 | 责任与影响范围 |
| --- | --- | --- |
| Done Change 打开讨论页，`list_agent_events` 返回 30136，诊断为 `Provider Session Workspace is unavailable` | Accept 的 `CleanupWorktree` 正常删除执行目录，Session 保留原 Provider ID 和工作区路由；Host 在请求 Provider 之前使用 `cwd.is_dir()` 拒绝历史恢复。本机只读查询观察到 Done、removed 与仍绑定原工作区的 Codex Session。 | `commands/session_context.rs` 的历史读取入口。相同检查也影响其他仍保留原绑定、但目录已回收的 Session；与读取页签和 Turn 发送门禁分别归属。 |

该拒绝发生在 Provider 读取之前，不能据此断言 Agent 正文丢失。现有 Core 治理事实和 Agent 正文的所有权保持不变。

## Spec、复用与最小修复

复用 Current `ready-acceptance / Human Accept 明确且可恢复 / Accept 关闭所属 Session 后进入 Done` 的历史可读要求。在本 Change 的 `ACP 历史读取独立于 Turn 执行` 中明确 Session 历史读取独立于所属 Change 的当前阶段和执行工作区存续，补充“执行工作区回收后读取原 Agent 历史”场景，同步 design 和 coverage。已有错误处理、显式重试及新 Turn 执行检查直接复用，本次不新增这些机制。

[ACP 会话协议](https://agentclientprotocol.com/protocol/v1/session-setup) 规定按已协商能力、原会话身份和工作目录调用 `session/load`，普通历史来自 Agent 重放。Agent 进程的启动目录与 Session 的 `cwd` 已由现有 Host 分别承载。本次沿用这些边界，仅删除 Host 的目录存在性提前拒绝；实际 Provider 拒绝仍沿原结构化错误与显式重试投影。未增加本地正文存储、替代 Session、工作区改绑或目录重建。

回归复用现有 ACP 测试、历史缓存和 Provider 路由测试。真实 Codex 用例复用现有 roundtrip 助手，在独立执行目录产生合成对话，回收目录后以同一 Provider ID 和原路径冷启动读取。新用例接入既有 `codex-live` Catalog，Provider 调用预算由 1 调整为 2。

## 实际验证

构建使用 `tooling/build/src/application-build-context.ts --env test run cargo test --manifest-path apps/desktop/host/Cargo.toml acp_history::tests --no-default-features -- --nocapture`；`CARGO_TARGET_DIR` 指向隔离工作区的 `.test-results/done-session-history/target`。只格式化本次三个 Rust 文件，未运行全仓格式化。

| 检查 | 实际结果与边界 |
| --- | --- |
| Host 编译及 `agent_runtime::acp_history::tests` | 编译成功，6 passed；包含回收目录后 Provider 首次失败、显式重试、原身份与原路径保留、目录不重建。 |
| `agent_runtime::session_controller::history::tests` | 11 passed、1 ignored。忽略项需要私有回放与一次性 Core 备份，不算通过。覆盖并发、缓存代次、已观测内容保留及完整诊断。 |
| `commands::agent_provider_route::tests` | 9 passed。完整绑定、部分身份、unknown 与禁止替代 `session/new` 的语义保留。 |
| `done_stage_does_not_mask_a_bound_provider_workspace_mismatch` | 1 passed。Done 后发送新 Turn 仍拒绝工作区改绑。 |
| `real_codex_reads_history_after_workspace_cleanup --ignored --exact --nocapture` | 1 passed，11.65 秒。已安装 Codex ACP 以原 Provider Session 重放 2 条消息；校验原 user 文本、Core 输入锚点及 assistant token，已回收目录保持不存在。 |
| `real_codex_restart_loads_history_and_continues_bound_session --ignored --exact --nocapture` | 1 passed，29.70 秒。工作区存在时，原 roundtrip 路径仍能冷启动重放，并在同一 Provider Session 继续对话、回忆原 token。 |
| OpenSpec strict | `delegate-conversation-history-to-agents` valid。 |
| Proposed Scenario coverage | 135 个实际 Proposed Scenario 均有 coverage 表精确地址映射；本次新增场景的 `core`、`codex-live` 引用有效。全表引用有效性检查存在下述既有失败。 |
| Catalog 定义验证 | `validateDefinitions` 返回零诊断；新 live 步骤由既有 Catalog 承载。 |
| Rust 格式与 Git 差异 | 本次三个 Rust 文件 `rustfmt --check` 通过；`git diff --check` 通过。 |

定向测试直接运行上述编译所得的 `sdable_desktop_lib-9342cdc27d0d1dc2`。实际 Codex 测试使用独立合成会话；没有恢复、改写或导出用户已有会话。没有运行完整 Core/Host/前端构建套件，未重建安装 App，也未实际点击原生 Done Discussion 页面。真实 Agent 协议证据不代替原生 UI、Human Accept 或发布证明。

## 已存在且不属于本次修复的问题

`quality/cases/contracts/test-catalog.test.ts` 实际为 7 passed、1 failed。失败位于 Catalog 的 Current Scenario 快照一致性：基线缺少 `project-management` 的“再次显示 Projects 恢复现有窄窗口”“窗口调整失败可恢复且结果属于当前页面”“首次进入 Board 按内容与桌面可用范围展开主窗口”三个 Requirement。与 `HEAD` 对比确认本次没有修改 `scenarioBasis`；本次变动只有 Codex live 步骤和预算。全局覆盖投影有 1632 个 Current Scenario、47 个未绑定条目，这些既有缺口未由本次修改产生。

补充 coverage 引用有效性检查失败：当前 135 个 Proposed Scenario 的既有映射中，有 112 处引用指向已不在 Catalog 的 `agent-adapters`、`module-errors`、`session-runtime`、`styles`。与基线 `HEAD` 的 coverage 和 Catalog 对比，基线同为 112 处，本次没有新增或移除这些失效引用；本次新增场景引用有效。此记录保留失败，不宣称全表测试引用已通过验证。

上述既有问题不影响此次 ACP 历史恢复的编译、协议验证或新步骤的定义校验，按当前授权范围保留并报告，不补改无关 Current、覆盖关系或测试断言。编译输出的既有 unused 警告同样未扩展处理。
