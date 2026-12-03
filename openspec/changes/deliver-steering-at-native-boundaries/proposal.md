# Why

运行中直接 Steering 会抢占 Codex 尚未完成的模型响应，已显示正文可能没有原生持久记录。CC 安全 Hook 输入保存为 attachment，而官方普通消息回放过滤它。官方桥接又丢失原生轮次关联，使冷读不能恢复同一 Core Turn 的状态和操作。

# What Changes

- 应用随包交付 ACP 适配器，启动完整性验证后的官方桥接原包；Host 仍只连接 ACP。删除受管 Codex/CC 的直接抢占式 Steering 入口。
- Codex 同步 PostModelRequest 后调用官方 Steering；CC 在 Stop/PostToolBatch 调用连接声明的 `_session/steering`，当轮必需补充经同一次提交的 UserPromptSubmit Hook 交付。复用既有 durable claim、输入 frame、Uncertain 和 Host-owned idle。
- 原生身份驱动实时及完整回放的同一投影；CC 仅识别本产品输入 frame 的 hook attachment，忽略重复摘要，不把 CC UUID 冒称 Codex Turn。
- 复用已有 Core anchor/Turn 状态及聊天分段，不建立持久正文库。明确未消费与未知结果。对消费结果未知的请求禁止自动重投。普通发送的明确空闲回退由 [Host 发送路由差量](../route-composer-sends-by-host-state/proposal.md) 记录。

# Impact

受影响：应用运行时 sidecar、受管 Connector 启动/版本、ACP Steering/历史投影、相关最小测试。原生分页、其他 Agent、权限政策及正式发布不在范围内。本 Change 接管 unify-agent-history-read-contract 的同轮丢文与轮次关联问题；该 Change 等待上游分页的任务继续独立。
