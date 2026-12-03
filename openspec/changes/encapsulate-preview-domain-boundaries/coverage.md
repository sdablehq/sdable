# Scenario coverage

映射不等于执行。下表是 Proposed delta 的具名证明路径，正式执行命令、结果和未闭合项见 verification.md。Current 仍由既有 Catalog/coverage 管理；本 Change 未推广 Current，不把 Proposed Requirement 写成 Current 身份。

| Capability / Scenario | 具名证明路径 | 执行状态 |
| --- | --- | --- |
| service-configuration / 当前材料校验配置 | service_configuration::tests::configuration_intent_resolves_current_bundle_and_derives_metadata；workspace-settings: configuration save sends only name Bundle identity and opaque configuration | Host/browser 定向通过 |
| service-configuration / 旧完整对象写入被拒绝 | configuration_intent_rejects_read_envelope_and_derived_fields；mcp-tool-schema: Agent MCP preserves the narrow opaque Service intent and rejects old Host fields | Host/Node 定向通过 |
| service-configuration / 配置更新与关系编辑分别完成 | runtime::catalog::tests::edges_and_configuration_have_separate_revision_checked_atomic_commands | Core 定向通过 |
| service-configuration / Bundle 不可用仍可断开依赖 | runtime::catalog::tests::edges_and_configuration_have_separate_revision_checked_atomic_commands；workspace-settings: dependency disconnect sends a relation intent without saving opaque configuration | Core/browser 定向通过；真实 Settings Agent 未闭合 |
| service-configuration / 循环或缺失节点被拒绝 | runtime::catalog::tests::edges_and_configuration_have_separate_revision_checked_atomic_commands；runtime::tests::missing_dependencies_are_rejected_before_catalog_change | 前者定向通过，后者完整 Core 执行通过 |
| service-configuration / 关系修订冲突 | runtime::catalog::tests::edges_and_configuration_have_separate_revision_checked_atomic_commands | Core 定向通过 |
| service-configuration / 断边后配置仍引用依赖 | 同一 Catalog 用例保留 opaque configuration；service-templates: Bundle resolves declared ready dependencies and refuses unavailable endpoints 验证 Bundle 所属依赖解析 | Core 配置保留与 Node 依赖解析通过；真实 Agent 联动未闭合 |
| workspace-runtime / 保存版本不同于当前安装 | service_material::tests::execution_resolver_validates_current_bundle_with_the_provided_node；startup_execution::tests::bundle_startup_checks_use_current_installation_and_keep_prerequisite_reasons | Host 定向通过 |
| workspace-runtime / 当前材料失败保留原因 | startup_execution::tests::corrupt_installed_material_keeps_one_error_in_admission_status_and_command | Host 定向通过 |
| workspace-runtime / 活跃运行使用原冻结事实 | runtime::preview_configuration::tests::changed_dependency_warns_and_only_confirmed_stop_allows_new_configuration | 完整 Core 执行通过 |
| workspace-runtime / 原运行尚未清理 | runtime::preview_configuration::tests::missing_bindings_are_not_proof_of_cleanup_and_other_attempts_are_independent | 完整 Core 执行通过 |
| workspace-runtime / 启动测试使用捕获的 Node | service_material::tests::execution_resolver_validates_current_bundle_with_the_provided_node；启动测试生产调用传入 capturedNode | 解析器定向通过；对应 Host 用例已在完整运行中通过；整套仍有独立失败 |
| managed-component-delivery / 升级候选与当前可用性独立 | preview_bundle::projection_tests::catalog_failure_does_not_reject_usable_installed_material；startup_execution::tests::bundle_startup_checks_use_current_installation_and_keep_prerequisite_reasons | Host 定向通过 |
| managed-component-delivery / 安装诊断跨边界保持身份 | corrupt_installation_record_is_typed_before_availability_or_status_consumes_it；catalog_failure_cannot_replace_material_observation_and_refresh_invalidates_it；preparing_recovery_invalidates_observation_without_changing_active_material | Host 定向通过；真实 Agent 零调用失败 |
| preview-runtime / 从当前运行登记原件 | control_plane::preview_target::tests::capture_appends_to_current_store_and_rejects_replaced_runtime；capture_evidence::tests::original_requires_capture_basis_and_unchanged_bytes | 对应 Host 用例已在完整运行中通过；整套仍有独立失败 |
| preview-runtime / 原服务或 Binding 不再存在 | attempt_runtime_lifecycle::configuration_tests::restart_preserves_captures_of_removed_dependencies_and_removed_presentation；preview-capture-deletion: registered captures remain browsable and deletable without a current Binding；historical Turn capture survives an Attempt switch without its old Binding while Preview stays current | browser 定向通过；对应 Host 用例已在完整运行中通过；整套仍有独立失败 |
| preview-runtime / 历史原件不增加当前控制目标 | preview_agent_session::tests::new_run_targets_current_b_while_removed_a_capture_remains_accessible；migrated_old_preview_projection_cannot_grant_current_surface_capability | 对应 Host 用例已在完整运行中通过；整套仍有独立失败 |
| preview-runtime / 运行观测不覆盖独立登记 | control_plane::preview::capture_projection_tests::stale_runtime_projection_preserves_registered_capture_after_reopen；stale_runtime_projection_cannot_resurrect_deleted_capture_after_reopen | Host SQLite 重开 2/2 通过 |
| preview-runtime / 历史来源无法完整证明 | runtime_v12::tests::eleven_to_twelve_preserves_capture_bytes_and_unknown_generation；preview-capture-deletion: capture provenance shows the recorded Bundle version | Core/browser 定向通过 |
| preview-runtime / 文件与登记提交失败后恢复 | preview_capture_files::tests::interrupted_create_recovers_from_formal_record_and_preserves_other_attempt；interrupted_delete_preserves_before_commit_and_reclaims_after_commit；capture_files::tests::sqlite_commit_failure_fences_capture_cleanup_until_production_reopen | 对应 Host 用例已在完整运行中通过；整套仍有独立失败 |
| preview-runtime / 最终删除遵守既有归属 | attempt_runtime_remove::tests::actual_remove_reopens_after_binding_commit_failure_with_sources_already_gone；actual_remove_retries_finish_failure_after_binding_deletion_without_guessing_tail | 对应 Host 用例已在完整运行中通过；整套仍有独立失败 |
| storage-compatibility / 转换真实 v11 结构 | runtime_v12::tests::eleven_to_twelve_preserves_capture_bytes_and_unknown_generation；project_layout_v9::tests::adjacent_layout_conversion_commits_and_reopens_without_rewriting_originals | 冻结来源 fixture/Core 定向通过；真实生产来源未执行 |
| storage-compatibility / 未知或冲突来源 | runtime_v12::tests::unknown_and_conflicting_sources_are_rejected_without_mutation；project_layout_v9::tests::conflicting_capture_registration_keeps_committed_source_versions_and_payload | Core 定向与聚合复验通过 |
| storage-compatibility / 单步提交失败 | project_layout_v9::tests::failed_writes_or_commit_roll_back_payload_and_both_versions_then_restart | Core 定向通过 |
| storage-compatibility / 重开和二次打开 | project_layout_v9::tests::adjacent_layout_conversion_commits_and_reopens_without_rewriting_originals；layout_eight_backup_restore_reaches_current_capture_registry_and_reopens | Core 定向与新增恢复路径聚合复验通过 |
| storage-compatibility / 新建数据使用当前格式 | ProjectDatabase 当前创建与 RuntimeStore 序列化测试；runtime::tests::store_round_trips_services_selection_basis_and_bindings | 完整 Core 已执行；最终全套待复验 |

## Execution ownership

- Rust 邻近用例通过语言原生模块发现，完整 Core/Host 由 Catalog 的 core 定义执行；不另建文件白名单。
- 前端与 MCP 合同由既有 service-runtime、native-parity、typecheck、preview-fixtures 与 frontend-build 定义执行。浏览器定向命令保留自身 Playwright 环境准备。
- live 的 real_codex_observes_original_material_failure_and_same_registry_status 使用实际 Codex ACP，结果为两次 exit 101、零工具调用，不能算通过；未绕过工具验证或替换为静态证据。
- 完整 Catalog 失败、旧基线失败与新增修复均保留在 verification.md，不因部分场景通过而宣布整个 Change 完成。
