# Scenario coverage

状态 Proposed；Current 未修改。Rust 邻近测试由原模块声明和既有 Host 测试入口发现，不新增平行执行器或 Current scenarioBasis。执行结果及限制见 [verification.md](verification.md)。

| Capability / Requirement | Scenario | 实际验证与边界 |
| --- | --- | --- |
| application-exit / 辅助初始化在资源关闭时保留中断语义 | 退出中断有限模型探测 | `live_provider_model_discovery_exit_settles_pending`：本机真实 OpenCode 被该 owner 关闭、回收并结算 Pending，单独显式执行通过 |
| 同上 | 退出中断临时 ACP 发现 | `acp_discovery_close_and_reopen_use_the_original_connection_owner`：实际 ACP fixture 的 session/new 等待、EOF、registry 门禁、目录消费者和重连；`ordinary_work_permit_does_not_lose_an_admitted_close_intent` 与 `first_close_reports_a_slow_cooperative_connection_then_reaps_it_on_retry` 分别验证工作准入与初始化写入的同类中断 |
| 同上 | 关闭与真实故障并发 | process deadline/输出故障、TaskSupervisor 回归通过。既有 ACP timeout/cleanup 用例仍失败，基线同样失败；不宣称全部相关验证通过 |
| agent-connection / 关闭中断的目录发现保持可恢复 | 关闭中断结束原发现代次 | 有限目录测试走生产 `discovery_outcome → settle_catalog → stop_model_discovery`，验证 Pending、无失败诊断、配置资格保留与旧代次拒绝；`owner_close_is_not_an_incident_but_its_handling_failure_remains_visible` 验证实际后台报告消费者 |
| 同上 | 返回应用后恢复未完成目录读取 | 有限目录与 ACP 测试验证原 Ensure 入口对 Pending/Loading/Ready/Failed 的选择、去重、重查和不发送 Prompt；取消退出、更新返回及迟到结算触发 Ensure 的 App 接线由源码检查覆盖。真实 OpenCode 独立重新读取成功；未观察修复后原生 App 的返回入口 |
| 同上 | 中断伴随处理失败 | `discovery_interruption_never_hides_a_handling_failure` 和后台报告消费者测试通过，保留主 errorId、handling failure 并报告；真实 reader 故障经 ACP 工作拒绝仍保留原身份 |

Current coverage 命令成功生成矩阵；两个相关 Capability 共 198 个 Current Scenario，其中 27 个既有行没有测试绑定。该矩阵不覆盖上表六个 Proposed Scenario，不能用其成功退出推断覆盖完整或用例通过。
