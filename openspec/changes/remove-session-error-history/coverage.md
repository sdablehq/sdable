# Scenario coverage

| 变更场景 | 执行证据 |
| --- | --- |
| 当前错误在对话就地呈现 | `AssistantThread.browser.vitest.test.tsx` 通过真实组件检查原诊断与复制入口在错误卡上，关闭前后操作区均没有错误历史入口；输入不可用时焦点回到对话内容。 |
| 关闭提示不解除实际阻塞／键盘关闭不影响正在编辑的消息 | 同文件检查待处理许可、输入禁用及草稿保留，并验证关闭不提交发送或许可响应；有可用输入时焦点回 Composer，附件保留。 |
| 当前阻塞独立于过程活动状态 | 错误卡关闭的浏览器用例保留待处理许可；`useAgentSessionRuntime.vitest.test.ts` 与 `sessionState.vitest.test.ts` 验证共享 Turn 读失败保留原事实，重新聚焦可对账，迟到结果不污染当前会话。 |
| 纯错误历史不形成会话视图／工具与视图可以独立出现 | Host 的 `session_views::tests` 与 `evidence_review_projection::tests` 检查无适用业务视图时投影为空，方案、子会话以及 Reviewer 等角色的工具装配仍按原准入。 |
| Turn 结束后阅读入口保持／切换会话隔离迟到结果／方案与子会话保持各自业务行为 | `SessionViews.browser.vitest.test.tsx` 检查剩余入口的顺序、跨 Turn 实例及切换隔离，原方案和子会话的阅读交互继续可用。会话导航与 Rail 分页浏览器测试也通过。 |

执行结果：Host 定向 15 项、Vitest 定向 69 项、TypeScript 及三个相关 Change 的 OpenSpec strict 均通过。Current Scenario coverage 矩阵生成成功（3287 个 Scenario）；表中 delta 场景仍属 Proposed。生产源码和测试夹具扫描未发现旧视图身份、专用读取重试或旧样式入口。

扩展回归 153 项中 138 项通过，15 项失败；在不含本次改动的隔离 HEAD（`21753842a`）复跑四个失败文件时，同样的 15 项均复现。失败涉及草稿传输预热、方案和委派历史正文、进度组件方向断言。隔离基线另有一项长历史输入性能断言失败。未调整这些断言或修复无关行为。

真实 Codex 使用仓库缓存的正式 ACP 2.6.0，`codex_upstream_acp_completes_a_real_turn` 通过。扩展错误注入测试 `codex_host_command_failures_keep_identity_and_settle_after_client_leaves` 已到达三次真实 MCP 调用，观察到一次成功和两次失败；测试随后把三条 Provider Guardian Review 活动也计入工具次数，因预期 3 条而实际 6 条失败，未到达离场恢复段。该测试及其 ACP 活动投影未改动。原生 App UI 未单独复验。
