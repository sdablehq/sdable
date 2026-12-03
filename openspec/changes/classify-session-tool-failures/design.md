# 会话工具失败如何分流

## 决策树

```mermaid
flowchart TD
    A["收到请求"] --> B{"① 信封有效且当前工具可路由？"}
    B -->|"否"| P["JSON-RPC error；可控客户端转告 Agent"]
    P --> Q{"当前发布面有独立的 Host 故障证据？"}
    Q -->|"有"| T["沿源 errorId 报告一次 toast"]
    Q -->|"无"| N["无故障 toast"]
    B -->|"是"| C{"② 操作及必要后处理已按契约履行？"}
    C -->|"是"| S["ToolOutcome::success；返回业务事实"]
    C -->|"否"| D{"③ owner 能证明是纯拒绝？"}
    D -->|"是"| R["ToolOutcome::failed；返回具体原因与 issues"]
    R --> N
    D -->|"否"| F["保留主错误、已提交事实与 handling_failed"]
    F --> V["通道可用时返回失败回执与适用诊断"]
    F --> T
```

1. **路由由当前会话的 Host 工具面负责。** sidecar 处理信封和标准 JSON-RPC 错误，Host 用本次路由持有的声明和 handler 判断是否存在内部不一致。以同一有效面的证据判断；正常换轮、目录变化、历史回放的显式准入各沿原 owner 处理。复用当前注册事实，不增加上一次 list 的全局缓存。协议失败通过可控客户端传给 Agent。外部 Provider 决定其模型可见性；通道已断时记录可观察到的传输失败和未确认范围。
2. **业务完成由承诺该操作的 owner 判断。** 读取 failed 回执、收到取消回答、复核保存 approved=false、约定等待到期，均可正常履行调用。按现有 [Git 材料变化差量](../report-mcp-git-material-changes/specs/agent-tool-access/spec.md)产生的 continue 也是正常结果。已提交后回执失败时保留原身份、已知提交与未确认范围，沿原请求回读。
3. **报告资格在源错误仍可辨认时决定。** 有明确业务检查且必要处理成功才是纯拒绝。若拒绝后清理失败，应同时保存业务原因与实际清理故障。对异常走原诊断通道，按发生身份去重；Agent 看见的 isError 不参与通知判定。

## 最小实施边界

| 位置 | 当前问题与调整 |
| --- | --- |
| Core 错误传播 | 在现有 ErrorInput 上提供 operation_rejection()，返回可借用的 OperationRejection。沿源链取出拒绝，并检查是否附带处理故障。仍有布尔调用方时，由 is_rejection() 委托这一个判定。 |
| Host 工具回执 | ToolOutcome 负责 Agent 回执。将失败构造器 rejected 改为 failed。handler 与 bridge 复用一份纯拒绝投影；保留业务 issues、缺省 data 与已有诊断，以 owner 的业务载荷为基础，沿已有诊断位置附加适用信息。实施时核对已有消费者，避免诊断覆盖业务字段。直接返回 ToolOutcome 的领域操作仍可承载附件和部分结果。 |
| 异常与协议 | handler 异常保留 ErrorInput 或已有 ScopedError；bridge 派生回执与独立报告。保持生命周期 NotAdmitted、自身 panic、报告失败及 handling_failed 的既有语义。sidecar 将未知工具与非法信封映射到适用的 JSON-RPC error；若已有 Host 故障，先保留其诊断。 |
| Plan | 具体 OpenSpec 操作解释校验结果和命令响应。文档检查失败保留结构化 issues；缺少 Node/CLI、启动失败、依赖输出不可解析、仅有退出状态且不能证明内容拒绝等走异常。禁止根据 stderr 文案、章节名或非零状态猜测类型。 |
| Change、Principles | 仅把 Agent 请求参数的反序列化失败交给输入检查 owner 声明拒绝。持久记录解码、提交与输出序列化沿其故障路径处理。 |
| Preview | 在浏览器和原生共用的 upstream_tool_outcome 区分已知前置拒绝、未知上游失败与真实断连；上游仅给出 isError 时保留原结果和诊断。 |

## 横向范围

当前 [SessionFeature 声明](../../../apps/desktop/host/src/agent_runtime/capabilities/session_features.rs)有 42 个自有工具；Preview 另有 26 个 browser 与 15 个 native 目录入口。计数用于评审，实际可用范围由当轮注册决定。

| 功能（自有工具数） | 代表性验收边界 |
| --- | --- |
| Plan（5）、Change（1）、Principles（2） | 同一 Plan 对比文档拒绝与工具缺失；两个创建入口分别核对错误输入与原存储错误。 |
| Preview（4） | 上游错误内容、附件、元数据与真实断连的处理。 |
| ContextAccess（3） | 批量条目部分拒绝保留成功项，真实读取异常独立报告。 |
| HumanInteraction（3）、Subagents（7） | 正常取消、等待到期、所有权拒绝及传输或持久化故障。 |
| Guides（2）、ProjectServices（8）、AgentSettings（1） | 版本、引用和配置拒绝；配置读取成功取得不可用事实；实际提交故障。 |
| ChangeDelivery（5）、EvidenceReview（1） | 业务否定、读取历史回执与真实执行或保存故障。 |

实现依据见 [Core 错误](../../../crates/sdable-core/src/error.rs)、[Host 工具回执](../../../apps/desktop/host/src/agents/tool_outcome.rs)、[bridge](../../../apps/desktop/host/src/agent_runtime/acp_mcp_bridge/request.rs)及现有统一结果设计。MCP 区分协议错误和工具执行错误，模型接收前者为 MAY，接收后者为 SHOULD。Codex 的遥测区分未得到结果和收到失败结果；Zed 将调用错误交给 Agent。Sdable 的 Human 通知资格由自身 error-reporting 负责。[MCP 适配版本](https://modelcontextprotocol.io/specification/2025-11-25/server/tools#error-handling) · [Codex](https://github.com/openai/codex/blob/main/codex-rs/core/src/mcp_tool_call/telemetry.rs) · [Zed](https://zed.dev/docs/ai/mcp#error-handling)
