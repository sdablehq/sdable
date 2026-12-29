import { matchesGlob } from "node:path";
import type { TestDefinition, TestStep } from "../catalog/types.ts";

const requirements: Readonly<Record<string, readonly string[]>> = {
  "release-verification/distribution": [
    "独立交付 Preview 归档与材料声明",
  ],
  "service-runtime/capture": [
    "Capture 要求列表保持数组契约", "Preview 的截图和操作结果标明实际观察对象", "原生 Capture 保留目标身份与按需诊断",
  ],
  "service-runtime/owned-runtime": [
    "Attempt 日志区分尚未产生与读取失败", "Attempt 日志按已接纳来源与保留策略读取", "Bundle 运行可对账并保护资源",
    "Preview 启动与清理遵循同一进程归属", "开发 Service 重编译后重新绑定原生窗口", "显式重试核查并回收遗留 Attempt 编排",
    "运行观察只更新仍匹配的运行实例",
  ],
  "service-runtime/preview-installation": [
    "Bundle 卸载资格由 Host 运行占用投影", "Bundle 版本不可用是预期配置状态", "Preview Bundle 安装信息由本机权威只读投影",
    "Preview Bundle 本地测试来源", "Preview Bundle 由 Human 明确安装并原子发布",
    "Preview 可用版本由签名 Catalog 决定", "Preview 安装按独立版本与协议升级", "Preview 材料声明拥有必需文件清单",
  ],
  "service-runtime/run-basis": [
    "Bundle 持有连续执行上下文", "Bundle 配置按修订冻结", "Project 默认启动目标由 Change 继承",
    "Service 准备与启动使用明确执行环境", "Tilt 执行 Attempt 依赖图", "异步 Service 校验保持原有提交与冻结边界",
    "显式运行采纳选择与资源替换保持一致",
  ],
  "workspace-runtime": [
    "Attempt 日志区分尚未产生与读取失败", "Attempt 日志按已接纳来源与保留策略读取",
    "Bundle 持有连续执行上下文", "Bundle 运行可对账并保护资源",
    "Preview 启动与清理遵循同一进程归属", "Project 默认启动目标由 Change 继承",
    "Service 准备与启动使用明确执行环境", "Service 准备流程使用单一顺序投影",
    "Service 接入资格独立于 Change 分支", "Service 调试提供明确完成态及运行反馈",
    "Tilt 执行 Attempt 依赖图", "启动失败诊断保留原始错误上下文",
    "启动项以整体执行验证", "开发 Service 重编译后重新绑定原生窗口",
    "异步 Service 校验保持原有提交与冻结边界", "执行准备完整投影既有资格",
    "显式运行采纳选择与资源替换保持一致", "显式重试核查并回收遗留 Attempt 编排",
    "服务待启动与停止中状态可读", "服务测试状态区分当前进度与历史结果",
    "环境图使用唯一依赖定义", "资格检查保留完整失败并可恢复浏览",
    "运行观察只更新仍匹配的运行实例",
  ],
  "managed-component-delivery": [
    "Bundle 卸载资格由 Host 运行占用投影", "Bundle 版本不可用是预期配置状态",
    "Preview Bundle 安装信息由本机权威只读投影", "Preview Bundle 本地测试来源",
    "Preview Bundle 独立版本与发布", "Preview Bundle 由 Human 明确安装并原子发布",
    "Preview 可用版本由签名 Catalog 决定", "Preview 材料声明拥有必需文件清单",
  ],
  "application-exit": ["应用退出覆盖全部 Host Preview 绑定"],
  "application-settings": [
    "Preview Settings 使用统一入口并保持局部权威",
    "工作区 Service 与预览组件分别维护配置状态",
    "预览组件按安装状态呈现生命周期操作和依赖",
    "工作区服务使用统一编辑表单和删除确认",
    "工作区依赖图编辑服务拓扑",
    "工作区服务调试展示真实阶段",
  ],
  "change-definition": ["创建 Change 时选择可选 Service"],
  "error-reporting": ["Preview integration reports the failing boundary"],
};

const scenarios: Readonly<Record<string, readonly string[]>> = {
  "agent-collaboration/context-materials": [
    "原生 Preview 返回大图片",
  ],
  "service-runtime/capture": [
    "Human 捕获 Preview", "长时间操作后保留正式材料",
  ],
  "service-runtime/owned-runtime": [
    "Host 崩溃后归属未知", "启动错误之后产生长堆栈", "启动失败后清理也失败",
  ],
  "service-runtime/preview-installation": [
    "不可变 Bundle 版本一次发布", "Preview Bundle 正在安装",
  ],
  "service-runtime/run-basis": [
    "Change 选择了 Service", "Service 引用另一个 Service 端口", "运行捕获后配置改变",
  ],
  "user-interface/change-workspace": [
    "预览返回原现场",
  ],
  "agent-tool-access": ["原生 Preview 返回大图片"],
  "change-definition": ["Project 配置了 Preview Service", "未确认与改变 Bundle 被拒绝"],
  "change-workspace-presentation": ["Preview 现场不因切换重载"],
  "managed-execution": ["Attempt 包含多个 Service Binding", "GUI 重启后启动 Preview", "Preview 与 Agent 分别停止"],
  "managed-json-persistence": ["不可变 Bundle 版本一次发布"],
  "trusted-evidence-candidate-gate": ["Human 接纳 Preview Capture"],
  "workspace-runtime": [
    "Change 选择了 Service", "Host 崩溃后归属未知",
    "Web 观察与释放遇到已撤销 lease", "运行捕获后配置改变",
  ],
};

const deferredCapabilities = new Set([
  "preview-runtime", "service-configuration",
  "service-runtime/control-session", "service-runtime/preview-target", "service-runtime/service-definition",
]);

export function isDeferredServicePreview({ capability, requirement, scenario }: {
  capability: string; requirement: string; scenario: string;
}): boolean {
  return deferredCapabilities.has(capability) ||
    requirements[capability]?.includes(requirement) === true ||
    scenarios[capability]?.includes(scenario) === true;
}

export const deferredBrowserFiles = ["**/workspace-settings.app.vitest.test.ts"];

export const nativePermissionsTest = "apps/desktop/src/features/settings/NativePreviewPermissions.browser.vitest.test.tsx";

export const nativeSequenceTests = [
  "quality/cases/contracts/native-directory-sequence.vitest.test.ts",
  "quality/cases/contracts/native-cua-agent.vitest.test.ts",
  "quality/cases/contracts/native-cua-official-loop.vitest.test.ts",
];

export const deferredVitestFiles = [
  ...nativeSequenceTests,
  "quality/cases/runtime/preview-tauri/*.vitest.test.ts",
  "quality/cases/runtime/service-bundle/*.vitest.test.ts",
  "quality/cases/contracts/{change-service-selection,native-capabilities,native-channel-lifecycle,preview-fixtures,preview-mcp-result,preview-runtime-resources,preview-startup,preview-window-identity,service-configuration-descriptor,service-runtime,service-templates,tauri-application-identity,tauri-preview-window-management}.vitest.test.ts",
  "quality/cases/contracts/preview-activity-projection.browser.vitest.test.tsx",
  "quality/cases/scripts/preview-release-packaging.vitest.test.ts",
  "tooling/build/src/prepare-local-preview-delivery.vitest.test.ts",
  "apps/desktop/src/features/settings/{PreviewBundlesPanel,TiltComponentPanel,startupTestProgressNodes}.vitest.test.ts",
  "apps/desktop/src/features/settings/PreviewIntegrationAction.browser.vitest.test.tsx",
  nativePermissionsTest,
  "apps/desktop/src/features/projects/previewBrowser/*.vitest.test.ts",
  "apps/desktop/src/state/{application/bundleConfiguration,project/previewActivity,project/serviceConfiguration}.vitest.test.ts",
  "apps/desktop/src/state/project/runtimeReads.browser.vitest.test.tsx",
  "previews/{tauri,web}/**/*.vitest.test.ts",
];

export const deferredRustTests = [
  "preview_browser::", "preview_bundle::", "preview_capture_files::",
  "preview_integration::", "preview_provider::", "preview_startup::",
  "service_bundle::", "workspace_tilt::",
  "base_component::tests::", "control_plane::preview::", "control_plane::exit::preview_tests::",
  "commands::app_exit::progress::preview_tests::", "commands::preview_agent_session::",
  "commands::preview_lifecycle::", "commands::preview_permissions::",
  "commands::attempt_runtime_remove::tests::",
  "commands::service_configuration::tests::", "commands::service_material::tests::",
  "commands::attempt_runtime_lifecycle::log_tests::",
  "commands::attempt_runtime_lifecycle::configuration_tests::restart_preserves_captures_of_removed_dependencies_and_removed_presentation",
  "commands::capture_files::tests::", "control_plane::preview_target::",
  "commands::preview_agent_operations::",
  "agent_runtime::session_controller::preview_takeover::tests::",
  "agent_runtime::web_preview_live_tests::", "agent_runtime::native_preview_live_tests::",
  "agent_runtime::preview_lifecycle_live_tests::",
  "_official_acp_observes_and_operates_preview",
  "commands::startup_test::", "commands::startup_test_resources::",
  "commands::startup_execution::tests::bundle_startup_checks_use_current_installation_and_keep_prerequisite_reasons",
  "commands::assistant_settings_tools::assistant_settings_tool_tests::service_",
  "commands::assistant_settings_tools::assistant_settings_tool_tests::catalog_isolates_bundle_schema_failure_and_projects_only_data_schema",
  "control_plane::managed_execution::tests::dependency_progress::actual_startup_dependency_failure_keeps_diagnostic_through_receipt_and_reopen",
  "control_plane::action_dispatch_tests::preview_capture_admission_persists_bound_identity_before_publication",
  "native_preview::capabilities::", "native_preview::channel::",
  "native_preview::indicator::", "native_preview::permissions::",
  "native_preview::sessions::", "native_preview::runtime::policy_tests::",
  "native_preview::runtime::tests::host_runtime_closes_liveness_and_reaps_after_success_and_failure",
  "commands::preview_runtime::", "change_runtime::tests::preview::",
  "action::preview_lifecycle_tests::",
  "runtime::catalog::tests::", "runtime::instances::tests::",
  "runtime::defaults::tests::", "runtime::preview_configuration::", "runtime::startup_tests::",
  "runtime_types::capture_identity_tests::",
  "recovery_services_retain_existing_dependency_edges_and_gate_agent_dispatch",
  "preview_and_policy_changes_preserve_completed_results_while_material_still_gates",
  "absent_service_fence_is_a_tombstone_and_identity_survives_activation",
  "core_assigns_service_ids_and_updates_only_existing_services",
  "service_deletion_rejects_dependencies_and_change_selection_before_removal",
  "service_envelope_preserves_opaque_configuration_and_rejects_legacy",
  "frozen_bundle_identity_and_envelope_version_are_required",
  "change_selection_expands_dependencies_in_ready_order",
  "new_nonempty_graph_requires_real_node_basis",
  "missing_dependencies_are_rejected_before_catalog_change",
  "store_round_trips_services_selection_basis_and_bindings",
  "historical_nonempty_empty_node_is_readable_but_cannot_enter_execution",
  "service_change_invalidates_only_its_setup_qualification",
  "service_qualification_is_configuration_scoped_not_branch_or_material_scoped",
  "preparation_basis_binds_opaque_configuration_and_workspace",
  "legacy_service_store_is_rejected_without_modifying_original",
  "runtime_identity_is_per_attempt_and_service",
  "invalid_default_target_input_is_rejected_without_reclassifying_stored_validation",
  "old_startup_attempt_does_not_inherit_new_run_qualification",
  "capture_for_an_old_attempt_is_not_current_but_responsibility_remains_unknown",
  "old_preview_attempt_cannot_continue_but_active_owner_is_not_declared_stopped",
  "preview_reads_no_session_facts_and_serializes_only_preview_fields",
  "preview_exit_projection_keeps_whole_owner_failure_unscoped_and_pending",
  "different_services_in_one_attempt_remain_independent_resources",
  "replay_response_projects_preview_without_rewriting_receipt_or_startup_identity",
  "service_observation_matching_rejects_changed_generation_or_state",
  "project_service_catalog_reads_only_selected_bundle",
  "service_schema_catalog_round_trips_through_production_mcp_transport",
  "preview_admission_records_original_attempt_basis",
  "preview_integration_command_identifies_one_exact_request_and_does_not_reapply",
];

const deferredDefinitions = new Set([
  "preview-fixtures", "preview-runtime-live", "preview-container-live",
  "preview-window-native", "preview-bundle-upgrade-live",
]);

export function isDeferredDefinition(id: string): boolean {
  return deferredDefinitions.has(id);
}

const vitestParked = (file: string) => deferredVitestFiles.some(glob => matchesGlob(file, glob));
const parkedStepArgs = new Set([
  "sdable-tauri-preview-integration",
  "workspace_tilt::progress::",
  "actual_startup_dependency_failure_keeps_diagnostic_through_receipt_and_reopen",
  "startup_progress_orders_dependencies_and_preserves_failure",
]);

function firstReleaseStep(step: TestStep): TestStep[] {
  if (step.args.some(arg => parkedStepArgs.has(arg))) return [];
  const parked = step.adapter === "vitest" ? vitestParked : null;
  if (!parked) return [step];
  const args = step.args.filter(arg => !parked(arg));
  if (args.length === step.args.length) return [step];
  if (!args.some(arg => !arg.startsWith("-"))) return [];
  const active = { ...step, args };
  if (active.source && parked(active.source)) delete active.source;
  return [active];
}

export function firstReleaseDefinition(definition: TestDefinition): TestDefinition {
  return {
    ...definition,
    steps: definition.steps.flatMap(firstReleaseStep),
    coverage: definition.coverage.filter(binding => binding.type !== "openspec-scenario" || !isDeferredServicePreview(binding)),
  };
}
