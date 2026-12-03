# Structured errors and bounded storage admission

This document records the bounded implementation plan and evidence for the active delta. Current Specs and the active deltas remain the behavior authority. Passing engineering checks does not establish Human Accept.

## Scope and invariants

- The owning module classifies an error once. Native IO, serde and SQLite failures remain standard causal sources; commands, receipts, events and UI project the same identity and diagnostics. Cleanup or reporting failure is separate handling evidence.
- Supported storage means application-produced data and explicitly registered imported formats. Normal interruption, failed IO and restart are supported. Arbitrary external edits to internals do not create a repair or compatibility promise.
- Ordinary opening validates formal ownership, supported version and the actual reader's format. Completed migration ledgers and old executable fingerprints remain audit facts; they do not grant or deny normal opening. Stored audit rows are not rewritten to make a check pass.
- Actual mutation retains writer exclusion, owned-path protection, source admission, atomic data/version commit and target readback. Lightweight progress observations do not repeat whole-collection hashing or business-history audits.
- New persisted diagnostic fields require Runtime 9 to 10 and Project layout 2 to 3. Historical source definitions remain version-specific. Live executor fingerprints reflect actual changed source bytes; frozen fixture bytes and stored receipts remain unchanged.

## Grouped findings and repair boundaries

| Group | Earliest confirmed loss or false rejection | Unified repair |
| --- | --- | --- |
| Internal errors | Native exceptions are flattened before Core or Host can classify them; already classified failures are wrapped as unrelated errors. | ErrorInput and existing owner errors carry source; upper scopes propagate identity. Session, Authority, Work, configuration, Project, Runtime, import, Evidence and OpenSpec direct callers use the shared contract. |
| Secondary failures | Cleanup, lease release or failure recording replaces the initial exception. | Keep the primary and attach handling failures through the existing diagnostic model. |
| Process and UI | Workers or async state retain only summary text, so the diagnostic consumer cannot recover the original cause. | Preserve diagnostics through Node transport, Host response/event/receipt, frontend state and the actual display/copy consumer. |
| Persisted Runtime shape | Diagnostic fields added to current DTOs make real Runtime9 values fail exact roundtrip. Historical readers accidentally reference the new mutable current identity. | Register Runtime10/layout3; bind old readers to a frozen Runtime9 model and layout2; use a real nonempty old-producer fixture and adjacent converter tests. Runtime10 target validation retains the full current reader contract. |
| Completed-data admission | A completed Session checksum changed when source/tests moved; completed ledger proof and configuration row SHA can reject otherwise readable data. | Ordinary opening no longer requires completed-ledger rows or row SHA equality. Preserve formal schema/owner/version checks and write revision/CAS. |
| Repeated observation | Host committed_version, validation and registration each call full Project preflight. | Read formal version cheaply; obtain registration from declarations; validate at required input and committed-output boundaries. No claim that all Core internal verification executes only once. |
| Committed-step settlement | A database publication can succeed while receipt completion fails, leaving the next step blocked by the prior request. | Project package settles the exact original matching receipt after target validation and before advancing. No new conversion or executor substitution occurs during settlement. |
| Historical Project backup restoration | Completed Project backups were revalidated against today's conversion source digest even though restoration never resumes that old converter. | Validate exact original plan/receipt binding, backup identity/content and the newly converted target. Do not rewrite history; pending executor checks remain. Host application-generation rollback retains its separate original-executor and no-later-write restrictions. |
| Step display | Historical split preparation advances phases without identifying the newly committed boundary; failure can be shown on the prior step. | Project committed versions drive completed-step projection, with the next active step receiving the current phase. Version observation alone cannot declare a failed object complete. |

The complete historical producer tests use twelve outputs from two actual old executables. They preserve audit rows and business receipts while executing the real 2 to 3 conversion, then prove the next open performs no conversion. Missing business tables, wrong owners and unreadable Runtime payloads remain rejected.

## Serial execution and restore

Core plans one adjacent formal layout publication at a time. The full prepare operation repeats inspection only after the previous step is committed; the Host package requests exactly one declared boundary. Split or layout1 first produces layout2 with Runtime9, then a separate publication produces layout3 with Runtime10. Progress and retry use the last formal committed version.

Explicit Project backup restore remains the existing complete-collection replacement operation. It builds its unpublished target from the selected backup, reuses the same adjacent Runtime/layout converter where required, verifies the current target, and publishes one consistent restored collection with fresh configuration revisions. Temporary restore data is not presented as a formally committed upgrade. No user backup is changed. Preparation continues normal version admission after an interrupted restore settles. Host application-generation rollback remains a separate operation and is not broadened by this Project contract.

## 未实施提案及本次范围决定

2026-09-30 收口按现有受支持来源与恢复责任定稿：以下三项保持未实施，并从本 Change 的 active delta 中撤出。第一项没有确认正常有效数据被误拒，第二项仍采用原执行器约束及已建立的显式恢复路径，第三项没有正常生产者。决定不实施这些扩展没有绕过此前自动审批拒绝；原审查事实与生产检查继续保留。未来若需改变，应以具体受支持失败场景、独立 delta 和完整恢复证明重新提出，不沿用本 Change 的通过记录。

Automatic approval review refused three broader proposals; all three existing checks remain in production:

1. Let already-current formal data skip recursive unrelated tree inspection and obsolete preparation/import metadata validation. Current full-collection hashing has been removed, but these two existing checks remain; the broader proposal has been withdrawn from this Change.
2. Automatically retire an obsolete Preparing/BackedUp attempt, remove only owned unpublished staging and replan; allow Sealed publication recovery to rely on original receipt/target identity without current source-code equality. Existing pending executor checks remain. The implemented step interface and exact receipt settlement do not relax them.

3. Permit an extra SQLite trigger while the required schema is otherwise valid. The reviewer identified unvalidated write-time behavior, so the existing rejection of extra triggers remains. Required schema comparison is semantic rather than exact DDL text; a harmless extra column is accepted.

The concrete review artifacts are `.test-results/structured-errors/admission-scope-review.md` and `preparation-recovery-review.md`. They are review notes, not behavior authority. The unused unpublished-discard helper was removed from production; its unapproved draft is retained only in the ignored review output directory.

## Ownership and integration

The isolated branch includes init 079336482. The pre-integration changes are retained in recovery stash 64dde3e277ee6e38409fa7aef6956093d2092a5f. No external Session-history chat is messaged. Earlier separate history work is integrated locally and its active delta is updated to agree with normal-opening policy.

Root owns shared error contracts, Core execution/preparation/restore/abort, Spec and coverage coherence, grouped verification and Git closeout. Producer agent owns Session/Authority/Work/configuration error adapters. Cutover agent owns version-specific readers, registration, database cutover and their tests. Host agent owns package execution and startup progress/settlement. Agents do not run competing Cargo builds or commit partial batches.

## Verification checkpoint

Final results and exact commands, including the successful complete App packaging pipeline and truthful pre-v1 development declaration update, are recorded in coverage.md. The final full Core run passed 651 library tests plus one CLI test. The Host parallel run exposed four shared-global-state collisions; the full serial Host run passed all 601 tests, with 42 explicit live/native cases ignored. The final completed-backup regression passed with Core; the 13 affected Host upgrade tests, 33 Node contracts, TypeScript and the browser display/copy test passed after the last corrections.

The process-count assertions observe a global registry; other tests can launch processes between their reads. The Bundle delivery test shares an operation lock, and the exit test observes process-wide active work. These are recorded as test-isolation limitations, not patched by loosening production rules. Serial Host execution is the coherent full-suite evidence for this batch.

The final bounded review also verifies the queue/material readers and import cleanup, completed-backup restore, and the shared frontend cause projection. No unrelated legacy refactor is included. Future Runtime11 must freeze the Runtime10 historical target contract before changing its current DTO; a future SQL layout change must similarly freeze the layout2 verifier. This change does not introduce a framework for hypothetical formats.

安装版 App 和真实 Provider/Agent 是独立证据层，fixture、浏览器、编译与打包不能替代它们或 Human Accept。上述三项未实施扩展已从本次范围撤出；本次工程收口不替代 Human 决策。

## ACP close projection follow-up boundary

The current and f16 Rust close-chain probes under fixed connector/CLI/Node/MCP inputs both returned exact `childReap` remaining with no failed instance at the first bounded deadline; the same owner then completed normally. The installed Codex connector retained an unconditional referenced two-second EOF fallback after its app-server had exited. This timing finding is separate from the original non-ESRCH OS incident, whose cause remains unknown.

The finite repair batch stays at two existing owners: the Codex source derivative cancels its fallback on the actual Child `close` event, after process termination and stdio closure (never treats `child.killed` as exit or resource completion); ACP `stop_session` preserves exact remaining and a clearly unconfirmed scoped rejection through its existing `ErrorInput` API. Real failed phases preserve their original scoped error. Pending does not populate `CloseFacts.failure`; its diagnostic occurrence belongs to the same observation. Existing command/Action receipt projection and storage consume that envelope. No new manager, global timeout, forced-close policy or persisted lifecycle is introduced.

The added error-reporting Scenario above owns diagnostic projection; Current agent-connection owns normal bounded waiting, sole-owner continuation and idempotent effects. The corresponding manual mapping is in coverage.md. Final implementation checks and actual connector/Provider proof must be recorded separately from the earlier probe and pre-delta focused runs.

The same owner snapshot now copies the exact remaining item, its actual scoped failure (including an already observed reader failure) or bounded pending occurrence while the original close requester guards are still retained. The stop adapter only projects these owned values. It does not read mutable facts after the close call returns, so a later O2 retry cannot turn an O1 failure into a new pending error or replace its source identity. The barrier regression proves that interleaving explicitly.
