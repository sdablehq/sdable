# Scenario coverage

| Requirement / Scenario | 实际验证入口 |
| --- | --- |
| 有界交互 / 取消与失效拒绝迟到结果；普通提问 / 取消与停止 | settled_turn_retains_async_modal_and_accepts_late_response；stopped_turn_retains_question_and_accepts_late_response；原生 interaction_native / permission 生命周期测试 |
| 界面恢复与保存失败；Session 切换与界面恢复 | questions_forms_and_urls_survive_disconnect_turn_end_and_reload；useAgentInteractions.vitest.test.ts |
| 回答后恢复输入草稿；关闭跳过可重开 | AssistantComposerLifecycle.browser.vitest.test.tsx 的 answer / skip / cancel / completed / stopped 五个生产组件场景 |
| 后续 Turn 回答旧问题；当前输入精确传递 | queued_answers_preserve_exact_context_for_prompt_and_steering；session_message_queue::admission::tests |
| 保存成功而继续失败；运行状态与回答投递竞争 | agent_interaction::continuation_queue::tests；steering::delivery_tests 与原生 steering live |
| 持久来源、幂等、冲突、失败及投递不等于消费 | durable_interaction_tests 各测试族 |
| 普通会话拒绝工作流阻塞；治理边界 | ordinary_session_rejects_deferred_questions_without_writing_an_interaction；agent_interaction::human_gate_tests |
| 原生临时交互复用原请求响应边界 | 原生 elicitation / permission 测试，回答原 callback、取消竞争、迟到拒绝 |
| 同轮回答按真实输入定位 | interactionTimeline.vitest.test.ts 的无第二 Core Turn 定位、去重和来源隔离 |
| 保存后入队前退出 | questions_forms_and_urls_survive_disconnect_turn_end_and_reload；AgentInteraction.browser.vitest.test.tsx 的仅重试发送 |
| 当前轮与后续轮的真实回答 | real_safe_steering_survives_cold_host_replay（interaction 模式）；real_codex_async_answer_starts_followup_and_survives_cold_replay |
| Codex 参考行为 | 临时生产模块探针；执行性质与未验证范围见 codex-reference.md |

本表是拟议 delta 的映射，未改 Current Catalog 的已发布历史依据。完整运行命令、结果与失败记录见 validation.md；表中列出入口不代表所有入口已执行。

普通持久 blocker 运行页回归由 `ChangeRuntimeRevision.browser.vitest.test.tsx` 验证：实际点击处理后同一 DOM 条目折叠、倒序、重新进入时回读答复、普通 Modal 排除，以及接续重试成功后保留历史。`durable_interaction_tests.rs` 验证同一 Change 从持久记录读取原阻塞、结果、来源 Turn 时间及原顺序。
