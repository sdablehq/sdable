# Bounded simplification decisions

## Cause and responsibility

The first wrong boundary is migration registration/admission treating mutable implementation bytes as the persisted-format contract. A source-only error-interface change changed Session 16→17 from the published `bb1ff9…65d5bf` checksum to `287820…e341b2`, and the published-checksum test failed. The same category appears in immutable owner files, writer-expression hashes, pending plan comparisons and restore admission. No real data or lock-file refresh is part of the repair.

Migration identity belongs to the registered step, owner, source/target version and order. Storage owners interpret formats; the Host sequences already committed versions. Original plan/receipt equality proves the same request and remains distinct from comparing a receipt to current source. New steps record no source checksum (the existing serialized field is empty); historic records keep their exact audit values. This removes source dependency lists rather than introducing a smaller fingerprint system.

Managed JSON already commits a random revision with its value under the existing lease. That revision is sufficient for supported cooperating writers and uncertain-result reconciliation. Decode and domain validation still happen at owned read/write boundaries; no file digest is needed beside it. Maintenance backups, staged targets and explicit restore are separate data-identity boundaries.

## Delete/keep inventory

| # | Check family and owner | Decision / accepted limitation |
|---|---|---|
| 1 | Core/Host/Bundle migration source digests and published equality | Delete generation, source lists and comparisons. Keep ID/owner/from/to/order. Converter changes under an unchanged contract rely on review and conversion tests. |
| 2 | Quality `immutableSources` | Delete configuration and enforcement; mutable owner files are editable. |
| 3 | Writer-expression inventory and scanner | Delete scanner, registry and tests. Actual owner APIs and leases remain; review declares new ownership. No new syntax scanner replaces it. |
| 4 | Pending/completed/restore executor comparisons | Compare registered contracts, not historical source audit. Preserve original request self-consistency and receipt equality. |
| 5 | Source, backup, staged and published data identity | Keep at actual replacement/restore boundaries: dropping this can overwrite later writes or publish mixed interrupted output. |
| 6 | Import source identity and historical decoding | Keep: inspected input can change before mutation; unknown formats must not be guessed. |
| 7 | Managed JSON duplicate byte digest | Delete in Rust and Node; revision/CAS, lease, validation and uncertainty fence remain. External edits retaining a revision are outside support. |
| 8 | Human Definition confirmation | Keep exact material binding; otherwise confirmation of A can authorize B. |
| 9 | Frozen Specs/Principles | 长期全量指纹门禁由 remove-frozen-semantic-preflight 提出退出；保留本次精确确认、Candidate／Review 适用性及历史记录。实现及验证由继任 Change 记录，Current 尚未推广。 |
| 10 | Candidate/test result applicability | Keep at admission; A's result cannot make changed B Ready. |
| 11 | Original Evidence/Capture bytes | Keep original resource identity; mutable evidence paths must not alter accepted meaning. |
| 12 | Semantic review input/policy | Keep result applicability to its actual input; it does not freeze source edits. |
| 13 | Runtime/Service/Node configuration basis | Keep at operations using a prepared runtime; ordinary projections consume stored facts. |
| 14 | Command idempotence payload | Keep: retries must not duplicate effects or reuse a receipt for another payload. |
| 15 | Turn replay/input binding | Keep: recovered history must remain attached to the accepted input. |
| 16 | Agent context index/cache | Keep generation consistency and automatic invalidation; no source-edit rejection. |
| 17 | Runtime adapter contract identity | Keep deterministic selection invalidation, with no new digest scheme. |
| 18 | Downloaded artifact integrity/signatures | Keep: truncation or wrong binaries otherwise become installed tools. |
| 19 | Installed tools/frozen Bundle reference | Keep existing artifact/reference admission; no periodic full-tree scan is introduced. |
| 20 | Managed OpenSpec uninstall ownership | Keep: removing Human-edited files would lose work. |
| 21 | Tilt notices | Delete hardcoded inventory-byte lock with no replacement dependency parser. Keep binary/build-info/vendor/notice-content integrity. Inventory completeness is reviewed; numeric package counts are not frozen. |
| 22 | Build/package cache key | Keep automatic rebuild keys; delete repeat builds in the same catalog selection. |
| 23 | Catalog/maintenance CAS | Keep existing revision where no atomic persisted revision exists; no extra identity layer. |
| 24 | Test material/result applicability | Keep actual frozen execution material and truthful Run history; do not infer native or Human evidence. |
| 25 | Source regex, private shape, CSS spelling and exact inventory counts | Delete tests and obsolete bindings. Keep executable projection/protocol/browser tests; do not invent Scenarios to retain assertions. |
| 26 | Repeat suite/build execution | One Core suite, one Host suite and one frontend build in the Catalog. Remove overlapping filtered invocations and duplicate test-file arguments. Keep distinct Preview integration crate and live/native paths. |
| 27 | Basic engineering checks | Keep compiler, type check, build, source-size responsibility rule, native command contract and formal artifact isolation. These are engineering evidence, not behavior Scenario proof. |

## Existing models and reuse

[Django migrations](https://docs.djangoproject.com/en/5.2/topics/migrations/) express migration dependencies and historical state explicitly. SDable already has registered version chains, so it needs no replacement framework. [SQLite atomic commit](https://www.sqlite.org/atomiccommit.html) places recovery at the data transaction; its rollback-journal details do not replace SDable's WAL or cross-file publication protocol. [HTTP If-Match](https://www.rfc-editor.org/rfc/rfc9110.html#section-13.1.1) illustrates conditional updates by representation identity; SDable's existing persisted random revision supplies that identity for cooperating writers. These comparisons justify reuse of existing boundaries, not new dependencies.

## Batches and verification

1. Complete active deltas and align AGENTS guidance; freeze this bounded decision list.
2. Remove source-admission/generation and obsolete engineering gates. Reuse stable migration contract comparison; retain old request seeds and real data-integrity checks. Exercise changed audit metadata on continuation/restore plus incompatible contract, interrupted publish and second open.
3. Remove Managed JSON digest state and cover stale revision, successful commit, precommit failure and both uncertain outcomes through existing owner tests.
4. Remove implementation-shape tests, merge duplicate suite/build entries, clean Catalog bindings and remove exact counts. No new scanner or test-governance mechanism.
5. Run appropriate Core/Host/Node, type/build, OpenSpec and Scenario coverage checks; record actual deletion counts, limitations and failure evidence, review staged diff, commit only this task.

No real user data, historic receipts, compatibility-lock checksums or other worktrees' evidence are changed. Nonblocking discoveries are reported without expanding this work.

## Bounded test deletion set

The 18 files below are removed: 17 only inspect source spelling/existence/CSS and one has no test call. Mixed files retain actual production-function calls, rendered component assertions and configuration checks; their obsolete source-only bindings are removed from the Catalog. The compiler, type/build pipeline, native command contract and publication/restore failure tests remain.

- `agent-capability-gating.test.ts`
- `agent-input-selection.test.ts`
- `change-board-presentation.test.ts`
- `change-runtime-boundary.test.ts`
- `draft-running-purity.test.ts`
- `edit-decision-group.test.ts`
- `edit-icon-title-alignment.test.ts`
- `implement-change-goal.test.ts`
- `principle-card-presentation.test.ts`
- `principle-header-presentation.test.ts`
- `project-library-presentation.test.ts`
- `service-preparation-line.test.ts`
- `session-message-queue.test.ts`
- `single-instance-runtime.test.ts`
- `spec-list-presentation.test.ts`
- `store-commit-boundaries.test.ts`
- `tooltip-positioning.test.ts`
- `remove-button-purpose.test.ts` (empty test shell)

Mixed-file cleanup is limited to control-plane-matrix, change-action-parity, agent-connection-entry, agent-model-discovery, change-operation-isolation, change-service-selection, change-detail-presentation, change-deletion-progress, service-runtime, setup-guide and agent-turn-failure; product-copy-policy retains its actual locale assertions. This is a bounded first pass, not a claim that every old source-text assertion in the repository has been audited. The known remaining candidates and baseline failures are recorded in verification.md.

The existing `core` Definition now owns the combined local Core/Host/Node/Preview-integration commands. This removes 35 overlapping Rust filters in addition to the duplicate full Core invocation and guide filter already merged. All distinct Node/Python and independent-crate commands remain. Selecting one of the merged areas now selects this coarser local suite, including full Host; no new scheduling mechanism is added. Explicit native/live Definitions keep their separate prerequisites, runtime preparation and ignored-test commands. Their repeatable preparation is not folded into a new cross-Definition dependency scheduler. A group result is evidence for its executed assertions, not an independent pass result for every associated Scenario.
