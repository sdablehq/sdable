# Scenario coverage

| Scenario | Verification |
| --- | --- |
| Delete 或 Remove 的 Agent 对关闭无响应 | `change_cleanup_timeout_leaves_the_original_process_owner_pending` exercises the existing ACP owner with a non-exiting peer. `change_cleanup_retires_live_turn_and_rejects_late_writes` exercises the SessionController writer, live Turn removal, queue pause, late continuation rejection, retry, and isolation from another Change. |
| 会话清除期间读取已保存的证明复核 | `delete_cleanup_publishes_session_removal_with_receipt_and_preserves_review` runs Host cleanup against Project SQLite. It reads the Review and Session before cleanup, after a forced step receipt failure, and immediately after retry commits the Session cleanup, before final retirement. The original formal conclusion remains readable until retirement and the unrelated Change retains its Review and Session. |
| 删除未完成的 Change | `change_cleanup_removes_owned_turn_facts_and_preserves_peer_on_retry` deletes a Change Session with a completed Turn, a stored Part category and a pending action receipt through Core, reopens Project SQLite and repeats cleanup. The unbound Session retains its category and receipt. |
| 删除部分完成后明确恢复 | Existing Core cleanup receipt coverage plus repeated SessionController stop in the targeted regression. |
| 运行资源尚未结束时请求删除 / 多个独立 owner 中一项缓慢 / 目录处理耗时较长 | Existing worktree and Attempt cleanup paths remain in use. Current Catalog reports no direct bindings for these three scenarios. |

Systemd's service stop path also uses a bounded grace period with explicit process ownership. Its automatic escalation to a kill signal does not fit this operation. Delete and Remove instead stop waiting for the original owner after local Session deactivation. See [systemd.service](https://www.freedesktop.org/software/systemd/man/256/systemd.service.html#TimeoutStopSec=).

Executed on 2026-11-14: Host test compilation passed. Two targeted Host regressions passed, then seven registry and cleanup recovery tests passed (one test overlaps, for eight distinct passing tests). Strict validation passed for this Change and `create-draft-from-cancelled-plan`. The Current Scenario report generated successfully. The ACP subprocess was controlled by the test fixture. Native deletion against a real Agent remains unverified.

2026-11-25 的 init 写入隔离切片归属 project-data-isolation 的删除接纳并发场景。最初编译因 CleanupConflict 缺少原请求身份而返回 E0533；写入端按同一事务中的已登记请求构造结构化冲突后，Core 的 cleanup_fences_domain_writes_and_runtime_but_allows_same_delete_retry、session_admission_rejects_pending_cleanup_and_summary_preserves_unicode_empty_description、late_results_cannot_cross_cleanup_deleted_or_wrong_project_owner 各通过 1 项。第二项通过实际项目 SQLite 的 workflow control 写入回读被拒的原请求身份。此切片只覆盖所触及的普通写入入口。Change strict 在合入其既有条款修订后通过；未执行真实 Agent 与删除并发。
