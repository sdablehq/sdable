# Preview 退出覆盖

本轮状态：用户已要求按重审方案实施。以下 2026-09-30 已有内容描述前一版差量与局部证据；完整验收以 [orderly-exit-plan.md](orderly-exit-plan.md) 和 coverage 的 E29–E42 为准。尤其必须补齐协议错误、Turn lease release、busy、deadline/Drop、leader 已退出但后代存活等链路，不能用新 close API 的测试代替它们。

2026-09-30：当前行为与映射以 [application-exit delta](specs/application-exit/spec.md)、[coverage-plan.md](coverage-plan.md) 的 E29–E31 和 [validation.md](validation.md) 的本轮记录为准。首轮直接正常关闭；pending 显示通知，明确 force 后才升级。Bundle shutdown 返回 stopping 时保留 process record 和 frozen Service，不发布 settled receipt。Root owner 的效果与 Binding 结算使用同一实例锁。

自动证据覆盖 Node 真实合作/拒停子进程、原生/浏览器辅助 owner、Tilt group、Rust Preview 状态/失败身份与 Bundle settlement。它们不等同于已安装 App、真实 Agent 或完整 Dock 验收。旧 Bundle 若未实现 shutdown 会明确拒绝协议；需与本轮 App、Web/Tauri Bundle 一起更新，不能偷偷回退到会强杀的 stop。

## 2026-09-23/24 历史记录

以下保留当时的确认流程与测试结果，仅用于追溯；其中首轮确认语义已被当前 delta 替换。

Scope: application-exit / 应用退出覆盖全部 Host Preview 绑定. Extends the existing exit delta; no Current promotion or Human acceptance is claimed.

| Scenario | Automated evidence | Remaining boundary |
| --- | --- | --- |
| 无 Session 但存在 Preview | `control_plane::exit::preview_tests::preview_without_sessions_requires_confirmation_and_cancel_keeps_it_running`: Preview-only activity enters the existing confirmation fence, cancellation reopens admission, failure retains the fence and permits explicit retry | Real desktop Cmd+Q and cancellation with running Preview |
| Preview 所属项目已移除 | `preview_inventory_includes_removed_projects_and_retains_failures_until_settled`: persisted bindings from multiple projects are enumerated without ProjectRegistry; stopped bindings drop out | Real desktop removed-project cleanup |
| Preview 停止失败后重试 | Same inventory test retains CleanupFailed; `stopped_projection_with_tilt_owner_still_blocks_exit` retains unresolved ownership despite Stopped projection; existing native Bundle tests exercise process stop and retry | Real desktop error dialog and full Host-to-Provider stop |

Exit snapshot and confirmed shutdown share `pending_preview_bindings`; shutdown reuses `stop_runtime_binding`, frozen service basis, Tilt ownership verification and Provider stop. A final inventory check prevents allowing exit with remaining bindings. This also applies to signed App installation through the already shared `stop_app_work` boundary. No new Agent arguments or lifecycle are introduced; Preview started by Human or Agent has the same Host binding. Authenticated Agent-to-desktop end-to-end replay remains unverified.

macOS Dock Quit reaches AppKit's `applicationShouldTerminate:` rather than Tauri's cancellable `ExitRequested` event. The native adapter cancels that immediate termination and submits `AppHandle::exit(0)` so the existing Host review and Preview cleanup own the decision. E15 in `coverage-plan.md` remains the native acceptance gate; source and Host tests alone do not prove the Dock interaction.

2026-09-23 isolated native acceptance: a separately identified macOS App loaded a synthetic pending Preview binding with no live resource owner. Both `⌘Q` and the application menu's AppKit `terminate:` item displayed the same Host confirmation with one Preview; cancelling preserved the App and binding. Confirming against the deliberately incomplete binding kept the App open and displayed the Attempt/Service cleanup failure. This verifies the native menu bridge and failure gate, not direct Dock clicking or successful teardown of a live Preview process. The E15 direct Dock and live resource acceptance remain pending.

## Validation

- OpenSpec strict validation: passed for `unify-managed-process-execution`.
- Scenario coverage catalog generation: passed; the added active-delta scenarios are mapped in the table above (not promoted into Current coverage).
- `cargo test -p sdable-desktop control_plane::exit --no-default-features`: 9 passed.
- `node --test tests/contracts/preview-lifecycle.test.ts`: 6 passed, including in-memory Agent wire contract; not an authenticated Agent run.
- `node --test runtime/service-bundle/native.test.mjs`: 3 passed with real temporary processes and loopback endpoints.
- TypeScript app check on isolated HEAD plus this change: passed. Full shared-workspace `tsc -b` is blocked by concurrent `changeDetailStatusPresentation.ts` execution-state type errors; no unrelated files were changed to bypass them.
- Native Cmd+Q, installed App and signed update replay remain pending. The running local App binary predates this change; these checks do not upgrade it.
