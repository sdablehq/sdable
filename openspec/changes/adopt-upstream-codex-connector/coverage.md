# Scenario coverage

此表区分真实上游执行、既有 Host 责任和待完成的原生验收。实际运行方法与结果见 [verification.md](verification.md)。

| Capability | Proposed Scenario | 本轮证据 | 切换前补齐 |
| --- | --- | --- | --- |
| agent-connection | Codex 精确原包连接所选后端 | 生产安装器通过隔离 Registry 核验并安装了两个原包；Codex 两个明确选定的后端均通过真实 Host ACP 1 初始化并完成 Turn | 通过公开发布目录回读正式制品 |
| agent-connection | MCP 审批维持原生语义 | 两个后端在原生显式策略下实测取消、放行和业务失败。真实 Host 用同一调用 ID 还原工具和参数，按原选项拒绝零执行、允许一次。 | 用真实 Sdable 工具验证操作和选项呈现、取消零执行、允许后单次执行和终态，分别验证两种后端 |
| agent-connection | 已发布 Reviewer 工具沿用本轮审批规则 | 定向 Host 验证当前 Turn 的精确关联、单次允许和越界零执行。真实 CLI 和 App 后端 Reviewer 各七个场景正式提交并回读结果 | 原生 App 的完整 Ready 工作流 |
| agent-connection | 原生策略直接允许的 MCP 调用仍经过 Sdable 准入 | 两个后端在标准 stdio 注册下均直接运行合成工具。该结果只提供 Provider 层对照。 | 以真实 Sdable 工具验证正常调用、越界调用、Human 治理动作及结果未知后的恢复，分别记录 Provider 策略与 Host/Core 准入结果 |
| agent-connection | 原会话经新进程恢复 | App 与 CLI 均用实际派生包创建会话，真实 Host 用原包继续同一 ID；下一 Turn 复述此前标记。App 后端另实测临时写锁 | 验证 Sdable 已持久绑定的原 ID，覆盖派生包留下的实际会话、占用时稳定诊断和解除占用后的显式重试 |
| agent-conversation | 运行中输入进入普通队列 | 真实原生 App 用原包在首轮运行时接纳两条 Pending，三轮不重叠并按 FIFO 结算。取消和在待发时停止 Host 后，均验证重启保留、明确恢复后仅执行一次 | 默认调试栈的旧 IPC 崩溃单独记录，原生用例使用扩大栈配置 |
| agent-conversation | 单个 Worker 或 Reviewer 会话完整回放 | 原包用独立进程 `session/load` 读原角色会话，真实 Host 回放旧包会话后保持单次执行；已记录内容、更新量、耗时和内存 | 在 Sdable 原生 App 上验证缓存提交、失败保持旧快照、真实角色样本成本与 UI 首次可读时延 |

现有正式安装身份在 `apps/desktop/host/src/agent_connectors/npm_directory.rs`；MCP 事件、审批相关性和展示分别由 `agent_runtime/acp_transport/readers.rs`、`agent_runtime/providers/codex_mcp.rs` 等既有 owner 承担。候选目录和实现已换包。Current 随集成同步包身份、Queue 和完整回放边界，公开发布继续单独验收。
