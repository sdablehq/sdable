# Scenario coverage

| Scenario | Executable evidence |
| --- | --- |
| change-definition/initiative-checks · 并行叶子 | Host `commands::initiative_plan::tests::final_branch_composition_passes_two_independent_leaves` 通过 `checks::evaluate_with` 对两个无共同后继的叶子执行最终合成并断言 `status=passed`、两名成员通过；`checks_bind_the_requested_version_and_report_merge_conflicts` 对同一条款的并行修改断言 `status=conflict`、`stage`、`capability`、`requirement` 与两支冲突成员。检查在 `confirm` 中经 `checks::require_passed` 才继续；Core `whole_graph_results_persist_and_reuse_matching_bases` 证明结果、进度与依据持久化。 |
| change-definition/initiative-checks · 重新打开或编辑 | Core `whole_graph_results_persist_and_reuse_matching_bases` 证明同 fingerprint 去重与依据复用；每个成员的检查 basis 现由**有效图祖先引用 + 准入 basis**共同派生，冲突成员不复用旧通过结果。Core `resubmitting_a_predecessor_drops_stale_successor_bases` 与前序重提重检 Host 测试证明：前序 Plan 重提后不再继承后继旧 basis，新版本合成在该后继上失败时其 `status=conflict`、`reused=false`。Core `predecessor_reading_is_bound_to_the_requested_candidate_version` 与 Host `checks_bind_the_requested_version_and_report_merge_conflicts` 证明旧版本仍按该版本检查。 |
| change-definition/project-plans · 依赖前序新规范的专项成员 | Host `commands::predecessor_sync::tests::member_baseline_resolves_a_predecessor_requirement_for_the_submission`：B 对 A 新增 Requirement 的 MODIFIED 差量在 A 的确切基线上通过隔离校验与归档；缺少 A 时返回“target spec does not exist”。Host `initiative_member_fields_are_paired_and_sdable_only` 与 `initiative_member_submission_is_limited_to_the_sdable_workflow` 覆盖 `initiativePlanId`/`directPredecessors` 的解析与工作流限制。Core `member_submission_commits_the_plan_member_and_basis_together`：Plan 版本、专项成员、直接前序和 `InitiativeMemberBasis` 在同一事务提交；缺少前序时 Plan 版本与成员均未产生，已有成功版本继续可读，重放返回原版本；`member_bases` 将准入依据带入后续版本。 |
| initiative/confirmation · 确认与重放 | Core `confirmation_records_members_mappings_and_replays`：一次确认回读同一专项、Plan 映射到的新 Change、已有 Change 成员、来源指纹和确认版本；同一 command 重放返回原结果且不追加版本；修订确认追加新版本并保留映射身份。Host `confirmation_resolution_handles_new_plans_abandonment_mappings_and_conflicts` 与 `create_member_drafts_with_creates_one_draft_for_each_new_plan` 覆盖 Host 对每个新 Plan 只创建一个 Draft、已有 Change 保持身份、修订复用映射；`real_draft_creation_creates_and_replays_one_member_change` 通过真实 `create_change_in_project` 创建并重放一个成员 Draft（`create_change_result` 的 RegistryState 包装未执行）。Core `plan_confirmation_can_navigate_to_its_pending_or_accepted_initiative` 证明计划确认投影可取得待审草稿或已确认专项关联。 |
| initiative/confirmation · 旧单项入口 | Core `individually_confirmed_plan_members_block_group_confirmation` 证明已被单项确认的 Plan 使组建返回 `initiative-member-conflict`；Host `confirmation_resolution_handles_new_plans_abandonment_mappings_and_conflicts` 验证同一冲突发生在 Host 解析阶段。Core `abandoned_plan_members_leave_the_confirmed_graph` 与 Host 解析测试证明已放弃的待审 Plan 离开生效图，其余成员按自身资格继续，且检查使用同一 `skipped` 集合。导航关联由 `project_plan_confirmation::projection` 的 `initiative` 字段暴露；仓库仍无前端 initiative 入口，界面跳转未在真实 App 中观察。 |
| initiative/membership · 编辑成员与图 | Core `graph_edits_validate_endpoints_and_only_change_the_relation`：完整图写入和更名成功；缺失端点与环分别返回具体依据；移出成员只释放专项归属，Change 阶段不变。 |
| initiative/membership · 并发纳入 | Core `concurrent_admission_admits_one_initiative_and_reports_the_existing_one`：两个活动专项并发纳入同一 Change 时恰好一个成功，另一个返回已有专项身份；释放归属后可重新纳入（同文件 `an_active_change_belongs_to_only_one_initiative`）。 |
| initiative/abandonment · 仅放弃 | Core `abandoning_without_cleanup_keeps_the_graph_and_releases_ownership`：保存放弃事实，保留 `initiative_members` 图，释放归属，Change 保持原阶段，后续写入被拒绝。放弃不再维护第二份 `abandoned_graph_json`。 |
| initiative/abandonment · 放弃并删除未开工 Change | Core `abandonment_cleanup_reports_eligibility_and_resumes_the_original_request`：确认清单中的未开工 Draft 标为 `pending`，已开工成员标为 `retained`，逐项结果持久化；同一 command 重放返回原结果。Core `unavailable_cleanup_targets_are_retained_with_a_reason` 覆盖不可用目标。Host `cleanup_retry_settles_a_committed_delete_from_the_cancelled_stage` 证明删除已提交但结果未记录时，重试从 `Cancelled` 终态结算为 `deleted`；`cleanup_retryable` 让 `failed` 项在同一原请求重试中再次处理。真实 App 的 Delete 执行未运行。 |

## Executed checks

- OpenSpec strict：`node apps/desktop/.runtime/openspec/package/bin/openspec.js validate 3-aeb2f5c517ca --strict` 返回 `Change '3-aeb2f5c517ca' is valid`。
- Core targeted：`cargo test -p sdable-core --lib initiative_plan` 执行 29 个测试，全部通过。
- Host unit targeted：`real_draft_creation_creates_and_replays_one_member_change` 通过真实 `create_change_in_project` 创建并重放成员 Draft；`cargo test --manifest-path apps/desktop/host/Cargo.toml --no-default-features 'initiative_plan::tests::'` 执行 12 项（9 通过、3 个运行时忽略）；`'project_plan_submission::tests::'` 执行 7 项全部通过。
- Host ignored：`initiative_plan::tests::final_branch_composition_passes_two_independent_leaves`、`checks_bind_the_requested_version_and_report_merge_conflicts` 与 `resubmitting_a_predecessor_forces_the_successor_to_recheck` 使用 `apps/desktop/.runtime` 与显式 Node 执行；`predecessor_sync::tests` 5 项在共享基线与 `read_baseline_members` 重构后复跑。
- Host test target：`cargo check --manifest-path apps/desktop/host/Cargo.toml --no-default-features --tests` 通过。
- Scenario coverage projection：`node quality/run-test-plan.ts coverage` 完成；矩阵只投影 Current Spec Scenarios，本 Change 的五个能力仍是 proposed delta，因此矩阵不列出本 Change 的 Scenario。

## Known limits

- 完整 Core/Host 套件、前端构建和真实 App 内的确认/放弃/导航未执行；Host 的 Delete 循环、passed 门禁与计划确认投影通过单元/集成测试或编译验证，未在真实界面观察。
- 专项确认创建成员 Draft 与 Plan→Change 映射，但不绑定定义材料；与冻结设计“新 Plan 各建一个 Draft”一致，材料化仍在既有 Plan 路径。
