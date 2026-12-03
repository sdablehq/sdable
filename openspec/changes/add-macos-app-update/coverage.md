# Scenario coverage

状态（2026-10-08）：独立检查及已落地的安装交互已推广 [Current](../../specs/app-update/spec.md)，原有 12 个 Scenario 全部保留，现共 18 个。当前验证见 [检查与下载验证](check-download-verification.md)。下方早期表格属于历史批次，保留其当时未执行和失败边界，不作为当前实现状态。

## 历史记录

2026-09-26 Proposed 语义已调整：空闲下载完成不自动安装；用户决定重启时机，新版统一准备数据。以下已有实现/历史检查仅证明原边界；完整新 delta 的逐 Scenario 待验映射见 [统一 coverage](../consolidate-storage-and-unify-upgrades/coverage.md)。

| Scenario | Implementation / check | Proof limit |
| --- | --- | --- |
| 下载签名更新 | `app_update::download_app_update`; `app_update_tests::signed_update_download_and_isolated_install` | Real loopback transport/signature/isolated bundle; UI pending |
| 下载或签名失败 | Same integration test tampers downloaded bytes | Network disconnect recovery pending |
| 下载完成且空闲 | 待实现 ready 等待用户更新；原 install_if_allowed 为空闲自动安装 | 原测试不证明新语义，待重新验证 |
| 下载期间开始新会话 | `ExitCoordinator::admit`; `update_waits_for_atomic_admission_registration` | Registry critical section tested; real Agent timing pending |
| Human 确认或取消更新 | `AppUpdatePanel`; `update_fence_rejects_starts_and_exit_cancel_cannot_release_it` | Native dialog pending |
| 停止或持久化失败 | `stop_app_work` failures inhibit install | Host fault injection pending |
| 安装失败 | Tauri install error retains verified package and releases fence | Filesystem fault injection pending |

Current Spec is not promoted by these checks. All pending limits remain acceptance work.

`既有 Session 在安装时发送新 Turn`: `register_active_agent_turn` and the
AgentTurn action admission use `ExitCoordinator::admit`; the deterministic
`existing_discussion_and_change_turn_registration_obeys_update_fence` test uses
real durable SessionController registration for both Discussion and Change Sessions,
proves the pre-fence Turn is active, and proves a rejected post-fence registration
leaves durable Session state unchanged. Native just-submitted Agent cancellation
remains a coordinated integration check.

`Turn 已终态但 Action 回执尚待结算`: the shared project Turn stop boundary
synchronously calls the existing per-Session receipt reconciler after active
registrations drain. `terminal_turn_keeps_action_active_until_receipt_reconciliation`
reproduces the terminal-Turn/active-Action interval using real Core stores; existing
receipt tests cover persistence failure and replay. Rebuilt native busy retry
without the previous transient rejection remains pending.

Provider-owned background tool completion remains uncovered. The investigation
in `agent-tool-stop-investigation.md` proves one real graceful two-Session success
path, but does not satisfy `停止或持久化失败` or `下载完成且空闲`: completed Turns
may still own background terminals, and upstream terminal acknowledgements do not
propagate all local kill/wait failures. No Scenario is promoted by this evidence.

## Direct ACP connection closeout

| Scenario | Implemented boundary / checks | Limit |
| --- | --- | --- |
| Agent 连接仍未收敛 | exit snapshot includes `SessionController::connection_work_count`; existing unconfirmed install branch retains package; `connection_registration_obeys_fence_before_and_after_preparation` and `no_active_turn_does_not_make_owned_connection_idle_or_close_it_before_confirmation` verify inspection/fencing leaves stdin open | Conservative live-connection scope; not a Provider terminal inventory |
| 正常关闭连接与超时重试 | `AcpProcessOwners::shutdown`; real local EOF/wait, delayed-exit retry, abnormal-exit recovery tests | Direct Child exit only; arbitrary Provider descendants remain unproved |
| 连接替换与未完成关闭记录 | `retired_server_gets_eof_only_after_last_user_and_owner_survives_invalidation`; `rejected_session_close_keeps_registration_and_acknowledged_retry_does_not_drop_process` | In-memory App instance ownership; no cross-restart recovery protocol |

Ordinary cancel regression tests remain unchanged in meaning. The cancellation
fixture now advertises the session/close method it already implements, and close
callers assert its acknowledgement. No new model experiment or native update run
was performed for this batch. Historical Provider experiments are supporting
observations, not rerun proof of this implementation.

## 2026-10-08 检查与下载分离

| Requirement / Scenario | 实现与检查 | 证据边界 |
| --- | --- | --- |
| App 更新检查与下载独立 / 始终可重新检查 | AppUpdate 检查状态；更新界面测试覆盖初始、无新版、下载及 ready 状态 | 界面 12/12、Host 7/7；不推断正式渠道可用 |
| App 更新检查与下载独立 / 发现新版后显式下载 | Host 检查和下载入口；本机 HTTP 请求计数与真实签名包 | 真实本机 HTTP、临时密钥和包；只操作隔离临时目录 |
| App 更新检查与下载独立 / 检查失败与恢复 | 检查错误身份、失败清除候选、显式重试；界面错误投影 | 不修改更新源或绕过验签 |
| App 更新检查与下载独立 / 下载期间或完成后重新检查 | owner 保管下载快照及已验证包；检查与安装状态独立 | 检查成功不解除更新命令的安装未定门禁；全局业务门禁仍 Proposed |
| 安装复用应用停止权威 / 下载完成且空闲、空闲时点击更新并重启、确认期间新工作进入 | 当前实现、更新界面、确认范围及 ExitCoordinator 测试 | 历史原生证据只按原记录范围复用 |

剩余安装 delta 仅在完整 Current Requirement 上增加“安装未定期间保留全局业务准入”约束；尚无实现或通过证据。新版准备的三个 Scenario 仍为渠道级 Proposed。Catalog 绑定不替代真实原生、Provider 或发布验收。
