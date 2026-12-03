# Scenario coverage

| Requirement / Scenario | Host 验证入口 |
| --- | --- |
| 托管后台执行与驱动按原操作交接结算 / 活动 worker 持有同一操作的结算权 | `worker_owns_settlement_without_blocking_another_operation` |
| 托管后台执行与驱动按原操作交接结算 / worker 结算后驱动持有旧快照 | `worker_terminal_receipt_survives_a_stale_driver_snapshot` |
| 托管后台执行与驱动按原操作交接结算 / 无活动 worker 时原操作仍未结算 | `unsettled_operation_returns_to_driver_after_worker_exit` |

现有 `change-orchestration` Current 中的原操作恢复、慢 Git 和落后快照场景仍适用。三个 Proposed 测试已在托管 Host 测试组实际执行并通过；全组 24 通过、0 失败。执行命令及边界见 [verification.md](verification.md)。
