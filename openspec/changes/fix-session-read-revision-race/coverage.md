# Scenario coverage

| Proposed Scenario | 邻近可执行测试 |
| --- | --- |
| 打开会话期间后台更新推进版本 | `session::transcript::tests::read_marker_merges_stale_revision_without_overwriting_session_updates` |
| 读取后新增内容仍未读 | `session::transcript::tests::read_marker_merges_stale_revision_without_overwriting_session_updates` |
| 并发读取请求乱序到达 | `session::transcript::tests::read_markers_merge_out_of_order_without_revision_churn` |
| 非法读取请求保留状态和错误身份 | `session::transcript::tests::invalid_read_markers_preserve_state_and_typed_failures` |
| 已读提交失败后重试和重启 | `session::transcript::tests::read_marker_commit_failure_retry_and_restart_preserve_receipts` |

测试位于 `crates/sdable-core/src/session/transcript/tests.rs`，由被测 owner 的 `#[cfg(test)] mod tests` 原生发现。完整套件仍由已有 Catalog `core` 入口拥有；此 Proposed delta 不改写 Current 的 Catalog 绑定或 Scenario 基线。测试发现不等于执行通过，实际结果另记于 `verification.md`。

保留既有 `session::tests::transcript::read_marker_counts_host_occurrences_and_rejects_future_sequence`，确认原读取范围与回执契约继续成立。真实 App 点击、Provider 执行与 Human Accept 不由这些测试推断。
