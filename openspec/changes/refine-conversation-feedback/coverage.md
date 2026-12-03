# Scenario coverage

本 Change 保留被修改 Requirement 的全部既有 Scenario；问答 Requirement 在既有 delegate-conversation-history-to-agents 中修订，Current Catalog 不改写。2026-09-29 执行结果与证据边界见 [verification.md](verification.md)。

| Requirement / Scenario | 实际验证落点 | 结果 |
| --- | --- | --- |
| 聊天辅助表面以内容层级区分 / Human 阅读聊天并回答 Agent 请求 | user-input.spec.ts：选择、自由回答、失败重试、取消、恢复 Composer；chat-surface-interactions.spec.ts | 通过 |
| 聊天辅助表面以内容层级区分 / 选择面板在明暗主题和窄窗口中保持边界 | user-input.spec.ts：真实 CSS 的明暗边框、380px 窄窗、短窗滚动、键盘焦点 | 通过 |
| 问答历史保留明确配对并直接呈现 / 回答一题或多题 | chat-turn-presentation.spec.ts：submitted questions show ordered pairs；user-input.spec.ts：multiple questions and custom answers | 通过 |
| 问答历史保留明确配对并直接呈现 / 重新读取问答历史 | session-feedback.spec.ts：刷新挂起时即时响应、读取后原位唯一；interactionTimeline.test.ts 与真实 ACP 私有回放审计 | 通过 |
| 问答历史保留明确配对并直接呈现 / 取消或历史缺少结构 | session-feedback.spec.ts：cancelled history、history without question metadata；chat-turn-presentation.spec.ts 的非法 metadata 字面历史 | 通过 |
| 问答历史保留明确配对并直接呈现 / 无 Agent 顺序锚点时阅读独立治理问答 | session-feedback.spec.ts：末尾默认折叠、可展开用户气泡、无额外决定标题、保留未知顺序说明 | 通过 |
| ACP 历史读取独立于 Turn 执行 / 结算回执与历史读取交错 | agent-history-refresh.spec.ts 的 11 项新回归，agent-history.spec.ts 的 5 项既有回归；stored_turn_result 生产结果来源核对 | 通过；受控复现的独立缺陷，非已澄清原现场根因 |
| ACP 历史读取独立于 Turn 执行 / 由已保存的展示锚点恢复助手身份 | input_replay 邻近单测：唯一性、跨 Turn、合成 ID、LegacyRendered；真实 ACP 132 更新与 Core 2 个问答锚点 | 通过 |
| ACP 历史读取独立于 Turn 执行 / 分页与重试保持已验证身份 | history/tests.rs：持久 Core → ReplayMessages → projection → 分页；失败重试与 Provider 切换；真实分页审计 | 通过 |
| 恢复对话合并可定位治理事实且不重复绘制 / 问答在重新进入后回到原 Part | interactionTimeline.test.ts、session-feedback.spec.ts：原位唯一、即时可见与回读后不重复 | 通过 |
| 恢复对话合并可定位治理事实且不重复绘制 / 正文准确承载 Definition 与确认 | interactionTimeline.test.ts、definition-review.test.ts：身份和完整可见 Review 精确相等；不合并真实工具材料 | 通过 |
| 恢复对话合并可定位治理事实且不重复绘制 / 更早页面或恢复失败保留治理可读性 | interactionTimeline.test.ts：早页未到/到达重投影；agent-history/refresh 与 subagent-detail：失败、retry、切换及正文保留 | 通过 |

执行进度 Scenario 唯一位于 [共享内容 coverage](../unify-domain-content-rendering/coverage.md)。历史读取新增 Scenario 位于 [既有会话差量](../delegate-conversation-history-to-agents/specs/agent-conversation/spec.md)，不创建第二历史权威。

完整回归存在修改前已能复现的失败，不能将本表解释为全库通过、修复后的原生 App 验证或 Human Accept。
