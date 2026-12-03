# Scenario coverage

This proposal adds eight Scenarios. Results below distinguish Host/Bundle fixtures from actual native UI and production Agent evidence. Current catalog bindings stay unchanged; no successful check implies Current promotion, installed release or Human Accept.

| Scenario | Verification target | Status |
| --- | --- | --- |
| 首次成功观察后显示标识 | Host connection and NativeSessions tests: no icon before binding/screenshot, failed observation remains disconnected, helper readiness precedes connected control; isolated actual window observation | Host tests passed; isolated actual native startup/display confirmed |
| 观察与等待保持连接投影 | Host persistent-connection tests and isolated native waiting/observation sequence; actual two-row popover and Host-derived connection-time Change.title snapshot | Host process/metadata tests passed; actual popover and idle visibility pending |
| 连接结束或驱动失效移除标识 | Existing PreviewSession/lease tests extended for disconnect, Turn end, revoke, runtime replacement, driver/channel failure and helper cleanup | Host lifecycle, lease and stale-owner tests passed; actual native teardown pending |
| 原生窗口可见性决定显示 | Isolated native hide/minimize/occlude/off-desktop and restore checks at the declared sampling boundary; unknown visibility hides; valid lease remains usable after presentation recovery | Pending native verification |
| 精确窗口移动与观察目标变化 | Isolated native move/resize/fullscreen/multi-screen and multiple-window checks; verified observation target and independent Change labels | Host target updates and isolated initial corner geometry passed; movement/multiple windows pending |
| 观察窗口消失后重新观察 | Close a temporary dialog, confirm helper stays alive and icon hides, then successfully observe parent/main window and restore the same connection; reused IDs require fresh observation; lost process generation requires reconnect | Host observed-target updates passed; actual dialog closure/re-observation pending |
| 标识 helper 失败时明确拒绝控制 | Failed spawn/readiness, helper death, reconnect and stale completion tests; subsequent control refused with diagnosis | Host fake-process failures, reaping and recovery passed; actual native helper pending |
| 标识保持非侵入与原生工具边界 | Target-source/title-bar zero-change check; actual Bundle entry/worker native protocol tests; real Agent through production PreviewSession | Bundle entry/worker and raw-result contracts passed; actual native UI and production Agent pending |

## Reused Current checks

- `cargo test --manifest-path src-tauri/Cargo.toml commands::preview_agent_session --no-default-features`
- `cargo test --manifest-path src-tauri/Cargo.toml control_plane::preview --no-default-features`
- `cargo test --manifest-path src-tauri/Cargo.toml native_preview --no-default-features`
- `node --test quality/cases/contracts/preview-window-identity.test.mjs quality/cases/contracts/native-capabilities.test.mjs quality/cases/contracts/tauri-preview-window-management.test.ts`
- Staged OpenSpec CLI: `validate show-preview-agent-indicator --strict`.
- `node quality/run-test-plan.mjs coverage` checks Current Scenario bindings only. This table covers the new Proposed Scenarios separately.

The `tauri-preview-window-management` contract uses fake Cua and WebDriver processes despite the existing catalog's native label; it is not actual native presentation evidence. `native-cua-agent.test.mjs` uses a real Claude ACP turn but supplies a preauthorized fixture channel, bypassing production PreviewSession connect/lease admission. It cannot alone establish the indicator's complete connection lifecycle.

## Initial Spec and bridge diagnosis, 2026-09-27

- Strict validation passed for `show-preview-agent-indicator`, using the repository's staged OpenSpec 1.10.0 CLI with the isolated worktree as cwd. No Current promotion was performed.
- All eight Proposed Scenarios have exactly one table row. `validateCatalog({testDefinitions, testPlans})` passed against the unchanged Current baseline: 1,492 Scenarios and 46 Test Definitions. Coverage presence is not implementation success.
- A temporary copy of current Service Bundle sources reproduced `Unsupported Service Bundle action` for all five native actions: `computer`, `capture`, `nativeScope`, `releaseComputer` and `nativeTool`. The actual persistent `worker.mjs`, connected to fake Cua, returned the same fatal error for its three admitted actions. This isolates the generic entry's missing action admission; no actual Preview, native window or real Agent was run.
- A first stdin-based reproduction was blocked by a module's CLI `realpath` check on the stdin `-` argv. Clearing that harness-only argv let the unchanged copied sources reproduce all eight dispatch failures. This is recorded as harness setup, not native product verification.

## Host and Bundle verification, 2026-09-27

The coordinating implementation run completed these checks against the shared isolated worktree:

- `cargo test --manifest-path src-tauri/Cargo.toml native_preview:: --no-default-features`: 16 passed, including seven new `sessions::indicator_tests` cases. Fake runtime/worker/helper processes exercise authorization without display, first confirmed observation, exact Host title with non-ASCII/quotes/newlines, ignored Agent title/scope injection, retained helper during waiting, observation target updates, unchanged raw Cua results, rejected observations, helper absence/rejection/early exit/death, channel failure, process reaping, disconnect and reconnect. A dead helper blocks the next input before the fake worker receives it. Old-owner cleanup and stale lease/runtime-basis calls leave the successor helper and channel usable.
- Existing `commands::preview_agent_session`: 5 passed; `control_plane::preview`: 9 passed. These retain Turn-ended handler rejection, reconnect failure semantics, fixed-target/lease validation and revocation behavior. The tests do not substitute for observing a real native panel during Turn completion.
- Existing Node window-identity, native-capability, Preview lifecycle and Tauri window-management checks: 32 passed. They use mocked process/native boundaries where declared.
- Eight added native Service Bundle dispatch tests passed; the combined entry/protocol group passed 26 checks including existing cases. The repaired six-action native allowlist covers `present`, `computer`, `capture`, `nativeScope`, `releaseComputer` and `nativeTool`, rejects other Bundle kinds, and preserves worker results and failure semantics. This verifies the actual generic entry/worker bridge, not merely direct Provider calls.
- Strict OpenSpec validation passed after the dialog-recovery clarification. All eight Proposed Scenario headings have exactly one coverage row; unchanged Current catalog validation passed at 1,492 Scenarios and 46 Test Definitions. Source-size checks passed.

The new Rust tests launch fixture processes and never create native windows. Their helper snapshot receipts prove Host metadata and lifetime decisions, not icon rendering, occlusion, platform process watchers or Agent completion. Isolated native and production PreviewSession Agent validation remain open below and in tasks.

## Native model and packaging verification, 2026-09-27

- Native helper and release packaging regressions: 8/8 passed. Four helper cases compile the actual AppKit executable and the geometry/protocol model, check conservative occlusion decisions and exact process binding, reject malformed snapshots, keep a disappeared observed window hidden while permitting a fresh observation, and terminate on Host EOF. These tests do not assert actual panel rendering.
- Storage distribution and compatibility regressions: 14/14 passed with the real repository-shaped published lock. Both primary and additional fixture paths map into the package namespace; foreign/malformed paths and modified migration or retirement checksums remain rejected. The baseline bytes are unchanged.
- Actual `node scripts/stage-preview-tauri.mjs` completed successfully. The staged `preview-tauri/preview-agent-indicator` executable and `preview-tauri/sdable-icon.png` exist, and `codesign --verify --verbose=2` passed for that executable. This proves local compilation/staging/signature consistency, not release notarization, installation or production Agent acceptance.
- Release routing regressions: 9/9 passed, including the SDable icon dependency on App and Preview Tauri and classification of the existing native storage test fixture. Packaging regression verifies the native helper/icon archive entries and that icon changes invalidate the Tauri package cache while retaining the Web cache.

## Isolated native findings and corrections, 2026-09-27

A real fixture run exposed two conditions that model-only checks had not proved:

1. A full-screen higher-level WindowServer overlay had a nonzero alpha but could not be treated as an opaque rectangular blocker. The helper remains at normal level; WindowServer now composes known higher levels above it. Same-level/unknown-level foreground geometry remains a conservative blocker, with regression assertions for each case. No application-name allowlist or elevated panel level was added.
2. A bare AppKit helper initially became frontmost during `NSApplication.finishLaunching` even though its panels could not become key/main. Startup now remains activation-prohibited through that call, then enables accessory presentation from the event loop. The packaged helper embeds its standard LSUIElement identity. A new actual WindowServer trace (`events-no-activation.jsonl`) observed the 30-by-30 ordinary-level badge at the target upper-right while both the frontmost process and key window remained the target. Switching to an unrelated ordinary-level application removed the helper panel from the on-screen window list.

The four native helper regressions passed again after these corrections. Actual Tauri staging and native executable signature verification also passed again against the updated source. These are isolated native startup/geometry/focus observations, not production PreviewSession or installed-release evidence.

## Remaining native acceptance boundary

Codex CUA could inspect/click the isolated target fixture, but could not select the separate bare helper application. A temporary .app test wrapper did not resolve helper selection reliably; its binding call stalled and was interrupted. No successful popover screenshot or icon/close-button interaction receipt was obtained, and no wrapper result is claimed as product verification. No installed SDable app or project data was used.

Actual popover interaction, movement/resize/minimize/dialog recovery, multi-window/multi-display/fullscreen presentation and a real Agent through production PreviewSession connect/lease admission remain open. The source, Host contracts, native model, isolated startup/focus observations and local packaging checks are engineering evidence only. The Change remains Proposed.
