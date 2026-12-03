> 2026-10-15 部分推广记录：“Attempt 日志区分尚未产生与读取失败”完整 Requirement（3 个 Scenario）已随 Attempt 系统契约推广至 Current，原 active 差量中的对应条款已移除。其他 Requirement 继续 Proposed。下文原实施记录和未验证边界保留为历史，不因本次推广改写通过结果；详见推广记录。

# Scenario coverage

映射为 Proposed 验证计划，不代表测试已经运行。Current 沿用既有 Catalog。

| Requirement / Scenario | 验证入口 |
| --- | --- |
| Attempt worker 分离共享材料与项目运行目录 / 共享安装与项目资源根不同 | workspace_worker::tests::worker_uses_shared_materials_and_project_resources |
| Attempt worker 分离共享材料与项目运行目录 / 材料位置缺失或引用不匹配 | workspace_worker::tests::worker_rejects_missing_material_location_and_frozen_reference_mismatch |
| Attempt worker 分离共享材料与项目运行目录 / 停止后显式重新启动 | workspace_tilt::tests::live_preview_stop_start_reuses_workspace_and_releases_supervisor；既有 ownership / startup_tests 回归 |
| Attempt 日志区分尚未产生与读取失败 / 启动失败发生在日志产生之前 | runtime_log::cursor_tests::unproduced_log_is_empty_until_first_output；preview_provider::tests::unstarted_service_logs_are_empty_and_later_output_is_readable |
| Attempt 日志区分尚未产生与读取失败 / 等待后首次产生日志 | 同上 |
| Attempt 日志区分尚未产生与读取失败 / 已读文件消失后恢复 | runtime_log::cursor_tests::append_rotate_truncate_and_missing_are_explicit |

相邻 Current 回归：runtime_log::host_diagnostics::view::tests::failed_history_read_keeps_source_identity_and_explicit_retry_recovers_original_content 验证必需诊断历史缺失仍失败；applicationErrorResults.test.ts 保留现有真实错误投影规则。launch::bundle_root_tests 验证共享路径通过实际启动 gate 传入子进程。

实际命令、结果与未验证范围见 verification.md。
