# Scenario coverage

| Requirement / Scenario | 可执行验证 |
| --- | --- |
| Tauri Preview 的接入与启动共享托管目录解析 / 默认布局的接入与启动 | `project::tests::default_and_nested_projects_select_the_owning_frontend_package`、`plan_is_read_only_and_apply_shape_becomes_ready`；Bundle 检查的 default fixture；Provider 的 `generated Tauri identity is instance-specific and leaves source intact` 核对实际子进程环境、独立 identifier 和源文件。 |
| Tauri Preview 的接入与启动共享托管目录解析 / 唯一嵌套布局的接入与启动 | `default_and_nested_projects_select_the_owning_frontend_package`、`discovery_excludes_dependencies_builds_and_ignored_projects`、`discovery_depth_is_bounded_and_explicit_paths_can_select_deeper_targets`、`nested_layout_plans_only_the_resolved_application_and_frontend`；Bundle nested fixture；实际 Attempt 只读目录解析与隔离配置生成。 |
| Tauri Preview 的接入与启动共享托管目录解析 / 显式目录确定所选目标 | `ambiguous_projects_recover_with_explicit_application_and_frontend_paths`、`invalid_explicit_paths_do_not_select_another_existing_project`；Bundle 协议环境透传、双目标选择和父进程环境隔离。 |
| Tauri Preview 的接入与启动共享托管目录解析 / 目标缺失歧义或越界后重试 | `missing_material_can_be_corrected_without_cached_failure`、`explicit_paths_and_symlinks_cannot_leave_the_selected_service`；Bundle 歧义/缺失诊断、拒绝时不发布隔离配置、显式修正后重试及已有冲突材料保留。 |

Rust 测试位于 `previews/tauri/integration/src/project/tests.rs` 和 `tauri_preview_integration_tests.rs`，由语言原生发现执行。Bundle 检查位于 `quality/checks/check-preview-integration.ts`，沿用 Catalog 的 `preview-runtime-live` 定义；Provider 回归沿用 `quality/cases/contracts/preview-startup.test.ts` 及既有 Catalog 入口。本次不向 Current Catalog 伪造 Proposed Scenario 身份。

映射不是执行证据。实际命令、结果和未验证范围见 [verification.md](verification.md)。Current 中的托管目标、接入材料保护和实例身份隔离规则继续适用；原生与真实 Agent 验收不得以 fixture 代替。
