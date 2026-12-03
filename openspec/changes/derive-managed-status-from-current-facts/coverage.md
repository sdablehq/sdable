# Scenario coverage

32 个 delta Scenario（15 新增、17 修改/保留）映射如下。标识与邻近源码实际测试名称已逐项检查；映射不等于执行，运行证据见 [verification.md](verification.md)。

- H: `apps/desktop/host/src/commands/project/orchestration/driver_waiting_tests.rs`
- C: `crates/sdable-core/src/orchestration/human_start_tests.rs`
- A: `apps/desktop/host/src/commands/project/orchestration/driver/acceptance_tests.rs`
- D: `apps/desktop/host/src/commands/project/orchestration/driver_admission_tests.rs`
- B: `apps/desktop/src/features/orchestration/OrchestrationControls.browser.vitest.test.tsx`
- T: `crates/sdable-core/src/orchestration/tests.rs`

| Scenario | 文件 | 测试 |
|---|---|---|
| 启动失败后人工成功推进 | H | `human_waits_and_failed_operations_follow_current_domain_facts` |
| 人工工作结束重新观察 | C | `ended_human_work_reconciles_current_wait_without_new_managed_play` |
| 原操作失败仍适用 | A | `acceptance_admission_rechecks_committed_human_gate_and_revision` |
| 未知操作保留原身份 | D | `unsettled_operation_returns_to_driver_after_worker_exit` |
| 当前诊断与历史失败独立 | B | `人工恢复后事件回读清除当前等待，旧失败仅保留历史且空闲不重复读取` |
| 原入口重试产生新结果 | B | `人工恢复后事件回读清除当前等待，旧失败仅保留历史且空闲不重复读取` |
| 验收恢复只通过原 owner | B | `标题失败保留任务，刷新回读真实标题及原验收处理入口` |
| 最早等待项不阻挡后续健康任务 | H | `unchanged_blocked_ready_does_not_starve_later_work_or_repeat_observation` |
| 慢资格检查期间新增人工事项 | A | `acceptance_admission_rechecks_committed_human_gate_and_revision` |
| 连续提交与读取竞争 | B | `读取期间连续通知合并回读，旧响应不覆盖新事实` |
| 同 revision 解除人工事项 | A | `acceptance_admission_rechecks_committed_human_gate_and_revision` |
| 空闲状态无周期读取 | B | `人工恢复后事件回读清除当前等待，旧失败仅保留历史且空闲不重复读取` |
| 暂停和重启仍可核对状态 | H | `grouping_follows_persisted_round_control_across_gaps_and_reopen` |
| 阻塞后补位 | T | `draft_openspec_blocked_settlement_refills_only_if_blocked_capacity_allows` |
| 阻塞组满后的背压 | T | `two_full_groups_keep_backpressure_and_capacity_rejects_shrink` |
| 操作结果未知不能释放名额 | T | `unknown_keeps_capacity_restart_pauses_and_handover_cannot_revive_marker` |
| 任务完成后释放 | T | `handover_waits_for_original_operation_but_never_counts_later_manual_work` |
| 人工启动超过自动工作名额 | C | `human_start_is_idempotent_independent_capacity_and_preserves_wait` |
| 临时名额结束恢复原事实 | C | `ended_human_work_reconciles_current_wait_without_new_managed_play` |
| 阻塞任务获得人工启动名额 | C | `human_start_is_idempotent_independent_capacity_and_preserves_wait` |
| 临时名额与自动名额分开统计 | C | `human_start_survives_reopen_and_does_not_reserve_an_automatic_slot` |
| 重复启动幂等 | C | `concurrent_play_records_one_operation_per_change` |
| 循环结束恢复原事实 | C | `ended_human_work_reconciles_current_wait_without_new_managed_play` |
| 托管暂停或接管不取消人工启动 | C | `human_start_is_idempotent_independent_capacity_and_preserves_wait` |
| 重启保留待继续名额 | C | `human_start_survives_reopen_and_does_not_reserve_an_automatic_slot` |
| 非托管或已在工作组的任务不创建临时名额 | C | `unmanaged_and_work_group_changes_do_not_get_temporary_capacity` |
| 查看和操作任务 | B | `标题失败保留任务，刷新回读真实标题及原验收处理入口` |
| 当前队列与按需详情 | B | `人工恢复后事件回读清除当前等待，旧失败仅保留历史且空闲不重复读取` |
| 按设置行编辑容量 | B | `容量按设置行展示，改回或取消收起操作，确认后回读` |
| 容量保存失败 | B | `容量非法、低于占用及保存失败保留草稿；关闭返回焦点且不提交` |
| 弹窗内容和标题可恢复读取 | B | `标题失败保留任务，刷新回读真实标题及原验收处理入口` |
| 窄窗口与键盘操作 | B | `窄窗口、减少动态效果及主题大字号长列表保持可操作，Escape 恢复焦点` |

原入口重试场景的浏览器覆盖证明历史与当前投影隔离；Draft 活动判断直接复用 startup owner 的 `plan_activity`，不新增最新失败选择器。Host 同 revision gate 用例通过真实 Session 提交、回答、资格选择和 authority admission 验证；不是 mock gate。暂停/重启为持久仓库重开与观察，不是原生 App 进程重启。无原生 App 或真实 Agent 端到端证据，保留为验收范围限制。
