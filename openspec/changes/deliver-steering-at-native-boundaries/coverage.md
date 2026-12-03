# Scenario coverage

本表对应本 Change 全部 22 个 Scenario。测试发现、实际执行、真实 Agent 与浏览器证据分开记录于 [verification.md](verification.md)，表中绑定本身不声明执行成功。Current 尚未推广，不改写其已发布 Catalog 身份。

| Capability | Requirement | Scenario | 验证 owner | 证明内容 |
| --- | --- | --- | --- | --- |
| agent-conversation | 已接纳消息按当前 Turn 能力引导或排队 | Human 引导待发送消息 | Core message_steering 邻近测试；Host steering 邻近测试；SessionMessageQueue.vitest.test.ts | 复用当前队列、身份、能力与恢复契约；受影响范围由 Catalog core 执行 |
| agent-conversation | 已接纳消息按当前 Turn 能力引导或排队 | 主 Composer 选择本次跟进方式 | Core message_steering 邻近测试；Host steering 邻近测试；SessionMessageQueue.vitest.test.ts | 复用当前队列、身份、能力与恢复契约；受影响范围由 Catalog core 执行 |
| agent-conversation | 已接纳消息按当前 Turn 能力引导或排队 | 运行中默认 Steering | Core message_steering 邻近测试；Host steering 邻近测试；SessionMessageQueue.vitest.test.ts | 复用当前队列、身份、能力与恢复契约；受影响范围由 Catalog core 执行 |
| agent-conversation | 已接纳消息按当前 Turn 能力引导或排队 | 能力不可用时回退队列 | bridge.vitest.test.ts；steering/negotiation/tests.rs；steering/tests.rs；agents/catalog/integration/tests.rs | 实际包身份、v2 安全边界声明、空闲拒绝与连接级投影 |
| agent-conversation | Steering 可用性按实际连接的协商契约确定 | 缓存能力随连接与 Turn 更新 | bridge.vitest.test.ts；steering/negotiation/tests.rs；steering/tests.rs；agents/catalog/integration/tests.rs | 实际包身份、v2 安全边界声明、空闲拒绝与连接级投影 |
| agent-conversation | 已接纳消息按当前 Turn 能力引导或排队 | 多消息顺序与在途排斥 | Core message_steering 邻近测试；Host steering 邻近测试；SessionMessageQueue.vitest.test.ts | 复用当前队列、身份、能力与恢复契约；受影响范围由 Catalog core 执行 |
| agent-conversation | 已接纳消息按当前 Turn 能力引导或排队 | 原 Turn 在引导前结束 | Core message_steering 邻近测试；Host steering 邻近测试；SessionMessageQueue.vitest.test.ts | 复用当前队列、身份、能力与恢复契约；受影响范围由 Catalog core 执行 |
| agent-conversation | 已接纳消息按当前 Turn 能力引导或排队 | 投递结果未知与恢复 | Core message_steering 邻近测试；Host steering 邻近测试；SessionMessageQueue.vitest.test.ts | 复用当前队列、身份、能力与恢复契约；受影响范围由 Catalog core 执行 |
| agent-conversation | Steering 可用性按实际连接的协商契约确定 | 内置 Agent 的显式 Steer 接入 | bridge.vitest.test.ts；steering/negotiation/tests.rs；steering/tests.rs；agents/catalog/integration/tests.rs | 实际包身份、v2 安全边界声明、空闲拒绝与连接级投影 |
| agent-conversation | Steering 可用性按实际连接的协商契约确定 | 不支持或当前不可引导 | Core message_steering 邻近测试；Host steering 邻近测试；SessionMessageQueue.vitest.test.ts | 复用当前队列、身份、能力与恢复契约；受影响范围由 Catalog core 执行 |
| agent-conversation | Steering 可用性按实际连接的协商契约确定 | 派生连接器以实际身份协商安全引导 | bridge.vitest.test.ts；steering/negotiation/tests.rs；steering/tests.rs；agents/catalog/integration/tests.rs | 实际包身份、v2 安全边界声明、空闲拒绝与连接级投影 |
| agent-conversation | Steering 可用性按实际连接的协商契约确定 | 安全空闲扩展保留上游 Steering 默认行为 | Core message_steering 邻近测试；Host steering 邻近测试；SessionMessageQueue.vitest.test.ts | 复用当前队列、身份、能力与恢复契约；受影响范围由 Catalog core 执行 |
| agent-conversation | Steering 可用性按实际连接的协商契约确定 | Codex 按实际后端接口声明能力 | bridge.vitest.test.ts；steering/negotiation/tests.rs；steering/tests.rs；agents/catalog/integration/tests.rs | 实际包身份、v2 安全边界声明、空闲拒绝与连接级投影 |
| agent-conversation | Steering 可用性按实际连接的协商契约确定 | 后端探测失败时保留普通队列 | bridge.vitest.test.ts；steering/negotiation/tests.rs；steering/tests.rs；agents/catalog/integration/tests.rs | 实际包身份、v2 安全边界声明、空闲拒绝与连接级投影 |
| agent-conversation | Steering 可用性按实际连接的协商契约确定 | 新契约只经新初始化生效 | bridge.vitest.test.ts；steering/negotiation/tests.rs；steering/tests.rs；agents/catalog/integration/tests.rs | 实际包身份、v2 安全边界声明、空闲拒绝与连接级投影 |
| agent-conversation | 同轮输入在原生安全边界消费并保留回放身份 | 等待边界的乐观输入跟随当前完整输出 | AssistantThreadWindow.browser.vitest.test.tsx；steering_history_live_tests.rs；useAgentHistory.steering.vitest.test.ts | 等待中的完整正文与无状态文案的输入气泡、明确未消费的原身份回队及未知结果的队列诊断、Host FIFO 屏障；打开的历史窗口读取已提交的正文与边界，原位固定切分 |
| agent-conversation | 同轮输入在原生安全边界消费并保留回放身份 | Codex 模型响应完整后同轮投递 | verify-safe-steering-live.ts codex text/tool；steering_history_live_tests.rs | 同一原生 Turn；逐字冷读；真实 Host 分段相等 |
| agent-conversation | 同轮输入在原生安全边界消费并保留回放身份 | Claude 图文与工具批次同轮消费 | verify-safe-steering-live.ts claude text/tool/image/image-only；steering_history_live_tests.rs；boundary.vitest.test.ts；bridge.vitest.test.ts | 原生 `_session/steering` 有序图文；SDK 可拆项但单一 session/prompt 与用户输入；当轮补充经 UserPromptSubmit；冷读一次 |
| agent-conversation | 同轮输入在原生安全边界消费并保留回放身份 | 冷读复用实时输入与助手投影 | claude-history.vitest.test.ts；input_replay/tests/steering.rs；AssistantThreadWindow.browser.vitest.test.tsx | 附件过滤/去重；Core 关联；同一 UI 的正文、时间、状态与操作 |
| agent-conversation | 同轮输入在原生安全边界消费并保留回放身份 | 边界未到达或消费结果未知 | boundary.vitest.test.ts；steering/delivery_tests.rs；steering/tests.rs | 结束未消费、断连未知、旧请求迟到时的身份校验。普通发送回退和自动续发证据见 [Host 发送路由覆盖](../route-composer-sends-by-host-state/coverage.md) |
| agent-conversation | 已验证执行用时与原 Core Turn 同步持久化 | CC 结果用时经过重启保持一致 | session/native_source/tests.rs；input_replay/tests/steering.rs；steering_history_live_tests.rs | 真实生产者、SQLite 重开、Host 回放消费 |
| agent-conversation | 已验证执行用时与原 Core Turn 同步持久化 | Project 相邻升级保留历史且失败可重试 | storage_compatibility/project_layout_v50/tests.rs | 真实 v49 来源、失败原子回滚、重开重试、提交后不重复 |
