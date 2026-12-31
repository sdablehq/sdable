# Agent 连接 · 交互与执行

[六域索引](README.md) · [升级方案](#升级方案) · [验收标准](#验收标准) · [贯通验收](README.md#从设置到真实会话) · [本域四方评估](../agent-foundation-assessment.md#交互与执行)

**这条消息发出去了吗，这一轮发生了什么？** 接收已获准的输入和目标会话。按消息与轮次关联投递证据和执行结果。项目材料选取、未知后是否重试、工作是否通过验收由 Sdable 决定。

| 模块 | 独立评估的问题 | 代码入口 |
| --- | --- | --- |
| 11 消息与上下文 | 交给驱动的内容是否保留已选材料、附件和指令边界？ | [结构化输入](../../../crates/sdable-core/src/session/structured_input.rs) · [补充材料](../../../apps/desktop/host/src/agent_runtime/agent_input.rs) |
| 12 投递与轮次控制 | 排队、发出、接收、追加、停止与未知结果各有什么证据？ | [队列](../../../crates/sdable-core/src/session/message_queue.rs) · [追加](../../../apps/desktop/host/src/agent_runtime/steering.rs) |
| 13 事件与输出 | 流式正文、工具进度、用量和终态是否归到正确的轮次？ | [事件](../../../apps/desktop/host/src/agent_runtime/acp_updates.rs) · [结算](../../../apps/desktop/host/src/agent_runtime/session_controller/settlement.rs) |

## 交接条件

缺原生回执查 [协议与适配](protocol.md) 05、06。目标会话失效查 [运行时](runtime.md) 10。遇到待回答请求查 [双向协作](collaboration.md) 14。把已核实的输入、输出、顺序和投递状态交给 [数据与运维](history.md) 17 保存。能在历史中读到一句话，不能证明 Agent 已收到。

## 升级方案

**目标**　让每次发送、追加、停止和恢复都有可核对的投递证据，避免重复派发。

- **11**　保留结构化输入和按驱动交付的补充材料。核对接纳时的输入身份、材料范围和目标轮次，驱动只编码已获准的内容。
- **12**　在 Rust 驱动边界采用 Orca 的回执语义，区分已接收、已进入传输但待确认、明确拒绝、结果未知。保留确定未写出的证据。等待启动或恢复期间允许停止，写出前复查会话绑定和停止状态。
- **13**　沿用原生事件和现有结算。按实际消息、调用和轮次关联正文、工具、用量与终态，标记回放来源，将可见事件和独立的投递结论交给 17。

**范围与取舍**　Core 保留唯一持久队列和重试决定。驱动不引入 Orca 的日志或另一套调度循环。接收回执只证明已接收，执行完成和项目验收分别判断。

## 验收标准

| 模块 | 触发操作 | 通过条件 |
| --- | --- | --- |
| 11 | 发送含图片、引用及补充材料的消息，再切换至不支持图片的模型 | 支持时顺序、位置和授权范围一致。缺少必要能力时在发送前明确拒绝，原输入可修复，无静默丢图或跨轮材料泄漏。 |
| 12 | 阻塞会话打开，在首次可能写出前停止，再让打开成功 | 本轮 Prompt 写出次数为零。迟到就绪不重新启动已停止的轮次，重启后也不补发。 |
| 12 | 分别模拟写出后断线、收到接收回执后断线、等待超时后原回执到达 | 无接收证据时不得显示成功，已确认接收不能因断线抹掉。仅超时不推断拒绝。迟到回执只核对原输入，重启不自动重发。 |
| 12 | 在轮中追加，分别让原轮仍活跃、刚结束或已经换代 | 确认注入时只出现一次并保留插入位置。原轮失效时不误投到其他轮次，不自动另起一轮。 |
| 13 | 交错输出正文、工具更新、用量、旧会话事件和历史回放 | 事件只进入所属轮次。回放不新增执行、不重复记录用量。缺失用量保持未知，子会话结束与断流均不能单独结清父轮。 |

**验收证据**　可控驱动记录实际写出次数、接收回执与终态，对照[停止和超时测试](../../../apps/desktop/host/src/agent_runtime/acp_host/timeout_tests.rs)、[材料交付测试](../../../apps/desktop/host/src/agent_runtime/acp_host/turn_supplement_tests.rs)和[迟到回执测试](../../../apps/desktop/host/src/agent_runtime/steering/boundary_tests.rs)。真实会话单独保留停止前后和重启后的队列记录。

## 回归入口

运行中追加消息后断线。只有已确认的追加才能显示已注入，未知时保留原输入，重启不自动重发。见[追加投递测试](../../../apps/desktop/host/src/agent_runtime/steering/delivery_tests.rs#L157)、[队列测试](../../../crates/sdable-core/src/session/message_queue/tests.rs)及[断线验收](../../../openspec/changes/reconcile-agent-delivery-after-reconnect/tasks.md)。

相关规格见 [context-materials](../../../openspec/specs/agent-collaboration/context-materials/spec.md) · [guide-discovery](../../../openspec/specs/agent-collaboration/guide-discovery/spec.md) · [turn-material-delivery](../../../openspec/specs/agent-collaboration/turn-material-delivery/spec.md) · [turn-admission](../../../openspec/specs/agent-collaboration/turn-admission/spec.md) · [turn-settlement](../../../openspec/specs/agent-collaboration/turn-settlement/spec.md)。

本地历史变更涉及 [turn-admission](../../../openspec/changes/persist-local-session-history/specs/agent-collaboration/turn-admission/spec.md) · [turn-settlement](../../../openspec/changes/persist-local-session-history/specs/agent-collaboration/turn-settlement/spec.md)。
