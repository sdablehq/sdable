## Why

本 Change 继续保留 Ready 请求与 Reviewer 的持久来源；原提案中的 requester 分组、复核子详情及历史对话入口已由 WorkRound Reviewer Current 规格替换。

证明复核 Session 当前独立出现在工作会话旁，缺少本轮实际请求者。Ready 接纳知道实际 Session，但异步任务只保留可跨工作会话复用的 execution ID，无法由该 execution 的旧 sessionId 证明本轮来源。既有 parentSessionId 承担真实委派控制，不能作为纯展示关系复用。

## What Changes

- Ready 回执保存 Host 接纳时的实际 requesterSessionId；复核保存 readyRequestId，形成不可改绑的 reviewer → Ready 请求 → worker 来源链。
- reviewer Session 与 EvidenceReview 在既有 Project SQL 事务中一起提交，失败不留下缺少复核身份的可运行 Session；派发发生在提交之后。
- Project layout 3→4 显式扩展持久 JSON；历史缺少来源时保存 null，不从 execution、时间、标题或当前选择猜配。
- Host 轻量反向投影来源、稳定轮次与真实状态；UI 复用现有单层折叠、十项分页和只读详情，返回时保留 worker 草稿、附件与滚动现场。
- parentSessionId、父子控制与停止范围保持不变；语义评审标准和 verdict 持久结构保持原责任，结果提交通道改为专用工具。
- Ready 新提交仅向根工作会话开放；普通子任务保留只读 status，由父会话汇总后提交。Host 独立拒绝子身份直接 submit；历史来源不改绑。

- 从已有 Session 事实声明式组合本次涉及的上下文与工具能力；reviewer 通过专用工具上报结论，旧回复 JSON 解析路径删除。

## Impact

涉及 ready-acceptance、trusted-evidence-candidate-gate、agent-subagents、agent-tool-access、storage-compatibility 的 Proposed 增量。agent-conversation 和 agent-activity-presentation 的固定身份、只读浏览与事实投影保持适用。

保留 delegate-conversation-history-to-agents、consolidate-storage-and-unify-upgrades 和 remove-source-fingerprint-gates 的未收口边界。Current 不在本任务推广。结果 Modal 与 Preview 对齐仍不属于本项。经用户明确扩展范围，本项将 reviewer 结果传输替换为专用上报工具，并删除旧回复 JSON 解析入口；不修改通用 Transcript 的 commentary/final 展示或合并机制。

## 2026-10-18 MCP 结果契约衔接

本次 MCP 衔接已推广到 [Current 工具结果](../../specs/agent-tool-access/spec.md)与 [Current 错误报告](../../specs/error-reporting/spec.md)：常规拒绝默认不上报、异常沿既有旁路报告，业务终态与调用结果分别表达。Ready 与 Evidence 分别遵循 [Current Ready](../../specs/ready-acceptance/spec.md)和 [Current Evidence](../../specs/trusted-evidence-candidate-gate/spec.md)。本 Change 的其他差量仍保持原状态，非 MCP 协议不变；旧验证记录不自动证明本轮行为。实际证据、保留失败与未验证范围见本次实施记录。
