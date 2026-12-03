# Scenario coverage

> 2026-10-18 MCP 衔接已按 [Current 工具结果](../../specs/agent-tool-access/spec.md)、[Current 错误报告](../../specs/error-reporting/spec.md)、[Current Ready](../../specs/ready-acceptance/spec.md)及 [Current Evidence](../../specs/trusted-evidence-candidate-gate/spec.md)收敛。实际执行、保留失败及 Provider/原生未验证范围见本次实施记录；下文旧验证仍只覆盖原阶段，不代表本 Change 其余差量已推广或全部 Catalog 通过。

状态：结构化错误、Runtime10/layout3 切换和已实施的准入收敛具有原批次实际回归证据。2026-09-30 收口将三项未实施的宽松检查/自动退役提案移出本 Change，保留现有生产行为。本次仅将已有执行证据的 storage-compatibility 部分推广 Current；error-reporting/release-verification 差量继续 Proposed，不声称完整安装版或 Human Accept。

## Error propagation

| Active Scenario | Executed proof |
| --- | --- |
| Module failure traverses storage and recovery | Core native SQLite/serde/IO causes through Session, Authority, Work, configuration, managed storage and Project preparation; Host command/snapshot projection. Final Core 651 library tests plus one CLI test; Host 601 tests. |
| Offline conversion projects its original failure | `convert-project-data::tests::real_preflight_failure_reaches_operator_output_with_its_io_cause`, one executed CLI test. |
| Registry publication cannot confirm target existence | Core Project import/publication tests preserve the initial error and secondary inspection failure without deleting companion records on unknown target existence. |
| Startup observes an already classified failure | Host startup/init tests preserve the original code/data with observation scope; startup object/step snapshots project that envelope. |
| Failed work retains diagnostics across receipt recovery | Core Action/Ready receipt and Host turn-settlement tests retain diagnostics during restart and repeated queries without replay; app-exit receipt consumers reuse the original envelope. |
| Native Preview worker returns a causal failure | Eight Node runtime diagnostics tests include actual entry/worker processes and native spawn errors; Host response/runtime and no-replay contracts passed. |
| Runtime recovery also fails | Runtime writer-lease and Rust process/import cleanup tests keep primary failure plus separate handling evidence. |
| Asynchronous UI consumer receives a structured rejection | `structured-error-consumers.spec.ts`: actual browser project/runtime/chat display, copy and successful retry; one passed. |
| Structured error survives frontend causal wrapping | Final Node contract group: 33 passed, including original identity/data, native cause/name/code, redacted stack, cache eviction and repeated presentation. |

## Storage conversion and admission

| Registered boundary or active Scenario | Executed proof / remaining boundary |
| --- | --- |
| Application legacy seven JSON sources → application 1 | Adjacent application_storage tests use registered archived source values, completed-receipt reopen, pending/restore checksum refusal and typed-callback retry. Passed in Host suite; no user application data touched. |
| Runtime raw 8 → managed 9 | Frozen raw-source conversion tests preserve the exact intermediate version and payload. Historical source definitions do not deserialize through Runtime10 defaults. |
| Runtime managed 9 → 10 | Adjacent runtime_v10 tests consume the nonempty fixture emitted by unmodified historical Core b08edd5b6; frozen Runtime9 source validation rejects unknown nested fields, wrong owners and malformed values; exact payload comparison allows only the six diagnostic additions. |
| Project layout 1 → 2 | Core agent_history tests prove the old boundary still publishes layout2/Runtime9. Host serial package proves the formal intermediate publication and subsequent 2→3. |
| Project layout 2 → 3 | Adjacent project_layout_v3 tests exercise the real transaction, failed verification rollback, source preservation and reopened target. The full collection publisher and restore paths reuse this converter. |
| 1→2→3 and raw 8→9→10 preparation | Core historical-producer/preparation tests and 13 Host storage_upgrade tests prove formal per-step versions, failure/lost response, settlement and retry from the last committed version. Twelve SQL outputs from two actual old executables preserve Session history and business receipt JSON, then reopen without another conversion. |
| Incomplete or unknown source is not defaulted | Frozen Runtime9 shape tests, registered-chain tests and damaged owner/schema/payload tests reject before publication or retain the last committed version. |
| Current data opens without historical proof | Historical audit variants preserve absent/unknown/malformed completed audit rows; configuration read ignores historical row SHA while retaining owner/version/envelope and revision/CAS. No audit rows are rewritten. |
| A completed Project backup restores independently of its old executor | `completed_backup_restore_uses_receipt_and_snapshot_not_historical_executor_bytes`：Core Project 完成态备份恢复使用不同历史执行器摘要时仍保留原回执和快照，并拒绝原计划/目标不一致或备份改变。该结果不适用于 Host App 准备代次回滚；后者仍要求原执行器且拒绝覆盖后续业务写入。 |
| A conversion checks its own contract | Exact business payload preservation, SQL transaction/collection rollback, Runtime target validation and target business readback remain exercised by Core tests. Extra SQLite trigger rejection remains in production; the unimplemented relaxation is outside this Change. |
| 项目恢复持有自身停写门禁 | 2026-09-30：真实 `ProjectExecutionStopGuard` 邻近测试覆盖自身准入、外部 start/removal 拒绝及错误释放后重试；所属 `storage_maintenance::` 实际 16 项通过，既有 execution stop 回归 9 项通过。第九轮原生 full 1/1 通过，实际完成来源变化拒绝、重新确认、显式恢复和同一构建的真实 Agent 重启续接；见[本轮记录](../consolidate-storage-and-unify-upgrades/closeout-verification.md)。 |
| Repeated version observation is lightweight | Host package reads the formal version without full preflight and obtains steps from declarations; per-boundary validation and settlement tests passed. Current inspection no longer computes the collection checksum. |

此前自动审查未批准的 Current 递归/旧发布元数据检查放宽、自动暂存退役与跨执行器 Sealed 恢复、额外 trigger 放宽均未实施；本次从 active delta 撤出其尚未成立的要求，保留现有检查和明确的恢复边界。它们不再计作本 Change 已承诺但被误写为支持的 Scenario，也没有将拒绝结果改记为通过。

Per-step review uses the actual `registered_steps` declarations and Rust module discovery. Registered-chain tests prove continuity and missing-executor refusal; they do not claim to detect every future migration lacking tests. Owner test review and actual execution remain required. No per-file unit-test allowlist was added. Unchanged frozen historical tests retain their existing executable locations.

## Exact verification

Logs are local engineering artifacts under `.test-results/structured-errors/` (ignored, not a new product authority).

| Command / evidence | Result |
| --- | --- |
| `cargo test --locked -p sdable-core` — core-final.log | 651 library tests + one CLI test passed; two explicitly ignored live tests excluded. |
| `cargo test --locked -p sdable-desktop -- --test-threads=1` — host-final-serial.log | 601 passed; 42 explicitly ignored native/Provider cases excluded. |
| `cargo test --locked -p sdable-desktop storage_upgrade::tests:: -- --test-threads=1` — host-upgrade-final.log | 13 passed after the completed-backup correction. |
| Node module-errors, error-projection, startup-error-presentation, project-entry-errors, session-message-queue and runtime error-diagnostics — node-final.log | 33 passed. |
| `node node_modules/typescript/bin/tsc -b` — types-final.log | Passed. |
| Playwright structured-error-consumers, one worker — browser-final.log | One passed; used the already installed Playwright browser. |
| Quality source boundary, source size and storage writer ownership — boundary-final.log, size-final.log, writers-final.log | Passed; 91 writer boundaries, existing 1000-line limit retained. |
| OpenSpec all strict and Current Scenario bindings | Final strict check covers all 62 items; the final log is recorded before commit. Current error-reporting/storage-compatibility/release-verification: 53 Scenarios, zero missing Definition bindings; binding is not execution evidence. |
| `node --test` storage-compatibility, storage-distribution and session-history-provenance — manifest-contracts-final.log | 16 passed; guards still reject altered published steps and unsupported sources. |
| `node scripts/package-tauri.mjs app` — package-verified.log | Passed: source boundary, frontend/Runtime staging, release Rust compilation, App bundle, artifact isolation and 16 delivered application/Core formats. Combined manifest verification passed 19 formats including Runtime. |

The earlier parallel Host run had four shared-global-state collisions (process registry counts, process-wide exit observation and Bundle operation lock). All 601 Host tests passed in the serial run. The failing parallel run is retained in rust-final.log; no production check was weakened to make it pass. Test isolation remains a limitation of the parallel suite.

原生 App、真实 Agent 和 Human Accept 仍是独立证据层。三项未实施扩展的范围决定见 [design.md](design.md)；新构建的测试结果不得由上述旧日志替代，也不代替 Human 决策。

## Development compatibility declaration

The first final package produced the App but failed its unchanged compatibility gate because the repository development lock still recorded earlier converter digests and older current versions. The final lock is exported from the actual built executable and runtime declaration. Six existing digests changed truthfully (the app retired-route converter and five Core legacy JSON routes); their IDs, source and target boundaries are unchanged. Existing source support, owner scopes, retirement declarations and frozen fixtures are retained. The lock also records the actual app/layout registrations, Runtime10 and Session17 support already present in the verified executable. No data version was reset and no user receipt, database or backup was changed. This is the explicitly scoped pre-v1 development declaration update, not permission to silently replace a released v1 migration identity. The complete packaging pipeline then passed.

## Diagnostic fidelity batch (2026-10-17, Proposed)

| New Scenario | Actual proof / remaining boundary |
| --- | --- |
| Native cause reaches local readback and copy | Core error::29 actual leaves passed in frozen Catalog (including native type/identity/schema); final Host diagnostics16/16 and actual ACP remember_failure/worker/wire/log producer passed, preserving real rawOsError plus instance/observation/phase/connection. Node actual worker/entry+UI consumer suite34 passed. Packaged native copy entry was actually attempted but rejected before App start (8.0GiB<10GiB); native UI copy remains unproved. |
| Third-party collection fails or repeats | Core real Display/source failures, module/newtype identity, cycles/depth/UTF8 budget passed; adjacent Node getter/index/length/revoked Proxy/ownKeys failures, global causal/handling priority, deep ID stability, historical missing ID and later owned context/handling passed. Host native response9/9 confirms captured Display count1 and genuine serialize/send protection. |
| Disclosure and record budgets preserve useful evidence | Final Host diagnostics16/16 includes text and non-string container record budgets/secret policies, complete valid JSON and deepest real cause; Node34 includes quoted/escaped JSON redaction and actual producer path. UI raw copy contract passed; it does not prove native clipboard. Shared Rust→Draft07 schema→TS consistency checked. |
| Partial history and later handling remain distinguishable | Final Host diagnostics16/16 includes missing active+oldarchive identity, in-process rotation recovery, restart empty-active retained history, partial tail→append, memory-new handling vs old disk; task supervisor13/13 and startup1/1 passed. Native restart/copy was not executed. Real Codex response-stage partial proves3calls/no replay, Host response vs real MCP stdio complete-data equality and2ACP failed-tool facts; overall live failed at Session close and caller-left did not start. |

Exact commands, exit codes, frozen Run and post-freeze recovery revision boundaries, failed attempts and partial receipts are recorded in diagnostic-fidelity.md（内部记录未随公开源码发布）. Full Core Catalog remains920/12/1 failed, complete Host was not executed; closing focused3/4 failed and original busy-child failed again alone. Global OpenSpec remains113/1; this Change strict validation passed. Current automatic coverage/baseline25stale IDs and these4Proposed manual mappings are distinct. Only Codex was actually attempted; no other Provider or Human Accept proof is inferred.

## ACP close projection follow-up (Proposed, 2026-10-17)

| Scenario / authority | Minimum proof and actual status |
| --- | --- |
| ACP close projection preserves unconfirmed owner and real failure | Adjacent `acp_process/registry_tests.rs` final 4/4 passed: actual owned Child reaches bounded pending, repeated stop retains occurrence/observation and notification count1, same owner later reaches exit0 with no force; native Provider/reader IO failures keep their source ID/rawOsError and existing runtime context. A barrier forces O1 capture → actual O2 retry → O1 projection and proves the original failure/observation cannot be rewritten. Production `CommandError` and `project_action_failure` feed actual Project DB receipt persistence/reopen with full envelope equality. Final post-delta command: `sh .test-results/diagnostic-fidelity/run-batch1-host.sh agent_runtime::acp_process::registry::tests`, exit0; raw `batch1-host-snapshot-verified.log`. |
| Current agent-connection: 同一连接经两个入口串行关闭 / 正常关闭宽限结束 / 关闭失败能够定位所属连接与阶段 | Lifecycle regression, not a new lifecycle delta: final `ConnectionClose.vitest.test.ts` 4/4 passed, including real two-process adapter/app-server EOF, early close, spawn-error close, exit/stdio distinction and one fallback; the fixed-upstream `node connectors/codex/scripts/build-codex-acp.ts` completed typecheck, upstream17/local8 tests and bundle production (`batch1-codex-build-verified.log`). The resulting artifact SHA256 is `a96d460a00f3920a7fdf0d0968d4ff7a87c806400810ddf7073f4119e76d7a47`. Existing owner remains responsible for Child/resource/readers settlement; timer cancellation alone is not full-close proof. Final ownership group14/15, exit101, retains the unchanged F_GETFL65537 vs1 assertion (`batch1-host-ownership-final.log/.exit`); no baseline execution or root-cause claim is made for this failure. Real IO→Host log producer1/1 passed, exit0 (`batch1-host-native-log-final.log/.exit`). The post-merge live command pointed at the patched artifact but could not link the Host test binary (`No space left on device`) before executing; no real Provider request ran. Raw output is `real-codex-fixed.log`; there is still no repaired real Codex live proof. |

This follow-up does not replace the previously recorded failed Core/full-Host/native-copy/global checks. Current automatic Catalog coverage and Proposed manual mapping remain separate; no Current promotion or Human Accept is inferred.

Final Batch1 strict command `node apps/desktop/.runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate complete-structured-error-propagation --type change --strict` passed, exit0 (`batch1-openspec-final.log/.exit`). All Batch1 raw logs live under the ignored `.test-results/diagnostic-fidelity/`; the earlier malformed patch/typecheck failure remains `batch1-codex-build.log`, the earlier ownership14/1 remains `batch1-host-ownership.log`, and pre-final focused logs are retained. The final builder and registry commands were a serial parent invocation that exited0; no separate per-builder exit file was recorded. No full Host/Catalog, native App, repaired real Provider or Human proof is inferred.

## Final closeout validation (2026-10-18)

| Scope | Actual result and boundary |
| --- | --- |
| Core Catalog definition | Run `2026-10-17T16-16-49-995Z-ca3c83f2` ran 932 Core tests: 932 passed, 1 skipped. The next Host step failed before test execution because Cargo could not write `objc2-web-kit` metadata (`No space left on device`, OS error 28); Catalog outcome is `failed`, definition `incomplete`, so this is not a Host assertion failure. The run used the explicitly supplied task-local Host binary, but Run Store still records its prebuilt-input provenance as unproven. |
| Frontend production build | Run `2026-10-17T16-32-34-497Z-652b2357` passed `frontend-build` 1/1, including production build, quality-boundary check and chunk check. |
| Remaining proof limits | After the Host compile stopped, available disk was 3.5 GiB, below the Native App preparation gate of 10 GiB; Native App and repaired live Codex proof were not run. No Human Accept or Current promotion is inferred. |

## Typed input boundary hardening (2026-10-19)

复用 Current 的 Typed error crosses another module、Native and Agent consume the same failure、Handling fails while propagating a failure、Structured diagnostics survive presentation，以及 Proposed 的 Module failure traverses storage and recovery。编译边界约束、实际执行和限制见 [typed-input-boundaries.md](typed-input-boundaries.md)；不以旧验证结果代替本批执行。
