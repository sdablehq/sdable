> 2026-10-12：本 Change 原有“已绑定 Attempt 的语义预检读取其 Workspace”差量已撤下，由 remove-frozen-semantic-preflight 提出退出长期全量指纹门禁。下文相关修复和测试仅保留历史记录，不作为继续保留该门禁的拟议要求；Current 尚未推广；继任实现与实际验证状态见验证记录。Preview 配置与空服务 Basis 范围不变。

# Scenario coverage

本表保留既有测试映射；Current Catalog 保持原状。映射不等于执行；原结果与范围见 [verification.md](verification.md)。

2026-10-02：冻结配置 Requirement 已与 Host 独立回收和单版本升级协调；用户反馈修订明确升级不代为停止，有占用时禁用并说明原因。其完整 10 个 Scenario（含新增“新版拒绝现有服务配置”）的当前验收计划统一见 [主 Change coverage](../guard-preview-bundle-uninstall/coverage.md)，全部待执行；下表原结果不能证明这些调整。语义预检 Requirement 的既有映射不变。

| Requirement / Scenario | 验证 |
| --- | --- |
| Bundle 配置按修订冻结 / 修改配置不改变正在执行的运行 | runtime::preview_configuration::tests::changed_dependency_warns_and_only_confirmed_stop_allows_new_configuration |
| Bundle 配置按修订冻结 / 旧配置明确失效 | runtime::tests::service_envelope_preserves_opaque_configuration_and_rejects_legacy |
| Bundle 配置按修订冻结 / 运行期间配置差异仅提示 | runtime::preview_configuration::tests::display_metadata_is_not_drift_and_installed_bundle_is_the_execution_input; preview-lifecycle: configuration warning is informational and clears after manual stop and restart |
| Bundle 配置按修订冻结 / 确认停止后使用当前服务配置 | runtime::preview_configuration::tests::changed_dependency_warns_and_only_confirmed_stop_allows_new_configuration; workspace_tilt::tests::live_preview_stop_start_reuses_workspace_and_releases_supervisor |
| Bundle 配置按修订冻结 / 合法 JSON 重排不改变配置身份 | service_bundle::recovery_tests::imported_json_formatting_does_not_block_start_observation_or_cleanup |
| Bundle 配置按修订冻结 / 清理失败保留重试材料 | service_bundle::recovery_tests::cleanup_skips_configuration_admission_and_only_confirmed_cleanup_allows_replacement; runtime::preview_configuration::tests::missing_bindings_are_not_proof_of_cleanup_and_other_attempts_are_independent |
| Bundle 配置按修订冻结 / 停止观察与监督清理分离 | workspace_tilt::tests::cleanup_failure_cannot_release_session_ownership; workspace_tilt::tests::live_preview_stop_start_reuses_workspace_and_releases_supervisor; Host runtimeRecovery 调用 stop_runtime_binding 后重新读取 Core 的源码审查 |
| Bundle 配置按修订冻结 / 配置变化保留历史截图 | commands::attempt_runtime_lifecycle::configuration_tests::restart_preserves_captures_of_removed_dependencies_and_removed_presentation; workspace_tilt::tests::runtime_observation_does_not_replace_authoritative_captures |
| 已绑定 Attempt 的语义预检读取其 Workspace / 源检出变化后恢复原 Attempt | commands::execution_and_acceptance::execution_semantic_tests::source_spec_changes_do_not_block_bound_attempt |
| 已绑定 Attempt 的语义预检读取其 Workspace / Attempt 基准变化及恢复 | commands::execution_and_acceptance::execution_semantic_tests::attempt_and_principle_changes_block_until_basis_is_restored |
| 已绑定 Attempt 的语义预检读取其 Workspace / Workspace 缺失或材料读取失败 | commands::execution_and_acceptance::execution_semantic_tests::missing_workspace_and_unreadable_attempt_fail_closed |
| 已绑定 Attempt 的语义预检读取其 Workspace / Principle 存储合并顺序变化 | commands::execution_and_acceptance::semantic_order_tests::split_storage_order_preserves_frozen_basis_but_not_real_changes |
| Bundle 配置按修订冻结 / Bundle 操作结束释放使用锁 | preview_bundle::service::tests::operation_guard_releases_its_lock_even_with_duplicated_descriptor; service_bundle::tests::exact_bundle_and_cross_process_uninstall_guard_fail_closed |

相邻 Current 回归包括 Preview 统一启停、无目标拒绝、互斥按钮、Host 状态观察、冻结空选择、资源归属与失败恢复。真实原生 UI 和 Agent 入口未执行，不能由源码调用链或浏览器 fixture 替代。


## 2026-10-04 新增空Basis与版本转换覆盖计划

2026-10-05：下表已按 B 正式交付及 A Catalog 实际回执更新；原表历史结果仍不证明本次新增语义。A 最终 Run `2026-10-05T05-41-59-730Z-1ee3ed5d` 冻结 `0136cafb3`，Core 717 passed、Host 783 passed / 1 failed（用户要求只记录的存储维护 sources 断言）。本表列名用例在 A 第二轮和最终 Core/Host 日志通过；完整 Catalog 仍 failed，非真实生产迁移或 Agent/原生验收。共同runtime factory的三层事实、Review上下文与真实Agent路径见主coverage B2/L1（内部记录未随公开源码发布）。

| Capability | Requirement | Scenario | 计划 / Owner | 本轮结果 |
| --- | --- | --- | --- | --- |
| workspace-runtime | Attempt 执行不要求 Service Binding | Change 没有选择 Service | B，Host空启动生产路径及Core runtime_defaults/preview_configuration邻近测试 | Core `attempt_runtime_basis_allows_no_service_selection`、Host `empty_basis_sqlite_failure_retries_with_same_owner_and_survives_restart` PASS；空 None、SQL 重开、无 Binding；Human/Agent Running 未测 |
| workspace-runtime | Attempt 执行不要求 Service Binding | Change 选择了 Service | B，Host空启动生产路径及Core runtime_defaults/preview_configuration邻近测试 | Core `new_nonempty_graph_requires_real_node_basis`、Host `restart_preserves_captures_of_removed_dependencies_and_removed_presentation` PASS；仅资格/helper，不等同真实启动 |
| workspace-runtime | Attempt 执行不要求 Service Binding | 空选择重读和继续执行保持稳定 | B，Host空启动生产路径及Core runtime_defaults/preview_configuration邻近测试 | Core `attempt_runtime_basis_allows_no_service_selection`、Host empty_basis SQLite 测试 PASS；默认/选择/Node 变化及重开保持冻结；真实 Agent Resume 未测 |
| workspace-runtime | Attempt 执行不要求 Service Binding | 空 Basis 保存失败后重试 | B，Host空启动生产路径及Core runtime_defaults/preview_configuration邻近测试 | Host `empty_basis_sqlite_failure_retries_with_same_owner_and_survives_restart` PASS；SQLite trigger 失败无部分 Basis、同 owner 重试、重开；非整个 runtimeRecovery command |
| workspace-runtime | Attempt 执行不要求 Service Binding | 空服务基础不伪造 Node 身份 | B，Host空启动生产路径及Core runtime_defaults/preview_configuration邻近测试 | Core empty Basis None、非空 Node 资格及 Host empty_basis SQL 回读 PASS；空图无 Binding；不宣称所有 Node/Bundle 原生路径 |
| storage-compatibility | 空服务 Node 基础通过相邻 Runtime 转换明确表达 | 新空图不需要 Node | B runtime10→11来源/相邻测试 + A layout7事务/重开 | Core empty Basis 与 `current_empty_none_is_rejected_as_a_runtime_ten_source` PASS；当前 None 与冻结 v10 String 来源严格分开 |
| storage-compatibility | 空服务 Node 基础通过相邻 Runtime 转换明确表达 | 历史空图与真实摘要保持 | B runtime10→11来源/相邻测试 + A layout7事务/重开 | `ten_to_eleven_preserves_historical_node_strings_and_all_material`、`attempt_runtime_basis_allows_no_service_selection`、layout7 `adjacent_conversion_preserves_old_facts_and_reopens_twice` PASS；历史 String/空串/digest 原样；rich 空图转换与 layout7 SQL fixture 并非同一组合 |
| storage-compatibility | 空服务 Node 基础通过相邻 Runtime 转换明确表达 | 历史非空 Node 事实不被猜测 | B runtime10→11来源/相邻测试 + A layout7事务/重开 | v11 历史字符串保存、`historical_nonempty_empty_node_is_readable_but_cannot_enter_execution`、`new_nonempty_graph_requires_real_node_basis` PASS；旧空串可读但不能新建可执行 Basis |
| storage-compatibility | 空服务 Node 基础通过相邻 Runtime 转换明确表达 | 非法来源保持原件 | B runtime10→11来源/相邻测试 + A layout7事务/重开 | `malformed_ten_is_rejected_without_changing_source`、`current_empty_none_is_rejected_as_a_runtime_ten_source`、layout7 rollback/retry PASS；纯 converter 非法来源与 SQL 失败分别验证，非逐例整库迁移 |
| storage-compatibility | 空服务 Node 基础通过相邻 Runtime 转换明确表达 | 多段升级只执行各自转换一次 | B runtime10→11来源/相邻测试 + A layout7事务/重开 | `original_nine_fixture_converts_through_both_adjacent_steps`、`registered_nine_to_ten_adds_only_empty_diagnostics_to_real_domain_values`、`unified_v1_preflight_is_read_only_and_explicit_copy_keeps_routing_without_body` 与 layout7 twice-open PASS；物理转换仅由 layout7 同事务执行 |
| storage-compatibility | 空服务 Node 基础通过相邻 Runtime 转换明确表达 | 两个版本与 payload 同时提交或回滚 | B runtime10→11来源/相邻测试 + A layout7事务/重开 | layout7 `interrupted_commit_rolls_back_and_retries_from_layout_six`、`adjacent_conversion_preserves_old_facts_and_reopens_twice` PASS；Immediate txn 同交 layout7/runtime11、失败留旧版和原 payload；非进程硬杀/生产 DB |
