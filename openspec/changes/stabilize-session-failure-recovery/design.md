# Design

## Existing behavior authority

- Current [agent-conversation](../../specs/agent-conversation/spec.md): “Turn 终态独立提交且关联回执可恢复”中的“重启恢复待处理回执”，以及“Agent Turn 提交具有稳定且可判冲突的身份”中的“IPC 响应丢失后重试同一提交”。保留原 Turn/Action，不以投影失败重发 Prompt。
- Current [error-reporting](../../specs/error-reporting/spec.md): “Module and scenario own stable error identity”“Error transport preserves diagnostics”“Failure propagation is independent of failure handling”，包括跨模块、Native/Agent 和 handling_failed 场景。
- Current [entity-read-projection](../../specs/entity-read-projection/spec.md): 「投影同步合并在途读取并按顺序恢复」中的“并发通知与导航”“同步失败后恢复”，以及「共享详情缓存按实际消费保留与回收」中的“回收缓存后重新进入工作区”；失败仍保留事实、范围和明确恢复入口。
- Current [error-reporting](../../specs/error-reporting/spec.md) 已包含“Host 阻塞适配传播所属失败而不重新分类”（原 enforce-host-execution-boundaries 已于 2026-10-26 推广归档）；[complete-structured-error-propagation](../complete-structured-error-propagation/specs/error-reporting/spec.md) 的“Internal failure boundaries preserve available causes”仍为 active 相关 delta。本 Change 不覆盖或代替这些所属约束。
- 本次采用新增 delta。新 Scenario 只补足同步执行入口、关闭句柄身份、对账预算和失败读取恢复触发；实现、邻近测试、独立 runtime 探针和 coverage 使用同一边界，Current 未改写。

## Bounded causal inventory

| Group | Trigger and evidence | Owner and treatment |
| --- | --- | --- |
| History projection | list_agent_events → agent_event_page → target eligibility → resolve_change_ref → Git block_on; task 734 panic | commands history projection: awaited blocking worker; copy proposal inputs under lock then validate after release |
| Same consumer | completed/replayed Turn results use the same page builder | shared projection facade; synchronous durable settlement returns its committed Turn before awaited result projection |
| Identity loss | real Host probe returned 30136 because ensure_registered_session discarded the typed storage failure and substituted a poison string | shared registration read adds context without replacing either Session or Project errors |
| Failure fan-out | one run recorded 254 closed-handle errors with 254 identities; 251 reads in one maintenance task | ProjectHandle retains its own closure failure; no text-based coalescing or invented panic correlation |
| Cross-project fan-out | a single Definition recovery called the global receipt scan, so another closed project could fail the caller | reuse the existing reconciliation helper with the owning ProjectId; the maintenance owner alone enumerates projects |
| Maintenance recurrence | same work retried every 5 seconds without a budget | receipt reconciliation retains per-operation attempts; terminal storage closure stops the whole project; other failures allow at most three attempts, spaced 5 then 15 seconds |
| Automatic readers | interactions, projection dirty retry and diagnostics polls retry failed reads | existing reader owns suspension; fresh demand or relevant recovery may resume, timer alone cannot |

## Authority and mature models

Reuse Tokio's [blocking bridge](https://docs.rs/tokio/latest/tokio/task/fn.spawn_blocking.html): started workers are awaited and cannot be treated as cancelled when a wait drops. The existing control_plane::blocking::run is sufficient.
Follow the [Azure retry pattern](https://learn.microsoft.com/en-us/azure/architecture/patterns/retry): terminal failures stop immediately, attempts are finite, final failure is reported after retry exhaustion.
Follow [OpenTelemetry error recording guidance](https://opentelemetry.io/docs/specs/semconv/general/recording-errors/): do not report a propagated exception as many independent occurrences. Existing errorId and handling_failed preserve primary and later failure evidence.

## Execution and recovery

A ProjectHandle owns an in-memory open value or one typed closure failure, never both; closure discards partial memory. Independent handles and reopened handles have independent identities. An unavailable original panic payload remains unavailable; closure diagnostics identify panic retirement without inventing a causal ID.
The maintenance owner keeps attempt state for its current project-handle lifetime. Work identity uses existing Definition/session revision/Turn/Action identities. Transient recovery attempts retain original and later diagnostics and only publish once on exhaustion. A closed store stops later work in that project immediately. Reopening replaces the existing handle and resets its budget; explicit command recovery remains possible. Passage of time or unrelated invalidations cannot reset exhausted work.
UI suspension is read lifecycle only, not project authority. Existing facts and pending items remain visible. Explicit fresh reads, reentry or a relevant changed owner input may resume; no automatic Prompt replay.

## Implementation batches and ownership

One agent owns this bounded change: (1) Spec and history projection, (2) typed closure and maintenance budget, (3) affected UI readers, (4) owner tests, isolated Host regression, validation, staged review and commit. No concurrent implementation.
No persistent schema change. No Current promotion. Source checks, test execution, isolated Host and real Provider evidence are reported separately.
