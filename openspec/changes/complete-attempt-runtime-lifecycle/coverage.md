> 2026-10-15 部分推广记录：“Attempt 执行失败补偿保留主错误并可恢复”与“Change 启动采用显式依赖执行计划”两个完整 Requirement（7 个 Scenario）已随 Attempt 系统契约推广至 Current，原 active 差量中的对应条款已移除。其他 Requirement 继续 Proposed。下文原实施记录和未验证边界保留为历史，不因本次推广改写通过结果；详见推广记录。

# Scenario coverage

状态：实现已落盘，Proposed 42 个 Scenario 在下表逐项映射。当前实际结果分为 Host 邻近测试、browser fixture、Provider fixture 与真实 Agent；编译、测试发现及源码检查不算运行通过。用户要求停止完整验证并以独立 CR 继续审查：Catalog 已取消，exit 130、outcome cancelled；Core695 passed/2 ignored，Host eligible824中355 passed/1 SIGTERM取消/468未执行，另53 ignored；后续Node/frontend-build/Host binary build未启动。已完成focused证据保留，不重复累计；部分执行与缺证不计完整通过。Current 未推广，Human Accept 未发生。

全部下列运行与静态结果均为生命周期CR最终两文件修正前证据。P1/P2修正后只有原独立CR限定只读复审：确认两项因果已消除、无新actionable；未再编译、运行测试、格式或静态检查。旧90Host/Core8/CatalogCore695/live1/UI2/typecheck及静态结果不覆盖最终修正。

## 最小测试索引与实际层级

索引只用于缩短下表；具名测试是可执行入口，不维护逐文件白名单。未列入实际结果的既有测试不因模块存在而记为通过。

| 索引 | 最小测试 / owner | 当前实际结果与层级 |
| --- | --- | --- |
| H1 | `commands::preview_lifecycle::tests`：`standalone_preview_rejects_empty_services`、`release_plan_stops_services_without_agent_steps`、`stop_order_is_reverse_dependency_order_even_when_bindings_are_unordered` | 已执行 6/6，通过；Host 命令 owner，不替代真实 Agent |
| H2 | `control_plane::preview::lifecycle_tests`：`attempt_lifecycle_excludes_automation_and_releases_for_retry`、`stop_revokes_static_connections_without_changing_other_attempts`、`stop_revocation_does_not_mistake_inflight_operation_for_settlement`、`conditional_compensation_does_not_revoke_a_successor_or_unknown_source` | 已执行，通过；包含在 `control_plane::preview` 27/27，Host 控制 owner |
| H3 | `commands::attempt_runtime_stop::tests`：`common_stop_closes_real_durable_owner_without_a_binding`、`bad_owner_does_not_prevent_other_real_owners_from_closing`、`real_inflight_gate_remains_pending_and_preserves_latest_capture` | 已执行 3/3，通过；真实 Host owner / process gate，不是 Wry/App |
| H4 | `control_plane::preview::environment::tests`：`missing_instance_does_not_erase_configured_preview_capability`、`no_preview_configuration_is_known_unavailable_and_frozen_attempt_wins`、`ready_failed_stopped_and_recovered_facts_keep_their_distinct_meaning`，及同模块其余 6 个 scope / error / configuration 测试 | 已执行 9/9，通过；包含在 preview 27/27，Host 当前事实工厂 |
| H5 | `preview_capture_files::tests`：`interrupted_create_recovers_from_formal_record_and_preserves_other_attempt`、`incomplete_image_production_is_reclaimed_without_a_capture_record`、`interrupted_delete_preserves_before_commit_and_reclaims_after_commit`、`committed_delete_reclaims_private_original_without_retention_gate`、`activation_does_not_audit_unmarked_history_or_retired_attempt_directories`、`marker_may_only_reclaim_its_exact_regular_original` | 已执行 6/6，通过；Host 文件系统及正式记录驱动恢复 |
| H6 | `commands::capture_files::tests`：`sqlite_commit_failure_fences_capture_cleanup_until_production_reopen`、`uncertain_commit_preserves_primary_identity_and_projects_recovery_failure`、`committed_file_cleanup_failure_is_not_reported_as_success` | 最终重跑 3/3，通过；真实 ProjectFiles/SQLite COMMIT uncertain → snapshot Fenced → marker 保留 → production reopen；另两项证明 typed error / response |
| H7 | `commands::change_execution::tests`：`compensation_removes_only_the_still_unbound_expected_workspace_and_retries_absence`、`compensation_reports_unknown_material_and_preserves_it_for_explicit_retry` | 已执行 2/2，通过；真实 Git managed worktree、预存 / 已绑定 / 更换身份保护及 handling_failed |
| H8 | `commands::attempt_runtime_remove::tests`：`actual_remove_reopens_after_binding_commit_failure_with_sources_already_gone`、`actual_remove_retries_finish_failure_after_binding_deletion_without_guessing_tail`、`actual_remove_reclaims_normal_starting_binding_before_any_generation_or_source_exists` | 最终重跑 3/3，通过；生产 Remove、SQLite 故障/reopen、精确 scope 与其他 Attempt 隔离 |
| H9 | `attempt_runtime_removal::tests`：`publication_failure_keeps_source_and_scope_isolation`、`committed_receipt_reopens_and_fences_new_control_without_second_state`、`partial_retired_deletion_does_not_block_production_preparation_and_retry`、`finish_tail_retries_after_receipt_is_gone_and_preserves_unknown_material`、`receipt_cannot_authorize_changed_owner_or_conflicting_retirement`、`unknown_receipt_version_or_target_is_preserved_before_effects`、`settlement_publication_cannot_omit_a_registered_owner` | 已执行 7/7，通过；ManagedJson / retirement / production preparation |
| H10 | `resource_owner::process::removal::tests`：`missing_directory_is_absent_but_existing_unknown_owner_is_rejected`、`main_and_helper_must_settle_and_generation_must_match`、`unpublished_creation_tail_cleans_exact_staging_without_settlement`、`unpublished_tail_refuses_busy_published_and_unknown_material_before_deleting`、`per_owner_enumeration_keeps_healthy_scope_after_an_independent_bad_owner`、`unpublished_identity_without_generation_cleans_empty_and_exact_staging_only`、`generationless_unpublished_cleanup_does_not_reinterpret_published_or_unknown_material` | 最终重跑 7/7，通过；Host 归属 / publisher 排他，无伪 settled 或 generation |
| H11 | `workspace_tilt::ownership` 邻近 9 个测试；`ownership::generation::tests::{generation_pointer_reads_unallocated_first_claim_and_changes_only_on_prepare,unknown_or_wrong_scope_generation_is_not_absence_and_preserves_owner}`；`startup_tests::first_start_and_failed_process_retry_allocate_valid_owner_generations` | 最终分别 9/9、2/2、1/1，通过；真实 Host owner / source，非真实 Tilt 安装验收 |
| H12 | `workspace_tilt::removal::tests::{tilt_target_requires_stopped_owner_and_covers_all_generations,tilt_missing_owner_never_authorizes_an_existing_scope}`；`close::tests` / `shutdown::tests` 既有多代 / 真实进程关闭 | removal 2/2、close 5/5 实际通过；shutdown 独立模块未执行，不借 close 代替其全部断言 |
| H13 | `commands::preview_lifecycle::tests::{stop_failure_state_and_command_share_identity_and_successful_retry_clears_failure,stop_result_recording_failure_preserves_cleanup_primary_and_has_separate_identity,normal_preview_refusal_retains_the_resource_without_a_failure_and_can_retry}` | 修正前已执行，通过；包含在 preview_lifecycle 6/6，mock/record helper证明错误身份与模拟retry，不证明最终生产update_store提交后返回owner Err |
| H14 | `commands::capture_evidence::tests::original_pair_reaches_review_without_admission_and_is_atomic`；`commands::attempt_runtime_lifecycle::configuration_tests::restart_preserves_captures_of_removed_dependencies_and_removed_presentation` | restart 实际 1/1，通过；Evidence 独立 retain 既有测试未取得本次完成执行证据 |
| H15 | `service_bundle::recovery_tests::{configuration_change_is_rejected_while_the_registered_resource_is_unsettled,stopped_same_generation_rejects_new_configuration_without_replacing_frozen_material,damaged_owner_keeps_frozen_run_unsettled_until_the_record_is_recovered,an_unstarted_run_can_be_removed_without_configuration_validation,unknown_legacy_owner_is_not_forged_stopped_from_a_receipt}` 及同模块 imported formatting 测试 | 已执行 6/6，通过；Service 配置 freeze 与可恢复 owner，未知 legacy 不伪造停止 |
| U1 | `quality/cases/preview/preview-lifecycle.spec.ts`：`Ready Preview can stop while automation is busy without takeover`、`browser target and busy ownership gate Human input` | 实际 2/2，通过，browser React + mock IPC；不能替代 Host/native |
| P1 | `quality/cases/contracts/preview-startup.test.ts`：`successful provider startup is registered, ready, and Host-stoppable` | 未取得本批完成执行证据；用户停止 Catalog 后不追加 focused；staged fake WebDriver/SDK + 真实 Host resource 的最小入口，含旧 remove 拒绝，非 native acceptance |
| A1 | `agent_runtime::preview_lifecycle_live_tests::real_codex_turn_continues_after_host_stops_owned_preview_service` | 实际 1/1，通过；隔离生产 Host common owner、真实 POSIX child、SessionController、真实 Codex ACP；Wry/native window 未验证 |

## preview-runtime：20 个 Scenario

| Requirement / Scenario | 最小证明 | 当前结果与缺证 |
| --- | --- | --- |
| 统一启停 / 无服务目标时拒绝独立启动预览 | H1 | Host 目标拒绝通过；独立 UI/MCP 空服务回归未执行 |
| 统一启停 / 尚未启动的服务配置恢复 | H4、H11、H15 | Host 配置 / source 测试通过；独立 start 全路径仍缺实际 Provider 运行 |
| 统一启停 / Human 释放空闲 Preview | H1、H3、P1 | common owner 通过；Node P1 未取得本次完成执行证据，Human Wry 路径未验 |
| 统一启停 / Agent 按需启动 | H1、H11 | source/startup 通过；真实 Agent 按需 start 未验 |
| 统一启停 / 冲突操作被拒绝 | H2、H3、U1 | 静态控制撤销、真实在途 pending、UI busy 可 stop 通过；start 原门禁由 H2 保留 |
| 统一启停 / 停止失败后重试 | H13、H8 | CR前stop record/helper模拟重试与生产Remove retry通过；最终Stop先提交Failed/CleanupFailed再返回owner Err已作限定只读CR，生产运行未补证；native故障未验 |
| 统一启停 / 等待运行时独立启动预览 | H1、H4 | 目标/计划与当前事实工厂通过；awaitRun 全命令实际路径未验 |
| 实时状态 / 观察启停过程 | H4、A1 | Host 事实和真实 Agent stopped 后读取通过；native 过程未验 |
| 实时状态 / Human 控件随运行状态互斥 | U1、H2 | busy 输入仍拒绝、Stop 可按且只发 stop 通过；其余 UI 状态未跑全套 |
| 实时状态 / 运行进程退出 | H11、H12 | owner 测试及 live child settled；真实 Service 意外退出 / native status 未验 |
| 实时状态 / 停止后仍有配置或冻结目标 | H4、A1 | stopped + configured + availability Unknown 实际证明；不把 Unknown 改成 Unavailable |
| 实时状态 / 状态与工作及复核上下文同源 | H4、A1 | 同一工厂邻近 9/9 与同 Turn 两次真实工具调用；reviewer dispatch-time 历史不回填不重复设权威 |
| 独立生命周期 / 活动 Agent Turn 期间停止 Preview | H1、H2、H3、U1、A1 | 正常 Stop 前后同一真实 Turn Running，无 cancel、进程 settled、同 Turn Completed；后续 Turn 仅登记，非第二 Provider Turn 完成 |
| 独立生命周期 / 停止时旧控制仍被持有 | H2、H3、U1 | 静态 lease / viewer / takeover revoke、晚到结果及另一 Attempt 隔离、真 gate pending 通过；native late result 未验 |
| 独立生命周期 / Agent 停止或断开而 Service 仍运行 | H2；Session 原控制释放 owner | 不能由 A1 反向推断 disconnect；真实 Agent stop/disconnect 后 Service 持续未验 |
| 独立生命周期 / 显式组合停止分别结算 | H3、H12 | common owner 独立失败不阻止其他 owner 收尾；Change/Project/App 实际原生组合未验 |
| 独立生命周期 / 显式接管仍定位确切 Turn | H2；unify-web-preview-context takeover 原 owner | 普通 stop 无 takeover/cancel 由 U1/A1 证明；精确 Turn takeover 本次未跑 live |
| Capture / Capture 生成后登记失败 | H5、H6 | 文件生产失败、记录有无、真实 uncertain/Fenced/reopen 与其他 Attempt 隔离通过；Human/MCP Producer basis/lease 失败未验 |
| Capture / Capture 删除在文件与记录之间失败 | H5、H6 | commit 前保留、commit 后回收、exact regular/inode 及 cleanup error 通过；完整命令并发 / native restart 未验 |
| Capture / 停止保留 Capture 而最终删除遵守所属范围 | H3、H5、H8、H14 | gate pending 保留与最终私有原件删除通过；restart 保留通过，Evidence retain 未取得本次完成证据，完整 Provider/native 回读未验 |

## workspace-runtime：15 个 Scenario

| Requirement / Scenario | 最小证明 | 当前结果与缺证 |
| --- | --- | --- |
| 完整归属 / 停止确认全部运行 owner | H3、H10、H12 | 真实 durable owner 空 Binding 可关闭、坏 owner 不阻其他收尾通过；Browser/Cua native 全组未验 |
| 完整归属 / 多个运行代次和 Attempt 隔离 | H2、H8、H9、H12 | 另一 Attempt 与 successor control 保留、production Remove 隔离通过；多代 Tilt close/removal 通过，完整 native 目录/进程回读未验 |
| 完整归属 / Project 停止发现仅存 owner | H3、H10；Project authority 枚举 | owner-empty-projection 局部通过；实际 Project root / lookup failure / unregister 组合未验 |
| 完整归属 / 目录清理失败后重启重试 | H8、H9 | 生产 Binding COMMIT/reopen 和 finish tail retry 通过；retired partial/production preparation retry 通过，native kill/reopen 未验 |
| 完整归属 / 无可靠归属的残留目录 | H10、H11、H12 | unknown / wrong generation 原件保留通过；严格已支持来源，不承诺任意外改恢复 |
| 补偿 / ApproveRun 新建 Workspace 后失败 | H7 | 真实 Git 精确 Draft/new-vs-existing 保护及 handling_failed response 2/2；外层 ActionExecution event 实际失败注入未验 |
| 补偿 / Run 或 Resume 部分启动失败 | H2、H11；Start/Run 单一 result owner | CR前先核验expected generation再revoke、successor/unknown不动通过；最终P1 recovery/三个failed-start共用blocking helper并由闭包持同Start lease至关闭结束，限定只读CR确认；修正后生产运行及postStart receipt/context/Agent失败pipeline注入未补证 |
| 补偿 / 补偿过程中 Host 中断 | H5、H6、H8、H9 | marker/receipt 正式事实 reopen 部分通过；Workspace 无持久本次新旧判据，保持未确认、显式 retry/delete，不承诺自动补偿 |
| 补偿 / 同一失败的多边界投影 | H6、H7、H13 | CR前primary+handling identity与response通过；H13为mock/record helper。最终P2 update_store用Ok(owner_result)先提交Failed/CleanupFailed/diagnostic再返回原Err，提交失败保留primary/handling，限定只读CR确认；最终生产事务/事件/snapshot运行未补证 |
| 删除 receipt / receipt 提交前失败 | H9::publication_failure_keeps_source_and_scope_isolation | 已执行通过；Host receipt publication，非 native kill |
| 删除 receipt / receipt 提交后 Host 中断 | H9::committed_receipt_reopens_and_fences_new_control_without_second_state | 同 receipt reopen / admission 已通过；不创建第二 pending state |
| 删除 receipt / 目录退役后删除中断 | H9::partial_retired_deletion_does_not_block_production_preparation_and_retry | production preparation/retired partial 已通过；正常 reader 不读半删除 source |
| 删除 receipt / 目录已删而 Binding 提交失败 | H8::actual_remove_reopens_after_binding_commit_failure_with_sources_already_gone | 已通过真实 SQLite COMMIT uncertain/Fenced/reopen、原目录已删、同目标 retry |
| 删除 receipt / Binding 已提交而 receipt 删除失败 | H8::actual_remove_retries_finish_failure_after_binding_deletion_without_guessing_tail、H9 | production finish retry 通过；receipt owner 单独 finish tail 亦通过 |
| 删除 receipt / 没有 receipt 的目录缺少 owner | H10、H8::actual_remove_reclaims_normal_starting_binding_before_any_generation_or_source_exists | 正式/未知拒绝；Starting 无 generation 的精确身份/path排他publisher空/lock/48hex tmp收束通过，无伪 generation/settled/receipt |

## storage-compatibility：4 个 Scenario

| Requirement / Scenario | 最小证明 | 当前结果与缺证 |
| --- | --- | --- |
| 独立 receipt v1 / 新 receipt 原子创建并回读 | H9::publication_failure_keeps_source_and_scope_isolation、committed_receipt_reopens_and_fences_new_control_without_second_state | receipt 7/7 中对应创建/回读已通过 |
| 独立 receipt v1 / Project 重启准备发现未结 receipt | H9::partial_retired_deletion_does_not_block_production_preparation_and_retry、H8 | production Remove reopen 通过；preparation 具名测试通过；完整 manifest/inspect Catalog 未完成 |
| 独立 receipt v1 / receipt 格式未知或归属不符 | H9::unknown_receipt_version_or_target_is_preserved_before_effects、receipt_cannot_authorize_changed_owner_or_conflicting_retirement | 具名拒绝 / 保留测试已通过 |
| 独立 receipt v1 / 独立 receipt 不改变其他数据版本 | removal 当前 validator/StorageUpgradePackage v1 empty steps；H9 | 新 kind 无历史来源、既有 Store 未升版代码已审查；完整登记 / Catalog 未完成，不伪造历史迁移 |

## managed-execution：3 个 Scenario

| Requirement / Scenario | 最小证明 | 当前结果与缺证 |
| --- | --- | --- |
| 显式依赖计划 / 首次启动或再次运行 | H1、H11；implement_change_execution Goal/transport 原 owner | 旧整 Attempt Preview close 调用已删除；真实后台 Provider failure 后 Preview持续未验 |
| 显式依赖计划 / 依赖失败 | H2、H11；Start published generation/Run统一 result | 准入 / 复用Ready不授权外层整组关闭、successor不撤销通过；完整后续失败pipeline注入未验 |
| 显式依赖计划 / 导航与宿主重启 | ActionExecution 既有持久导航 owner；H6/H8 只证明各自存储 reopen | 本次未执行该原 Scenario 完整业务重启路径，不借 receipt reopen 推断业务重放正确 |

## 权威、零残留与支持边界

独立资源CR已完成，无新增可确认actionable；生命周期首轮两项已在共同Start/Stop两个文件有限修正，原独立CR限定复审确认因果已消除、无新actionable。最终只有只读审查，修正后运行未补证；不把CR结论写成完整运行通过。Host被取消用例 是 SIGTERM 中止，不是语义 assertion failure。Catalog endedAt `2026-10-05T13:06:26.985Z`，已知 runner/child PID 全退出，详见 verification；CR与此前focused证据不能代替下表保留的原生/业务运行缺证。

Preview stop 旧 Agent fence / wait / Session 枚举步骤只在独立 Preview 路径删除；Session stop、Change/Project/App 显式组合和 Human takeover 的合法取消保留。共同 scope、Capture 文件恢复、Human/MCP 命令、环境工厂各只有一个生产权威。旧 Provider capture/delete_capture/remove/stop_computer、旧 native `remove` Action 与等同 stop 分支已删除；P1 的 remove 调用只证明旧协议拒绝。root scoped零残留检查及当前实际命令记录见 verification，不以全仓 Agent stop 字符串为目标。

`align-evidence-review-contract` 仍拥有可选 Preview、同源能力与历史不回填；`unify-web-preview-context` 拥有共享 Browser 现场及精确 takeover；`guard-preview-bundle-uninstall` 拥有 Host resource owner/缺包关闭/共享 Bundle 事务。此表不重复建立行为权威或重新认定其全部证据。

Project stop Authority 枚举覆盖所属仍存 Attempt（Binding 空也查真实 source）。旧成功 Delete 已停止但 Core 已清的私有历史目录由最终 Project 注销 data owner 删除；普通 stop 不删、不因其存在报失败，不新增全历史 GC。相邻 baseline Starting 丢失旧 orchestration_directory 风险只有源码链证据、未运行复现且未修复，见 design；本批通过项不能覆盖该条件。

真实 Agent A1 仅证明正常独立 stop 与同一 Turn 后续工具/完成及下一 Turn登记。Native window、Wry wrapper、第二 Provider Turn完整执行、Agent disconnect、显式强制关闭、真实 Browser/Cua Capture、独立 Evidence 最终删除组合均不得由本表推断已验证。

## 2026-10-06 Preview 测试收敛

本节是合并后的独立增量，上文 2026-10-05 的历史结果与缺证保持原样。H4 环境工厂的两条旧断言按现有三层事实契约合并到已有用例；精确配置目标由 Core `configured_change_graph_is_readonly_and_independent_of_default_qualification` 验证，保留资格未知、显式选择优先、冻结空选择、作用域隔离、非空原因与不读 Browser 的约束。完整去向、此前 19 passed / 2 failed 的结果和原始日志见对应覆盖记录（内部记录未随公开源码发布）。

合并后实际执行环境工厂 13 项与 H1 生命周期 6 项，共 19/19 通过；Core 默认选择及恢复 8/8 通过，均 exit 0。Current `preview-runtime`、`workspace-runtime` 与两个相关 Change 的 strict 校验通过。这里只补充这些定向单测和编译证据；不更新上文 A1、原生、完整 Catalog、P1/P2 生产路径与其他历史缺证的结论。
