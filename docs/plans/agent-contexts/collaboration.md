# Agent 连接 · 双向协作

[六域索引](README.md) · [升级方案](#升级方案) · [验收标准](#验收标准) · [贯通验收](README.md#从设置到真实会话) · [本域四方评估](../agent-foundation-assessment.md#双向协作)

**Agent 在等谁响应，谁有权答复或执行？** 接收已绑定的请求、可用工具范围和业务方的授权决定。把结果交还原调用方。工具的实际业务效果由接收命令的领域确认，正式委托和 Observer 交付时机由 Sdable 决定。

| 模块 | 独立评估的问题 | 代码入口 |
| --- | --- | --- |
| 14 交互与授权执行 | 权限和提问是否只交给原会话中仍有效的请求？ | [权限](../../../apps/desktop/host/src/agent_runtime/acp_permission.rs) · [提问](../../../apps/desktop/host/src/agent_runtime/acp_elicitation.rs) |
| 15 工具与宿主服务 | 工具发布、准入、调用、取消和结果是否按同一调用关联？ | [MCP 注册](../../../apps/desktop/host/src/agent_runtime/mcp_registry.rs) · [请求](../../../apps/desktop/host/src/agent_runtime/acp_mcp_bridge/request.rs) |
| 16 多会话协作与主动通知 | 子会话与主动通知能否准确寻址、取消和隔离迟到响应？ | [委托](../../../apps/desktop/host/src/agent_runtime/delegation.rs) · [通知](../../../apps/desktop/host/src/agent_runtime/notifications.rs) |

## 交接条件

请求在协议上认错 ID 查 [协议与适配](protocol.md) 05。原会话已关闭查 [运行时](runtime.md) 10。回答是否接续到正确一轮查 [交互与执行](execution.md) 12。若工具写入后断线，向业务方按原调用查证，不能靠重发工具来验证。

## 升级方案

**目标**　更换底层协议或会话绑定后，审批、工具、委托与主动通知仍只影响原调用。

- **14**　让标准反向请求从 05 进入既有权限和提问处理器。以连接、会话和原始请求 ID 关联回答，统一处理关闭、取消和过期。批准政策与用户决定留在 Sdable。
- **15**　保留 MCP 注册、工具准入和业务处理器。将回调绑定到 08 返回的资源，回收时只撤销本次持有的等待。业务提交和回复传输分别记录结果。
- **16**　保留现有委托、通知查询和轮次校验。原生父子关系只用于定位活动。Observer 仍在下一自然轮交付，Workspace 只有在规则允许的工具结束点才提前通知。

**范围与取舍**　保留现有通知扩展和工具桥。若 05 切换 SDK，先验证旧桥行为可经新客户端完整到达。未通过时保持既有通路，不同时注册两份处理器。

## 验收标准

| 模块 | 触发操作 | 通过条件 |
| --- | --- | --- |
| 14 | 并发提出两个内容相同的审批或表单请求，取消一个，对另一个重复回答 | 只向有效请求送达一次答复，已取消请求无执行效果。等待人答复时另一会话仍可处理消息。 |
| 15 | 在隔离项目分别拒绝和批准一次有写入效果的工具，再模拟提交后回复丢失 | 拒绝产生零次写入，批准产生一次写入。原调用可查到已提交结果，断连、重开与回放均不追加写入。 |
| 15 | 长工具运行时发起查询，再取消原连接 | 查询不被长调用阻塞。只回收原连接的等待和回调，其他会话的工具仍可用。 |
| 16 | 旧轮查询取消或超时后返回，同时新轮发起通知查询 | 旧结果不交给新轮，不消耗新轮通知。历史重放不触发通知、工具执行或正式委托。 |
| 16 | 同轮存在 Observer 意见和 Workspace 推进，随后结束工具并发起下一自然轮 | 工具结束时只能交付符合条件的 Workspace 通知。Observer 留到下一自然轮，不为通知伪造用户消息。子会话结束不自动结算父任务。 |

**验收证据**　用[表单测试](../../../apps/desktop/host/src/agent_runtime/acp_elicitation/tests.rs)、[桥接并发测试](../../../apps/desktop/host/src/agent_runtime/acp_mcp_bridge/concurrency_tests.rs)和通知测试记录请求归属、答复次数、实际业务写入次数与交付轮次。真实验证使用隔离项目和可核对写入次数的测试操作。

## 回归入口

同一会话的旧通知请求取消后再开启新一轮。旧请求不得消费新通知，下一自然轮的材料不得提前交付。对照[主动通知测试](../../../apps/desktop/host/src/agent_runtime/notifications/tests.rs)、[工具重放测试](../../../apps/desktop/host/src/agent_runtime/acp_mcp_bridge/replay_tests.rs)和[通知变更](../../../openspec/changes/add-agent-notifications/proposal.md)。

相关规格见 [session-interactions](../../../openspec/specs/agent-collaboration/session-interactions/spec.md) · [turn-surface](../../../openspec/specs/agent-collaboration/turn-surface/spec.md) · [tool-requests](../../../openspec/specs/agent-collaboration/tool-requests/spec.md) · [tool-results](../../../openspec/specs/agent-collaboration/tool-results/spec.md) · [delegated-sessions](../../../openspec/specs/agent-collaboration/delegated-sessions/spec.md) · [governed-sessions](../../../openspec/specs/agent-collaboration/governed-sessions/spec.md) · [reviewer-continuation](../../../openspec/specs/agent-collaboration/reviewer-continuation/spec.md)。

本地历史变更涉及 [delegated-sessions](../../../openspec/changes/persist-local-session-history/specs/agent-collaboration/delegated-sessions/spec.md)。
