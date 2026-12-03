# Proposed Scenario coverage

Current 未推广；下表逐项映射本 Change 仍有效的 7 个 Scenario。执行层、结果和未通过项见 [verification.md](verification.md)，关联本身不代表测试执行。

| Capability / Requirement | Scenario | 证据 owner 与具体检查 |
| --- | --- | --- |
| agent-conversation / 历史与完成结果投影遵守同步执行边界 | 异步打开项目候选历史 | `session-failure-recovery-probe` → `assert_cold_material_read`：真实 Host 异步命令、真实 Git 目标、Provider 历史请求保持 pending |
| 同上 | 完成和幂等回读使用同一投影 | 同一探针的 `assert_completed_result_recovery`：两次已完成结果回读，保留原 Turn；`stored_turn_result` 与幂等提交消费者共享等待入口；未执行真实 Provider 重复提交 |
| 同上 | 投影失败保留终态 | 同一探针：关闭实际 Session owner 后完成结果投影失败，比较原关闭 errorId；重开后原 Turn 仍 Completed |
| error-reporting / 共享存储失效保留同一故障身份 | 同一关闭句柄经多个边界传播 | `project_handle/tests.rs::closed_failure_keeps_identity_through_command_transport_and_reopen_is_independent`；实际 `list_agent_events` 与命令诊断；真实 Codex ACP/MCP 探针的三次工具调用已断言，进程清理未确认 |
| 同上 | 独立关闭与新生命周期 | `closed_failure_keeps_identity_through_command_transport_and_reopen_is_independent`、`unwind_retirement_preserves_one_occurrence_without_inventing_the_panic_cause` |
| entity-read-projection / 自动读取失败后等待明确恢复触发 | 定时刷新持续失败 | `useAgentInteractions.vitest.test.ts`、`projectProjectionCollection.vitest.test.ts`、`applicationErrorReporting.vitest.test.ts`：定时器、无关事件、故障通知停止重试，旧事实保留 |
| 同上 | 明确恢复后成功或再次失败 | 同三份测试：相关 Session 变化、显式 fresh read、重新安装读取器恢复；再次失败重新暂停；在途请求与新需求保持原有归属 |

Runtime 验证入口：`quality/cases/rust/session_failure_recovery_probe.rs` 和 `quality/cases/rust/desktop/agent_runtime/host_failure_live_tests/session_failure_recovery.rs`。前者复用 opt-in Wry Host 探针，后者默认 ignored，需要真实 Codex ACP、凭据与网络；两者均使用合成临时项目，不触碰用户项目。

Current coverage 命令只读取 `openspec/specs/`：本次生成 2,313 项映射，三个受影响能力共 196 项，其中 34 项现有无绑定。未通过新增宽泛 Catalog 绑定、修改 Current 或消除历史缺口来制造本 Change 的覆盖结论。

## Retired by simplify-action-turn-lifecycle

The following original coverage entries are retained as historical evidence pointers only. Their automatic receipt worker/budget contract and dedicated probe were retired by simplify-action-turn-lifecycle; they are not current Proposed guarantees or executable test claims. Historical verification.md results are unchanged.

| Original Requirement | Original Scenario | Historical evidence pointer |
| --- | --- | --- |
| agent-conversation / 待处理回执自动恢复有界 | 一个失效存储包含多个 Session | `recovery/tests.rs::successful_retry_clears_only_that_work_and_closed_storage_stops_the_project`：250 个后续工作不会调用关闭依赖；真实 Host `assert_closed_once_then_reopen` 与 `assert_other_project_continues` |
| 同上 | 独立工作项恢复与耗尽 | `attempts_back_off_exhaust_once_and_preserve_failure_chain`、`backoff_starts_after_failure_completion`、`successful_retry_clears_only_that_work_and_closed_storage_stops_the_project`；既有原子回执结算测试 |
| 同上 | 重开项目恢复原待办 | `reopened_owner_resets_budget_but_unchanged_handle_does_not` 使用实际 SessionController 重开；Host 探针保留原 Turn 并恢复对账；既有回执幂等测试不生成第二事件 |
| 同上 | 恢复失败只在最终 owner 报告 | Budget 三次尝试保留 handling_failed 链；真实 Host 四轮对账只新增一次同源诊断；既有错误呈现与命令传输回归 |
