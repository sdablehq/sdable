## Decisions

Orca 9cd269192b8e1b326e2f6ddffd0958e509ffcf59 的 structured-agent-session-queued-send-pick.ts 按活轮设置判断追加资格，structured-agent-session-dispatch-outcome.ts 单独表达接收证据。Sdable 的 Core 已保留原消息和轮次快照，Host 在同一事务内选择认领或等候，沿用该入口比较模型、推理强度、服务档位和权限。无法按这次选择追加时，既有队列负责以后用原快照启动，停止和未知结果仍受原规则约束。

桌面读取原队列消息的 promptDelivery。异常状态才展示，失败仍在原详情内，不以 dispatched 推断接收，不从执行结果反推投递。旧记录无证据时维持原反馈。复用已有状态和消息身份，不引入依赖或新的传输层。复核同配置追加、停止与失联、普通气泡和隔离桌面真实会话。
