# Scenario coverage

> 2026-10-18 MCP 衔接已按 [Current 工具结果](../../specs/agent-tool-access/spec.md)、[Current 错误报告](../../specs/error-reporting/spec.md)、[Current Ready](../../specs/ready-acceptance/spec.md)及 [Current Evidence](../../specs/trusted-evidence-candidate-gate/spec.md)收敛。实际执行、保留失败及 Provider/原生未验证范围见本次实施记录；下文旧验证仍只覆盖原阶段，不代表本 Change 其余差量已推广或全部 Catalog 通过。

本表是 Proposed 的实现与验证映射。实际执行命令、结果、首次失败和未验证边界见 verification.md（内部记录未随公开源码发布）；测试存在、编译或映射不等于执行通过。Current 的 Catalog 基线不由本 Change 改写。

| Proposed Scenario | 实际测试 / 责任路径 |
| --- | --- |
| 同一 Change 由不同工作会话请求复核 | Ready：`reused_objective_keeps_each_actual_requester_and_retry_keeps_original_source`；接纳：`review_admission_keeps_actual_workers_and_identities_after_retry_and_sql_reopen` |
| 异步派发保留接纳来源 | 接纳同上；Host `ready_request::handle` 的异步闭包携带已持久 ReadyRequest，`review_before_ready` 接收同一回执；真实完整 Ready 派发另列未验证 |
| 重复提交和重开保持原请求者 | Ready：`submission_retry_query_and_terminal_result_are_durable`；`reused_objective_keeps_each_actual_requester_and_retry_keeps_original_source` |
| 同一请求的创建回执被重试 | Review：`review_request_identity_is_immutable_and_duplicate_begin_preserves_outcome`；接纳：`review_admission_keeps_actual_workers_and_identities_after_retry_and_sql_reopen`；`review_admission_rejects_stopped_change_then_resumes_without_rebinding_history` |
| reviewer 接纳提交失败后恢复 | 接纳：`review_admission_write_failure_rolls_back_session_and_review_before_retry` |
| 停止先于复核 Turn 登记完成 | 登记：`reviewer_turn_registration_obeys_stop_fence_and_persisted_await_run`；实际生产登记、Stop fence、AwaitRun、恢复及普通 worker 路径 |
| 展示关联不授予委派控制 | 投影：`repeated_projection_keeps_multiple_workers_rounds_and_authoritative_outcomes`；能力：`persisted_session_identity_selects_context_tools_and_permission_ceiling`；既有 delegation 测试 |
| 多工作会话的多轮复核稳定分组 | 投影同上；SQL：`sql_navigation_joins_actual_ready_requester_and_preserves_settled_status_on_reopen`；浏览器：`two workers keep their review rounds under the actual requester` |
| 首次展开之后保持手动折叠 | 浏览器：`first expansion, manual collapse, and ten item pagination remain shared`；`first child expands current parent once and manual collapse survives activity` |
| 复核与委派共用有界分页 | 浏览器：`first expansion, manual collapse, and ten item pagination remain shared`；`children stay in creation order and reveal ten per batch` |
| 打开复核详情并返回工作现场 | 浏览器：`review detail is read-only and returning keeps the worker draft, attachment, and scroll`；既有 child detail 用例 |
| 历史复核来源未知或正文不可恢复 | 投影：`pending_and_unknown_reviews_remain_visible_without_exposing_connection_scaffolding`；浏览器：`historical reviewer without a source remains readable but has no composer` |
| 会话默认选择与复核结果保持独立 | 契约：`Evidence reviewers never become the default writable discussion`；SQL 状态用例；浏览器多 worker 用例 |
| 子任务不能提前提交整个 Change 的 Ready | Ready Host：`delegated_ready_catalog_and_host_admission_share_query_only_access` |
| 子任务仍可查询历史 Ready 回执 | Ready Host：`delegated_historical_status_and_root_submit_remain_available`；Ready：`stopped_objective_can_query_receipt_but_cannot_dispatch_new_work` |
| 历史来源不在可见顶层工作会话 | 投影：`absent_or_foreign_requesters_do_not_guess_and_archival_does_not_reassign_history`；浏览器：`unknown, child, and archived requesters retain top-level read-only entries` |
| 旧请求和复核转换后保持可读 | 迁移：`three_to_four_preserves_payloads_unknown_origins_and_real_work_readback`；`three_to_four_publication_and_restore_keep_history_and_do_not_repeat_on_reopen`；历史多步生产者用例 |
| 转换失败不留下部分版本 | 迁移：`three_to_four_failure_keeps_payload_and_version_then_retries_from_three`；`three_to_four_refuses_unknown_or_conflicting_source_without_partial_fields` |
| reviewer 提交合法结果 | 上报：`bound_reviewer_submission_is_durable_idempotent_and_conflicts_are_rejected`；真实 Provider：`codex_reviewer_submits_bound_result_through_real_mcp`（真实 MCP 上报与持久消费，非完整原生 Ready） |
| 重复上报与冲突上报 | Review：`accepted_conclusions_retry_without_rewriting_and_conflicts_or_stale_input_fail`；上报：`submission_write_failure_rolls_back_verdict_and_admission_then_retries` |
| 越权身份或过期材料提交 | 上报：`submission_rejects_unbound_callers_stale_material_and_stopped_objectives`；`submission_rejects_a_stopped_change_and_allows_resumption`；`submission_arguments_and_bridge_cannot_choose_review_identity` |
| 回复没有上报不能形成复核结论 | 消费：`a_completed_provider_turn_without_a_formal_result_fails_instead_of_requesting_evidence、provider_failure_reaches_ready_without_becoming_a_semantic_rejection`；生产代码及 Prompt 的旧解析入口零残留审查 |
| 已接纳上报后传输中断 | 消费：`persisted_verdicts_survive_transport_failure_and_keep_the_exact_review_reference、changed_material_rejects_a_saved_result_but_keeps_its_historical_verdict`；Review 幂等与失败保留用例 |
| 三类会话获得一致的上下文与工具 | 能力：`persisted_session_identity_selects_context_tools_and_permission_ceiling`；生产装配 `agent_turn_tools` / `agent_turn_execution` 共用声明 |
| 直接调用不能绕过能力声明 | Ready Host 拒绝用例；上报身份用例；稳定错误投影断言；`subagents::create_subagent` 使用同一能力准入 |
| 充分且可读的证明 | Review：`independent_assessment_admits_without_forging_observation_provenance`；上报成功及持久消费用例 |
| 不充分或不可读的证明 | Review：`joint_evidence_rework_rejection_and_fresh_review_keep_exact_basis`；缺口消费用例 |
| 复核输入变化或中断 | Review：`rejection_interruption_incomplete_verdict_and_material_drift_never_admit`；消费：`persisted_verdicts_survive_transport_failure_and_keep_the_exact_review_reference、changed_material_rejects_a_saved_result_but_keeps_its_historical_verdict` |

## 测试位置

- Ready：`crates/sdable-core/src/action/ready_request/tests.rs`
- Review：`crates/sdable-core/src/evidence/review/tests.rs`
- 接纳：`crates/sdable-core/src/authority/repository/evidence_review/tests.rs`
- SQL：`crates/sdable-core/src/work_storage/review_sessions/tests.rs`
- 迁移：`crates/sdable-core/src/storage_compatibility/project_layout_v4/tests.rs`
- 投影：`src-tauri/src/commands/evidence_review_projection/tests.rs`
- Ready Host：`src-tauri/src/commands/ready_request/tests.rs`
- 上报：`src-tauri/src/commands/evidence_review_submission/tests.rs`
- 登记：`src-tauri/src/commands/agent_turn_registration_tests.rs`
- 消费：`src-tauri/src/commands/evidence_review/result_tests.rs`
- 真实 Provider：`quality/cases/rust/desktop/commands/evidence_review_submission_live.rs`
- 能力：`src-tauri/src/agent_runtime/capabilities/session_profile/tests.rs`
- 浏览器：`quality/cases/preview/evidence-review-rail.spec.ts`、`subagent-rail.spec.ts`、`subagent-detail.spec.ts`
- 契约：`quality/cases/contracts/session-rail-presentation.test.ts`

既有 agent-subagents、agent-conversation 与活动投影 Scenario 继续由原 Catalog/邻近测试拥有。原生 App、真实安装升级与 Human Accept 不由上述单元和浏览器用例证明。

与结果合约整合后，无上报、系统故障和失效结果使用 failed 与原诊断，不再要求 worker 修补证据。更新后的共同入口及执行证据见 [整合记录](../align-evidence-review-contract/integration.md)。原轮次验证结果保留为当时基线，不代表整合后的最新执行。


## 2026-10-04 统一复核规则归属

本 Change 保留 Ready/requester/reviewer 来源关联及受限工具的身份准入。重复的“Agent语义复核绑定精确输入和规则”MODIFIED块已从本delta移除，其全部存续Scenario“充分且可读的证明”“不充分或不可读的证明”“复核输入变化或中断”由[主复核delta](../align-evidence-review-contract/specs/trusted-evidence-candidate-gate/spec.md)完整保留并修订；新覆盖计划见统一coverage（内部记录未随公开源码发布）。本表既有测试与verification原文保留历史含义，不能证明新增Codebase、R/Ready解耦或定点Evidence反馈。上方合法结果、重复/冲突、越权/停止、无报送及保存后断连场景继续保留于本Change，以主合约完整结果为输入，待本轮重新执行。

## 2026-10-05 完整结果合约上的再次执行

A 最终完整 Core/Host Run `2026-10-05T05-41-59-730Z-1ee3ed5d`（冻结 `0136cafb3`）实际 Core 717 passed、Host 783 passed / 1 failed；唯一失败为用户要求只记录的 storage_maintenance sources 断言。Ready 来源、Review admission、reviewer Turn registration、权限/投影和新完整结果上报/消费的现存对应测试在该 Run 通过。前文已经退役的旧结论函数名只保留其历史映射含义；当前完整 result、无绑定/零 R、顺序幂等、SQL 原子失败、来源与 UI 的准确映射以主 coverage（内部记录未随公开源码发布）为准，不把旧 Binding admission 测试冒称当前协议。

真实 Codex MCP 单例本轮首次未提交失败，第二次认证调用并持久保存完整 1R 通过；该用例不启动原生 App 或实际异步 Ready。原生 live 已实际遇到构建前类型失败、一次 coordinator 准入超时和一次磁盘耗尽，尚未运行到 App/Provider；这些原始结果与必要脚本修正见实施记录（内部记录未随公开源码发布）。没有完成原生、真实 worker→reviewer→Ready、Human Accept 或 Current 推广。
