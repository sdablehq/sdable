# Agent 连接 · 协议与适配

[六域索引](README.md) · [升级方案](#升级方案) · [验收标准](#验收标准) · [贯通验收](README.md#从设置到真实会话) · [本域四方评估](../agent-foundation-assessment.md#协议与适配)

**这个驱动实际支持什么，调用和返回如何对应？** 接收选定入口和运行时提供的通道，负责协议消息、驱动操作、能力与错误映射。输出原生标识和实际回执，保留不支持与结果未知的区别。

| 模块 | 独立评估的问题 | 代码入口 |
| --- | --- | --- |
| 05 通信与协议客户端 | 双向请求、回复与通知是否按连接和方向关联？ | [传输](../../../crates/agent-transport/src/lib.rs) |
| 06 Provider 驱动 | 通用操作是否映射到正确的原生调用并保留原生身份？ | [驱动](../../../apps/desktop/host/src/agent_runtime/providers/mod.rs) |
| 07 能力与模型目录 | 目录声明、实际协商和已生效的模型选项能否区分？ | [能力](../../../apps/desktop/host/src/agent_runtime/connection_capabilities.rs) · [配置核实](../../../apps/desktop/host/src/agent_runtime/acp_session_config.rs) |

## 交接条件

若选错启动配置，查 [接入与管理](access.md) 04。驱动定义如何调用，[运行时](runtime.md) 08、10 确定这次调用属于哪个活跃连接和会话。回包正确但队列误判送达，查 [交互与执行](execution.md) 12。

## 升级方案

**目标**　验证标准 ACP 能否交给独立依赖维护，让每个驱动只负责自己的原生差异。

- **05**　固定候选 Rust ACP SDK 版本、特性和许可，先在独立 Rust 调用方试编。将同一组脱敏协议记录分别交给当前客户端与候选客户端，比较双向请求、通知、取消、握手和断连结果。
- **06**　按 [Orca 会话路由方案](../agent-foundation-assessment.md#一次会话如何贯穿四项能力)定义驱动获取、原生调用和结果返回。保留上游 Codex、Claude 连接器、OpenCode、自定义 ACP 与 Cursor SDK。操作只使用 08 返回的绑定。
- **07**　沿用能力与模型目录。标明目录声明、协商结果和会话实际生效值。连接变化后使旧观察失效，禁止拿上次探测补作本次确认。

**范围与取舍**　05 可以单独否决。仅在候选通过下表、能保留扩展且可删除旧标准 ACP 请求跟踪和编解码时切换。若只能替换类型或需要两套 RPC 并行，记录差异并沿用现有客户端。06、07 仍可独立交付。

## 验收标准

| 模块 | 触发操作 | 通过条件 |
| --- | --- | --- |
| 05 | 用当前客户端与候选 SDK 分别回放正常握手、建会话、流式回复、取消、恢复及错误版本 | 支持路径的消息顺序、原生身份和终止原因一致。错误版本明确失败，未误报就绪，未发送业务消息。 |
| 05 | 并发发送请求和反向请求，跨连接重用编号，并让旧连接迟到或退出 | 只有同连接、正确方向的响应能完成对应请求。旧退出不影响新连接，断连后原等待者均得到明确结果。 |
| 05 | 回放字符串 ID 的 `_sdable/notifications` 请求，以及取消、超时和迟到响应 | 请求按会话路由，取消只结束原请求。与 16 的现有行为一致，扩展不被 SDK 丢弃或改写。 |
| 06 | 在 ACP、Cursor SDK 和一个测试驱动上执行打开、发送、历史、追加和关闭 | 实际调用仅到选中的驱动。缺失能力明确返回不可用。增加测试驱动无需修改历史、追加和关闭入口的通道判断。 |
| 07 | 切换模型与连接，模拟旧能力迟到、选项被拒或无法读回 | 已生效的值可追溯到当前会话。未知、失败与不支持可区分，未核实的选择不显示为已生效。 |

**验收证据**　交付候选依赖清单、两份回放结果的差异、[能力回归](../../../apps/desktop/host/src/agent_runtime/connection_capabilities/tests.rs)和旧路径删除清单。若否决 SDK，列出可复现的阻断场景及再次尝试的条件。

## 回归入口

在两条连接复用请求编号，旧响应和旧退出都不能结束新请求。再检查缺少能力声明时是否如实返回未知或不支持。见[连接回放](../../../crates/agent-transport/tests/transport.rs)与[双向 RPC](../../../crates/agent-transport/tests/rpc.rs)。

相关规格见 [provider-protocol](../../../openspec/specs/agent-collaboration/provider-protocol/spec.md) · [provider-claude](../../../openspec/specs/agent-collaboration/provider-claude/spec.md) · [provider-codex](../../../openspec/specs/agent-collaboration/provider-codex/spec.md) · [provider-cursor](../../../openspec/specs/agent-collaboration/provider-cursor/spec.md) · [provider-opencode](../../../openspec/specs/agent-collaboration/provider-opencode/spec.md)。
