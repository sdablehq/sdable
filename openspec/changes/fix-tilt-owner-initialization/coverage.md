# Scenario coverage

本表绑定 Proposed delta；Current 场景及 Catalog 保持原状。

| Requirement / Scenario | 可执行验证 |
| --- | --- |
| Tilt 执行 Attempt 依赖图 / 准备失败与恢复 | workspace_tilt::tests::live_tilt_failure_preserves_independent_branch_and_blocks_consumer；受管准备与恢复既有回归 |
| Tilt 执行 Attempt 依赖图 / 独立分支 | workspace_tilt::tests::live_tilt_failure_preserves_independent_branch_and_blocks_consumer |
| Tilt 执行 Attempt 依赖图 / 多 Attempt 隔离 | workspace_tilt::tests::live_tilt_two_attempts_isolate_ports_logs_and_cleanup |
| Tilt 执行 Attempt 依赖图 / 首次启动由编排确定运行目录 | workspace_tilt::startup_tests::first_start_and_failed_process_retry_allocate_valid_owner_generations；既有 Preview 启停 live smoke 改用空目录输入 |
| Tilt 执行 Attempt 依赖图 / 首次启动失败后显式重试 | 同上；workspace_tilt::tests::unknown_prior_owner_blocks_new_orchestration_without_replay；workspace_tilt::ownership::tests |

相邻 Current 回归：managed-json-persistence 的「Tilt 启动中断保留可判定记录」，workspace-runtime 的显式重试与回收场景；沿用既有 owner、launch 与 cleanup 测试。
新增测试使用真实 ManagedJson、冻结发布、启动 gate 和失败子进程；它不声称真实 Tilt Service 已就绪。实际执行 16 项普通回归及 live_preview_stop_start_reuses_workspace_and_releases_supervisor；其余 3 项 ignored live test 未执行。具体命令与证据边界见 [verification.md](verification.md)，映射不等于执行。

## 交付设计同步边界

2026-10-06 仅同步共享 Requirement 的 Tilt 缺失准入条款，使其与 [受管交付 delta](../deliver-managed-components/specs/workspace-runtime/spec.md) 一致。缺失返回未就绪、显式安装及安装后重试由该交付 Change 拥有，仍为 Proposed；本 Change 既有实现和验证只证明目录初始化、运行代际与恢复，不证明新增安装行为。Current 推广须合并双方完整 Requirement 与 Scenario，不能覆盖另一方的差量。
