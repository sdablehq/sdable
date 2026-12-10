## 1. 按能力归位
- [ ] 建立基线清单，逐条标记现有入口、支持范围和对应 Scenario。核对 deliver-steering-at-native-boundaries、restore-shared-turn-feedback、unify-agent-history-read-contract、freeze-agent-initialized-capabilities 的相关差量，区分 Current 与在议行为。
- [ ] 迁移认证与启动策略、剩余模型配置映射、Turn 工具范围投影、预热和关闭检查；共享代码保留资源 owner、标准 ACP 与归一化结果。
- [ ] 逐家迁移普通输入与回放解码、item 终态与失败解释、MCP 审批关联，再贯通 Steering 协商、注入、记录和释放。归位触及的 Host、命令与 sidecar，删除旧分支和可达旁路。
## 2. 验收
- [ ] Codex/Claude 用真实 Agent 验证既有安全引导及原会话归属。覆盖连续输入、目标 Turn 先结束、补充上下文、迟到回执、记录后释放失败。冷重开按该连接实际支持的读取模式验收；完整回放、分页、仅续聊分别记录。
- [ ] Cursor/OpenCode 走各自已有普通发送与历史路径，核对正文、附件顺序、能力限制与原身份。用定向故障用例验证未知不重发、同文不同输入、冷读缺切点、原生交互过期及持久问题跨 Turn。
- [ ] 对照基线清单从实际调用方反查残留。从上游真实字段反查生产者、从页面与持久结算反查消费者，既检索厂商名也检索没有品牌名的屏障、等待和固定时序。重点检查 session_message_steering、acp_transport、acp_permission、input_replay、acp_host、warmup 和受管 sidecar；共享路径只剩注册装配、ACP 契约和 Sdable 业务校验。运行 OpenSpec 校验、Scenario coverage 和受影响的实现测试，分列真实 Agent、原生 App、夹具和未验证范围。
- [ ] 为前置核心 Spec 的方言归属 Scenario 构造同形私有回执、不同协商结果；从适配器到 Host 核对只有原操作能结算，消费未知的输入保持原身份。按前置核心 Spec 的同轮输入结算契约核对结果。
- [ ] 对既有已支持的同轮路径验证两段连续输出与中间追加。先交付仅能证明前一回复结束的事件，核对正式流尚未建立该追加的锚点；再交付可关联到目标 Turn、原认领与位置的本家证据，核对实时流仅发布一次。重开按实际历史能力核对位置；证据缺失保留诊断，消费未知不重投。
- [ ] 对没有该能力的现有接入核对队列路径。验证其他接入的同形事件、旧连接的迟到回执均不能为当前输入补出消费或位置。