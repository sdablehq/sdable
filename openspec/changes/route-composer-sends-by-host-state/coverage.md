## Scenario coverage

| Requirement / Scenario | 覆盖入口 |
| --- | --- |
| Session 独立拥有普通消息队列 / 空闲 Session 收到消息、运行中连续发送、编辑或删除排队消息、暂停、失败与重启 | `sessionQueue.vitest.test.ts`、`SessionMessageQueue.state.browser.vitest.test.tsx` 和 Composer 浏览器用例。Host `confirmed_idle_requeues_the_same_input_in_fifo_after_the_original_turn_settles` 检查原身份、FIFO、等待结算和旧 Suspended 消息 |
| Session 独立拥有普通消息队列 / Turn 失败后继续队列、派发准入失败与重试、旧保存意见入口退役、旧的未准入继续消息按原身份重试 | 保留 Current 行为与原 Catalog 关联。前两项在 Current 矩阵中已有计划行，仍无单独关联的执行定义 |
| Steering 可用性按实际连接的协商契约确定 / 缓存能力随连接与 Turn 更新、不支持或当前不可引导；已接纳消息按当前 Turn 能力引导或排队 / Human 引导待发送消息、主 Composer 选择本次跟进方式、运行中默认 Steering、能力不可用时回退队列 | Host wire 与 admission 用例、Composer Enter 和按钮用例、`sessionQueue.vitest.test.ts`。覆盖缺失或滞后的缓存、Host 两向对账和不可用时的同一命令 |
| 已接纳消息按当前 Turn 能力引导或排队 / 多消息顺序与在途排斥、原 Turn 在引导前结束、投递结果未知与恢复 | Host Steering 邻近用例验证正常回队、Stop、未知结果、旧暂停队列、交互接续和 FIFO。浏览器用例验证无恢复调用及同一条目展示。bridge 边界用例复现旧结果、错误和 prompt 清理迟到 |
| Steering 可用性按实际连接的协商契约确定 / 内置 Agent 的显式 Steer 接入、派生连接器以实际身份协商安全引导、安全空闲扩展保留上游 Steering 默认行为、Codex 按实际后端接口声明能力、后端探测失败时保留普通队列、新契约只经新初始化生效 | 继续使用活动 Change 的连接协商用例、Host negotiation 和 bridge 契约用例。真实 Codex 入口验证空闲拒绝和安全边界确认 |
| 同轮输入在原生安全边界消费并保留回放身份 / 边界未到达或消费结果未知、Codex 模型响应完整后同轮投递、Claude 纯文本与工具批次同轮消费 | `boundary.vitest.test.ts`、`bridge.vitest.test.ts`、Host Steering 套件及 `verify-safe-steering-live.ts`。此次重新运行真实 Codex 文本路径 |

## 执行证据

- OpenSpec strict 校验通过本 Change、`deliver-steering-at-native-boundaries` 和 Current `agent-conversation`。两个活动 Change 的 Steering Requirement 内容相同。Current Scenario coverage 矩阵生成成功，沿用原 Catalog 身份。
- 六个定向 Vitest 文件 64 项通过。`ProjectEntryChatContent.idle.browser.vitest.test.tsx` 最后整文件复跑 20 项通过。首次运行其中 9 项受并行 Markdown Worker 的 `document is not defined` 影响，复跑通过。应用与质量测试 TypeScript 检查通过。
- 使用受管 Codex ACP 2.6.0 和已登录原生 Codex 的隔离会话。PostModelRequest 同轮注入保持正文冷读逐字一致。错误的边界确认被拒绝。原生 Turn 完成后得到 `promptRequired/noRunningTurn`，历史没有该输入。相同 frame 送入后续 prompt 后收到预期响应，且原生 Turn 身份不同。报告在临时目录 `sdable-safe-steering-YdCZb4/report.json`。
- Host 使用测试应用配置执行 Steering 定向套件。25 项通过，1 项带显式在线环境要求的 Host 回放测试保留 ignored。独立 CR 的结算筛选、边界确认身份、前端对账和迟到 prompt 清理问题已修复并复验。
- 原生验证覆盖 bridge 与官方 Codex 路径。Host/Core 自动回队和浏览器展示由各自目标测试验证。完整打包 App 和 Claude 在线未在本次运行中重复执行。
