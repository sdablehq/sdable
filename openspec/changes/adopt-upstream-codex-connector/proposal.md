## Why

Codex 和 Claude Code 使用上游发布的 ACP 原包。Worker 和 Reviewer 交替执行以后，回放成本按单个角色 Session 衡量。首版接受 Codex 与其他已支持 Provider 一样采用完整回放，切换前须取得真实成本与正确性证据。

## What Changes

- 先以 Codex 2.6.0 精确 npm 制品做独立验收。普通 Queue 是 Steering 不可用时的回退，完整回放按连接能力显式选定。
- 以 ACP 和 Zed 的外部 Agent 边界校准 MCP 验收。Provider 决定何时发起原生审批，Host 呈现真实请求，Host/Core 保有 Sdable 工具准入和治理权限。分别验证两个 Codex 后端的原会话恢复、审批及工具实际效果。
- 交付继续通过 Sdable 目录登记精确包身份、版本和完整性。验收后更换 Codex 安装身份并退役派生包的有效入口。
- 本 Change 修改 bind-codex-connector-to-sdable-release 的 Codex 制品选择，以及 unify-agent-history-read-contract 的 Codex 目标模式。原包验收期间保留既有产品发布状态，集成时同步收敛重叠 delta。
- 首版根据原包实际声明开放能力。依赖旧派生协议的 Codex 精确 Turn、原生分页、私有计时和准备阶段报告未声明时显示不可用或未知。

## Impact

涉及 agent-connection、agent-conversation、受管 Connector 目录及发布注册。调研与验收使用外部 Git 和 OpenSpec；结果单独记录，Human Definition、Accept 与发布沿各自权威推进。
