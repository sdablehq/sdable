# 场景覆盖

| Requirement | 验证 |
| --- | --- |
| 连接层以 ACP 为唯一协议并按协商结果启用能力 | 同一 Agent 初始建立、跨连接复用、能力增减、独立 Agent、重启刷新及实际协议失败 |
| Steering 可用性按实际连接的协商契约确定、已接纳消息按当前 Turn 能力引导或排队 | 当前连接和 Turn 可用性、单次队列快照、契约丢失不发送不安全请求、接纳后投递未知继续保留 |
| 同一个 Agent 有多个会话或连续操作 | 原生材料与隔离探测次数、不同会话复用、命令失败传播 |

## 执行证据

- Host 定向回归执行 44 项并全部通过，另有两项需认证的真实 Steering 业务用例按测试定义保持忽略。OpenSpec 严格校验和仓库 Scenario coverage 投影通过。
- new_steering_support_waits_for_a_new_application_owner 验证本次运行保持不支持及新应用 owner 重新启用。
- a_new_connection_preserves_support_and_checks_its_steering_wire_contract 验证连接替换仍使用同一份能力清单，协议不兼容时安全请求不可用，普通会话仍可工作。
- initialized_isolation_is_shared_by_sessions_and_replacements 验证跨 Session 和替换实例只运行一次子进程。delegated_prompt_rejects_the_initialized_failure_before_opening_session 验证失败结论复用且拒绝前未开会话。
- Connector 构建执行了 56 项上游衍生测试、39 项本仓库测试及打包产物历史协议测试。实际构建产物与本机 Codex 后端完成三次 ACP 初始化，仅第一次执行 schema 导出。
- 队列及实时事件 WebView 回归执行 29 项。真实 Agent 证据覆盖初始化和探测复用，未执行认证后的业务 Prompt 或测量用户可见时延。
