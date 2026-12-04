# Verification — 2026-12-04

## Status and boundaries

本次实现完成公共层退役 TurnSupplement 与四个 Provider 的发送/回放映射，并通过受影响的 Host、sidecar 与 OpenSpec 检查。**原生桌面 App 的四 Provider 首次发送与重启回放未执行**：本环境有已安装且已认证的 Provider 可执行文件（Codex `0.169.0-alpha.11.1`、Claude Code `2.1.329`、Cursor `2026.09.02`、OpenCode `2.2.5`），但没有 App UI 自动化入口；一次真实 Codex ACP 对话在 18.66 秒内完成，但既有 live 断言未取得 FinalAnswer 文本，不能作为本 Change 的 Provider 消费证明。`tasks.md` 第 2 节保留未勾选。本记录不表示 Current 推广、Ready 或 Human Accept。

实现不改变 Codex/Claude 的 `_meta` 补充契约，只移除公共能力声明和派发门禁；OpenCode 使用 assistant-only 文本块，Cursor 使用同一 prompt 的首个 `<sdable>` 文本块。Cursor 帧携带 Core 提交身份和正文前导换行数；只有帧身份与该 Session 的真实 Turn/Anchor 匹配时才剥离，合并或分块到达的正文都按原生边界还原。

## Review rework

第一轮正式审查确认三项代码问题，已按共同边界修复：

- Cursor 回放不再仅凭语法剥离：帧内的 `sessionId/turnId/userEventId` 必须匹配当前 Session 的真实 Turn 与人类输入 Anchor，无关联历史按普通消息原样显示。
- 帧记录正文前导换行数；回放据 Provider 返回的前导换行数区分合并分隔符与用户自己的换行，不再无条件删除一个换行。
- 删除旧协议残留：`verify-safe-steering-live.ts` 不再断言已移除的 initialize 声明，`input_replay/peer_tests.rs` 与 `stage_tools.rs` 的假 peer 不再声明旧键。
- 恢复派发级用例：无原生通路的连接在 `session/prompt` 前拒绝并保留正文；被拒绝的补充不进入后续有效提交。

## Actual executions

| Execution | Result and evidence |
| --- | --- |
| OpenSpec strict | `node .runtime/sdable-tools/openspec/package/bin/openspec.js validate provider-sdable-89a618a6413c --strict` → `Change ... is valid` |
| Scenario coverage | `node quality/run-test-plan.ts coverage` executed; Current matrix does not yet include the Proposed-only Scenarios. 本 Change 的 15 个 Scenario 绑定见 [coverage.md](coverage.md)。 |
| Host compile | `node tooling/build/src/application-build-context.ts run cargo check -p sdable-desktop` → Finished dev profile |
| input mapping | `cargo test -p sdable-desktop --lib agent_input::` → 10 passed |
| Cursor frame | `cargo test -p sdable-desktop --lib sdable_frame::` → 7 passed |
| Native chunk replay | `cargo test -p sdable-desktop --lib acp_history_replay::` → 7 passed |
| Provider dispatch | `cargo test -p sdable-desktop --lib turn_supplement` → 4 passed（含 Custom 无通路拒绝、拒绝后不串补充、假 peer 不再声明 TurnSupplement） |
| Capability retirement | `cargo test -p sdable-desktop --lib connection_capabilities::` → 11 passed |
| Replay projection | `cargo test -p sdable-desktop --lib input_replay::` → 26 passed（含 Cursor 匹配帧、分块前导换行、无关联帧保留） |
| Steering | `cargo test -p sdable-desktop --lib agent_runtime::steering` → 16 passed, 1 ignored（需真实 Agent 的既有 live 用例） |
| Sidecar bridge | `vitest run --project apps/desktop apps/desktop/sidecars/acp/bridge.vitest.test.ts` → 12 passed |
| Real Codex ACP attempt | `codex_official_acp_completes_a_real_turn` with the installed Codex executable/connector → turn finished in 18.66s, but the existing FinalAnswer assertion observed `[]`; not counted as Provider-consumption evidence and not diagnosed further |
| TypeScript | `node quality/typecheck.ts` 被既有 comment policy 失败阻断（见下）；直接执行 `tsc -b quality/tsconfig.json` 仅报告既有 `tooling/build/src/git-runtime.vitest.test.ts(213,5)` TS2532，未报告本 Change 文件 |

## Native App acceptance (not executed)

`tasks.md` 第 2 节要求从本次源码编译并启动原生桌面 App，对已连接的 Codex、Claude Code、OpenCode、Cursor 各执行首次发送与重启回放。本环境没有 App UI 自动化入口，故未产生构建标识或八项实测结果。该缺口在 `tasks.md` 中保留未勾选，交付时不声明原生 App 通过。

OpenCode 回放仅凭 `annotations.audience` 过滤补充块；若真实 Provider 合并内容块或丢弃注解，当前单元不能证明该块仍被排除。该形态未用真实 OpenCode 观察，作为已知证明缺口保留。

## Pre-existing base-check failures (not caused by this Change)

- `quality/comment-policy.ts` 报告 `apps/desktop/host/src/commands/change/trial_archive/tests.rs` 与 `apps/desktop/host/src/git/runtime.rs` 中已在 HEAD 提交的注释。对应文件不在本 Change 的改动范围。
- `tsc -b quality/tsconfig.json` 报告 `tooling/build/src/git-runtime.vitest.test.ts(213,5)` 的 `Object is possibly 'undefined'`，该文件由 HEAD 提交 `73cc9f532` 引入且本次未修改。

两项均按“发现问题不扩大任务范围”保留原样并如实报告，未修改断言或跳过检查。
