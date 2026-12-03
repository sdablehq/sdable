# Scenario coverage

| Proposed Scenario | Verification |
| --- | --- |
| Projects 列表包含尚未打开的项目 | `quality/cases/preview/project-opening.spec.ts`, `current registered Project opens in one click only after Board queries load`: the real App lists registered Projects without any global Session request or Project business projection read. |
| 打开项目并展示所属会话 | The same browser case opens A while B is unopened and blocked, waits for workspace, semantics and Board first pages, displays A's own Session, and verifies those business reads target only A. |
| 已打开项目的会话事实更新 | The same browser case publishes A's Session invalidation, observes its updated Session title through the existing subscription, and confirms zero global Session requests and only A's Project projection reads. |

Existing Current scenarios remain exercised by `project-opening.spec.ts`: one-click opening, Host-to-first-page progress, first-page waits, retry, preparation recovery, and late results after switching Projects. `entity-read-projection.test.ts` exercises cache sharing, invalidation and failure retention/recovery; its separate dropped-invalidation fixture failure is recorded in `verification.md`. `native-command-signatures.test.ts` plus the production native parity check cover the typed IPC boundary. The scoped Session serde-source Rust test preserves the real error source after retiring the obsolete scope.

Current Catalog references are unchanged while this delta remains Proposed. Existing browser and contract owners discover the affected files; no second test registry is introduced. Broader browser and contract results, including failures, are in `verification.md`; test discovery or source linkage alone is not execution evidence.

## Issue grouping and fix boundary

One root cause owns the reported symptoms: an unused cross-project read assumes every registered Project has an active store. Its repeated invocation produces both the unavailable-store error and repeated error notifications. The fix removes that request and its now-unreachable support code; it does not alter valid store admission or suppress real project read failures. All product edits are owned by the coordinating Agent; subagents review scope and verification only.

The existing project projection cache, in-flight request sharing, first-page reads and invalidation subscription remain the single read path. History pagination, Agent execution, Preview execution and persistence formats are unchanged. The project-local Session rail remains available.
