# Scenario coverage

下表只绑定本 Change 的 Proposed Scenarios，不修改 Current 或把测试声明为 Human Accept。状态通知、正文增量和渲染沿同一条 Session/event/Part 身份链验证；完整 Core/Host 与前端构建仍由现有 Catalog 入口执行。

| Proposed Scenario | 实际生产者和消费者 | 可执行证据 |
| --- | --- | --- |
| Turn changes without new prose | `SessionStoreGuard.persist/adopt_committed` → `TurnNotifications` → `useAgentSessionRuntime` | 邻近 `turn_notifications/tests.rs` 的提交、失败重试、取消/丢失 worker、原子事务 adopt 四项测试；`agent-turn-status.spec.ts` 的无轮询、迟到快照及状态变化用例 |
| Long Turn receives one changed Part | `HistoryCache.update_assistant` → `AgentMessageUpdatePayload` → `projectChatMessageUpdate` | 邻近 `history/tests.rs` 的长 Turn、重复、替换/截短、工具状态/重排及 final/replay 版本测试；`chat-activity.test.ts` 的 Unicode 追加、稳定 Part、缺口及 draft/持久身份用例；全局错误消费由 `applicationErrorResults.test.ts` 覆盖 |
| Snapshot overlaps streaming or a content update is missed | `HistoryCache.page` → `useAgentHistory` 的页面合并、缓冲和恢复 | `agent-history.spec.ts`、`agent-history-refresh.spec.ts` 的页面并发、缺口、失败、重试与命令返回页面回归；真实事件也回放至实际 hook |
| Switch Session or recover an interrupted view | `useAgentHistory`、`useAgentSessionRuntime`、`SubagentDetail` | `agent-turn-status.spec.ts` 的首 Turn、继续/本地提交及路由隔离；`agent-history.spec.ts` 的 focus、代次/路由和历史失败；`subagent-detail.spec.ts` 的子会话切换及返回父会话 |
| Update one message in a long history | `MessagePresentationCache`、`projectEvent`、稳定 `convertMessage`、独立耗时组件 | 邻近 `messageCache.test.ts` 的 100 条消息/80 个 Part 转换计数及身份断言；`chat-turn-presentation.spec.ts` 的运行时 Part 稳定性与计时展示 |
| Expand details during and after streaming | `AssistantProcessParts`、`AssistantCommentary`、`AssistantActivity`、`AssistantPlanActivity` | `chat-turn-presentation.spec.ts` 的过程折叠、展开保持、中断恢复；`internal-activity-history.spec.ts` 的活动历史与披露；`tool-details.spec.ts` 的未挂载详情断言 |

Rust 测试由 owner 的 `#[cfg(test)] mod tests` 原生发现。消息缓存单测加入现有 Catalog `chat-activity`，没有新增并行调度器。真实 Provider 检查为 `quality/cases/rust/desktop/agent_runtime/incremental_stream_live_tests.rs` 中显式启用的 ignored 测试；它使用隔离数据库、真实 Codex ACP 和只读合成工具，逐次核对 wire 与 Host 缓存，并导出最终页面和 Core Turn 事实供浏览器消费者回放。

Current coverage matrix 仍使用现有 Catalog：本次检查的 `agent-conversation`、`agent-conversation-presentation`、`agent-activity-presentation` 共 190 个 Scenario 均有绑定。绑定、测试编译发现、实际执行和正式产物隔离分别记录，执行结果及限制见 [verification.md](verification.md)。

## 2026-10-30 Requirement handoff

「Session live updates follow committed state and incremental content」及其四个 Scenario 已完整接续到 active Change `turn-9c4dff640919`，并在该 Change 的 delta 中按完整原文保留（含新增的大内容引用与缺口恢复条款）。本次从本 Change 的 active delta 移除该 Requirement，避免两个 Proposed 对同一载荷作冲突承诺；原有实现、历史证据、失败记录与本表其余映射保持不变。该交接不推广 Current、不改变 Human Accept 状态，也不把旧 Change 的整体验证计为本次证明。

## Host 流式原生事实

- 已有原生活动后连续输出由 `native_observation::activity_tests::text_chunks_after_native_activity_do_not_access_session_storage` 覆盖。使用不可读的临时 Session 存储验证正文和重复元数据均能继续进入历史。
- 原生事实晚到或提交失败由相邻的 `late_native_identity_uses_the_original_part_position_in_cold_history`、`reasoning_category_and_tool_binding_share_snapshot_commit_and_rejection_recovery` 及 `time_consumer_tests` 覆盖。
