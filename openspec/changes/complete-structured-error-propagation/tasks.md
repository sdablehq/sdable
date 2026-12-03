## 1. Boundaries
- [x] 1.1 Audit Current, active deltas, source error types and actual consumers; group related failures before changing them.
- [x] 1.2 Adapt owned Core/Host internal propagation and storage/recovery entry points to retain typed causes, primary identity and handling failures.
- [x] 1.3 Preserve startup diagnostics in snapshots, events, receipts and command responses.
- [x] 1.4 Preserve runtime-process causal diagnostics and secondary cleanup/lease failures.
- [x] 1.5 Retain structured frontend errors across asynchronous consumers, display and copy.

## 2. Versioned storage and bounded checks
- [x] 2.1 Register and execute Runtime9→10 and Project layout2→3; preserve the real layout1→2/Runtime9 intermediate boundary.
- [x] 2.2 Use stable historical Runtime9 source definitions and old-producer fixtures; test rollback, restart, committed-step settlement and business readback.
- [x] 2.3 Remove completed-ledger/current-executor and historical configuration row-SHA read gates; use cheap version observations and declared registrations.
- [x] 2.4 Restore completed backups by original receipt/snapshot identity and actual target format, preserving historical bytes.
- [x] 2.5 收口决定：保留受管路径及 preparation/import 元数据校验；撤回本 Change 中尚未实施的宽松检查提案，不将其记为已实现。
- [x] 2.6 收口决定：保留未完成请求的原执行器约束和既有显式 BackedUp 中止路径；自动退役暂存、重新规划及跨执行器 Sealed 恢复不纳入本次支持声明，未实施。
- [x] 2.7 收口决定：额外 SQLite trigger 不属于已登记生产者来源，保留拒绝；此前放宽提案撤出本次范围，未实施。

## 3. Verification and closeout
- [x] 3.1 Execute producer-to-consumer causal/identity tests, including retry and secondary failure.
- [x] 3.2 Run final Core, serial Host, affected Node/browser tests, TypeScript, quality source/size/writer checks; record exact results and parallel-test limitation.
- [x] 3.3 Finish actual App packaging and verify truthful pre-v1 development compatibility declarations without mutating user data or bypassing release gates.
- [x] 3.4 Revalidate OpenSpec and Scenario coverage; review staged diff and close the verified task-owned batch with a commit for integration into init.
- [ ] 3.5 Record installed App and real Provider/Agent acceptance separately; do not infer Human Accept or promote Current from engineering tests.

## 4. 原生恢复入口收口

- [x] 4.1 原生复现并沿 guard 生产者、恢复调用者及停写消费者归集自身 fence 被误判的根因。
- [x] 4.2 在原 Host 恢复边界复用 stop guard，修复自拒绝并保留外部冲突、失败释放和重试语义；邻近测试 2 项与既有停止测试 9 项实际通过。
- [x] 4.3 执行 owner 回归、原生显式恢复及同一构建的真实 Agent 重启续接，记录最终源码与产物身份；第九轮 full 1/1 通过，证据见统一收口验证记录。此项不代替 3.5 的更广安装版与 Human 验收。

既有实际回归检查点：Core651 + CLI1；串行 Host601；Host upgrade13；Node33；browser1；TypeScript、16 项 compatibility/provenance 与完整 App 打包通过。这些结果属于原实现批次，不自动证明之后的源码或产物。2026-09-30 收口将三项未获实施批准的提案明确移出本 Change，并保留现有生产行为；原生/Agent 证据和人工完整验收继续分别记录；仅 storage-compatibility 部分已于本次限定收口推广 Current，其余能力仍 Proposed，不推断 Human Accept。后续收口边界见[统一清单](../consolidate-storage-and-unify-upgrades/closeout.md)。

## 5. Diagnostic fidelity (2026-10-17)
- [x] 5.1 Extend delta and record the bounded problem inventory and implementation batches before code.
- [x] 5.2 Capture owned bounded native/Node diagnostics once after identity, retaining native type inspection and fresh handling/context.
- [x] 5.3 Use normal safe projection in Host/log exits; disclose allowed associations, redact and trim by value with explicit loss.
- [ ] 5.4 Prove producer/transport/log/read/copy, exceptional collection, identity/opaque data and history freshness with focused tests and Catalog regression. Focused diagnostics passed; full Core Catalog failed with recorded existing assertions, full Host blocked, native copy unavailable (see diagnostic-fidelity.md).
- [x] 5.5 Attempt isolated packaged App and real Provider/Agent proof; record actual evidence and environment limitations separately. Native prepare rejected 8.0GiB<10GiB; real Codex structured-response stage proved, overall live failed at subsequent unconfirmed close; caller-left not executed.
- [x] 5.6 Complete independent review, inspect staged diff and close this isolated batch in one commit; no Current promotion or Human Accept.

## 6. ACP close projection follow-up
- [x] 6.1 Link existing Current owner/normal-close semantics and add the explicit Proposed diagnostic Scenario and manual coverage before continuing the uncommitted repair batch.
- [x] 6.2 Correct Codex source-derivative EOF timer lifecycle and retain structured unconfirmed/real-failure diagnostics through the original ACP stop API; freeze the owner observation before projecting a later response.
- [ ] 6.3 Focused success/pending/continued-close/no-replay, native Provider/reader IO, O1/O2 barrier and receipt roundtrip4/4 passed; fixed-upstream connector build completed. Ownership group remains14 passed, 1 failed. A post-merge real Codex attempt could not link the Host test binary because Rust ran out of disk before execution; no Provider request ran. Full verification remains incomplete (coverage.md).
- [x] 6.4 Complete independent review and unified task commit; do not promote Current or infer Human Accept.

## MCP 结果契约衔接（已推广 Current）

- [x] 本次 MCP 结果、拒绝／异常资格与诊断投影已实施并收敛到 Current；执行证据与仍保留的失败、未验证范围见实施记录。本项不完成本 Change 的其他任务，不表示全部 Catalog、所有 Provider 或 Native Cua 已通过。

## 7. Typed input boundary hardening (2026-10-19)

- [x] 7.1 确认 Current、active Change 和共同根因；记录行为不变的类型约束方案（typed-input-boundaries.md）。
- [x] 7.2 强化 ErrorInput / ScopedError / module_failure! 并适配实际生产者、传播与终端展示。
- [x] 7.3 执行编译拒绝、原因与身份、Host/消费者和真实 Agent 验证，保留失败及证明限制。
- [x] 7.4 已审查本批 staged diff；按用户 2026-10-19 明确授权，以独立 commit 收束本批类型强化并保留失败记录；不推广 Current 或合并 init。
