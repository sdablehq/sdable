## OpenCode 接纳与消费

1. 固定源码依据为 OpenCode v2.5.1。_session/steering 对活跃会话接纳后返回 injected；在原执行收尾时入箱仍可能留待以后处理。官方源码见 https://github.com/anomalyco/opencode/blob/v2.5.1/packages/cli/src/acp/turn.ts 。区分原输入认领、运行时接纳、Sdable 认定本轮已消费。
2. **已决策的兼容假设。** 在本次认领的原会话、原 Turn 且仅一项在途的有序助手输出中，以接纳所对应的当前输出 A 为参照，首次从 messageId A 切到不同的 B 时，Sdable 即认定该输入已由原 Turn 消费，位置在 A 之后、B 之前。这是产品接受的推定，可能与模型实际读取时刻有偏差。旧制品缺少独立 delivered 或 LLM 回执本身不构成否决理由；同一 A 的新分块、换行或工具结束不触发。回包与输出交错时保留同一认领的有序观察，避免把已经到达的 B 错过或把提交前的切换误配给它。
3. 适配器独占原生字段、输入关联和该推定。公共 Host 只取原输入、目标 Turn、消费结果与可用位置，持久结算一次；页面按同一锚点呈现。后续出现能直接关联本提交的消费及位置事实时，只替换 OpenCode 判定依据。该假设已经选定，施工按此验收。
4. 冷读沿用原生历史顺序和已有稳定身份，两个同文提交分别对应；同一项只展示一次。尚无 A/B 对、原 Turn 已结束、取消或断连时，保留已知接纳和原认领；后续 Turn 的切换不能补证原 Turn。明确未消费且可安全再派发时按既有分流，停止走暂停，仍未知走 Uncertain，恢复查询不触发推理。已结算后停止不回撤既有锚点。
5. 原执行限定、稳定输入关联、正文与附件及必要补充的完整交付仍分别核验。未发送且条件不适用走普通队列。若某制品需要补足原执行限定、身份或有序输出，最小扩展限于对应缺口；外部制品的发布及可用性独立核验。此类约束不另设模型直达回执门槛。沿用正式存储版本规则处理必要的持久化差量。
## 页面语义、接入选择与既有约束
- 在已发出或 injected 时展示原输入的等待状态；原 Turn 的首次有效 A→B 确立后才在正式聊天流发布「从这里起」的位置。正文匹配不能结算一项认领。验收同一 A 内继续输出半句话、两个同文输入，以及 B 与回执交错。冷读按原生历史顺序还原。
- [Zed 消息排队与 Send Now](https://zed.dev/docs/ai/agent-panel#queueing-messages)把排队、下一步介入和立即打断分为不同操作。Sdable 保留显式 Stop 与既有队列。首段输出还未形成原生历史时，立即打断会让重开后的初始输入紧挨 Steering 气泡；本成员不引入 Send Now。[T3 Antigravity 边界](https://github.com/pingdotgg/t3code/blob/ff240852570a9f66ca3ca5b1388b743fc345411a/apps/server/src/provider/acp/AntigravityProtocol.ts#L1298-L1330)提供「适配器解释原生事件」的例子；其 usage_update 只适用于该家，OpenCode 的依据按本方案 A→B。
- 使用现有 OpenCode ACP 连接器；server/SDK 是另一种原生调用路径，本专项只为 Cursor 切换路径。权限沿用 provider-opencode 已有映射，未声明 approveForMe 在派发前拒绝。模型 variants 按当前来源和可执行维度映射，权限模式数量与模型参数分别核对。
- 子 Agent 的父子会话与生命周期由 Sdable delegated-sessions 管理。既定的 OpenCode 适配方向是由本家受管启动配置禁用原生子 Agent，委派走 Sdable。此为独立接入事项，当前 Steering 验收不代表该配置已落地。
- [T3 的 OpenCode v2 同轮追加](https://github.com/pingdotgg/t3code/blob/ff240852570a9f66ca3ca5b1388b743fc345411a/packages/provider-opencode/src/server/v2/adapter.ts#L5476-L5561)提供更近的对照。它从会话与输入身份派生 inboxID，准备附件之前和写出之前各核对一次活动 Turn，以 delivery=steer 派发；明确拒绝与写出结果不明分开处理。Sdable 在现有认领上采用原 Turn 核对与失败分流。inboxID 与 SDK 接口属于 T3 所选路径，当前 ACP 的位置判断仍以原 Turn 的 A→B 为准。