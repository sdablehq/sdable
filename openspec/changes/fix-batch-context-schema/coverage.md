# Scenario coverage

| Proposed Scenario | 可执行验证 |
| --- | --- |
| Read several exact materials together | `agent_runtime::context_mcp_tests::batch_context_round_trips_through_stdio_mcp`；`agent_runtime::live_tests::codex_official_acp_reads_bound_context_material`（真实 Agent，需显式运行 ignored） |
| Invalid batch and retry | `agent_runtime::context_mcp_tests::batch_context_round_trips_through_stdio_mcp`：字符串编码项、现有非法参数和修正后重试 |
| Agent 按操作分支发现完整输入类型 | `agent_runtime::context_mcp_tests::batch_context_round_trips_through_stdio_mcp`：检查实际 tools/list 分支项类型及边界；真实 Codex ACP 生成声明及首次对象数组调用已核对，见 `evidence/live-codex-context.json` |

集成测试复用 `quality/cases/rust/desktop/agent_runtime/context_mcp_tests.rs` 与 `live_tests.rs` 的既有 owner；完整 Host 套件仍由已有 Catalog 入口管理。本次仅执行相关过滤测试，不改写 Current 或 Catalog 基线。发现、执行、通过与真实 Agent 证据分别记录于 `verification.md`。
