# Proposed Scenario coverage

此表记录本次拟议 Scenario 的验收入口。实际执行命令、结果与未验证范围见 [验证记录](validation.md)。

| Scenario | 验收入口 |
| --- | --- |
| 真正阻塞时补位或背压（MODIFIED） | 既有 `scheduling` 与 Host waiting 测试继续证明阻塞组补位、背压和 Human-only blocker 不撤销 Ready。本次以 `cargo test -p sdable-core --lib orchestration::` 与 Host `orchestration` 套件回归，未新增语义。 |
| 人工工作和来源 Session 接续（MODIFIED） | `human_start_tests` 覆盖 WorkRound 确认后登记临时名额、暂停/接管/重启保留、结算后按当前事实重算；Host `human_work::reconciliation_tests` 覆盖真实结束与迟到回执。仅回答不调用 HumanStart，不新增名额。 |
| 满额时主动推进和观察到恢复指向同一执行 | `advance_tests::a_full_work_limit_allocates_exactly_one_temporary_slot_and_releases_it_once`：3/3 常规 + 1 临时；重复命令、未知结果、迟到结算都只释放一次。`scheduling::work_count` 排除临时占位，`temporary_count` 以订阅未结算为界、按 Change 去重，接管后仍保留，`handover_keeps_the_temporary_slot_until_the_original_execution_settles` 与 `human_start_tests` 的接管断言共同证明。 |
| 从等待或托管外显式推进指定对象 | `advance_tests::outside_prepared_draft_is_included_and_started_under_one_receipt`（托管外 Draft 纳入并启动）、`initiative_advance_selects_one_member_and_keeps_its_waiting_position`（专项选成员、保留排位）、`advance_attaches_to_a_current_task_without_starting_again`（接入已有执行）。命令身份以 operation id 幂等。 |
| 纳入、推进与结算分别失败 | `advance_tests::an_ineligible_outside_object_waits_at_the_tail_without_being_admitted` 证明纳入后推进未获准留在队尾、原等待项保留位置；`queue_move_tests::moving_work_out_hands_over_the_current_task_and_the_original_settles_once` 证明移出接管后原操作仍只结算一次；`queue_move_tests::reconcile_keeps_an_explicitly_moved_object_waiting_until_it_is_consumed` 证明显式移动不被就绪观察撤销；`advance_tests::adopting_a_running_object_consumes_its_waiting_intent` 证明纳入成功后消费等待；未知结果保留临时占位由满额测试覆盖。Host `queue_command_failures_use_declared_scopes` 证明两个新命令失败走已登记错误作用域而不是 panic。 |
| 插入、调序和移出 | `queue_move_tests::waiting_anchor_inserts_and_reorders_while_a_stale_anchor_preserves_the_saved_order`（插锚点前、末尾追加、失效锚点不写入）、`initiative_leaves_and_returns_to_the_requested_position_after_reopen`（专项移出、重开、拖回第 2 位并清除移出决定）、`valid_top_level_objects_move_in_and_out_without_touching_unrelated_positions`。浏览器 `OrchestrationAdoption.browser.vitest.test.tsx` 覆盖四区、键盘后移、移出、拖放回执及失效锚点提示；Host `queue_command_failures_use_declared_scopes` 覆盖命令失败的结构化错误。 |
| 限定移动和在途操作 | Core `queue_move_tests::an_object_with_an_unsettled_advance_cannot_move_again` 拒绝在途移动；`OrchestrationQueueBoard` 浏览器用例验证无效拖放不提交、在途对象不可拖且按钮禁用、键盘与拖放使用同一命令回执。 |

## 范围说明

- 本次未新增持久表、字段或 payload 版本；`orchestration_queue_entries` 结构不变，`temporary` 与 `advancing` 都是运行时投影。
- `remove_orchestration_queue_object` 入口已删除，移出改由同一移动命令的 `outside` 目标承担，并补齐接管活动任务。
- 浏览器套件中另有两条与本 Change 无关的既有失败，记录在验证记录，未修改断言或跳过。
