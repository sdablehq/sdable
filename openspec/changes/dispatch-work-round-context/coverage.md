## 拟议场景与证据

| Scenario | 执行用例 |
| --- | --- |
| 首轮及首次评审 | Core · `round_dispatch_repeats_saved_decisions_for_both_roles_after_an_interruption` |
| 跨轮次工作与决定恢复 | Core · `round_dispatch_repeats_saved_decisions_for_both_roles_after_an_interruption`、`round_dispatch_uses_original_report_and_formal_result_across_a_reportless_round`、`running_definition_intent_confirmation_and_projection_survive_sqlite_reload` |
| 复审比较精确材料 | Core · `round_dispatch_uses_original_report_and_formal_result_across_a_reportless_round`、`review_admission_write_failure_rolls_back_session_and_review_before_retry` |
| 角色接单与内部恢复隔离 | Core · `round_dispatch_uses_original_report_and_formal_result_across_a_reportless_round`（首 Turn 写入失败回滚、重试接纳及进程重开时读取交接状态）；Host · 两个角色的首次派发入口及 Provider 帧回归 |
| 角色和重试隔离 | Core · `round_dispatch_repeats_saved_decisions_for_both_roles_after_an_interruption`；Host · `provider_receives_one_formal_result_and_the_same_round_on_retry` |
| 旧 Project 升级并恢复读取 | Core · `v58_review_survives_rollback_retry_and_reopen_without_invented_heads`、`legacy_v57_confirmation_survives_failed_upgrade_and_reopen`、`migrated_versions_and_links_survive_retry_and_session_deletion` |

Host 帧用例检查真实 ACP 编码器产生的消息块。它不产生真实 Agent 运行记录。仓库 `quality/run-test-plan.ts coverage` 输出 Current 的 Scenario 映射，本表对应此次 delta。
