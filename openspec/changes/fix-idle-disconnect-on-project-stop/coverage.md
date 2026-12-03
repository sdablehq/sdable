# Scenario coverage

行为由 `specs/agent-connection/spec.md` 的 Proposed 差量定义。以下为对应的 Host 验证入口。

| Requirement / Scenario | 验证入口 |
| --- | --- |
| 闲置 Session 运行资源按可恢复能力有界回收 / 项目停止接手已开始的闲置回收 | `project_stop_receives_idle_commit_before_reporting_transport_stopped`：真实数据库中的 Connected 变为 Disconnected，原绑定和暂停队列保留。 |
| 同上：项目进入 Quiescing、应用与项目同时观察 | `quiescing_project_and_app_exit_share_one_idle_disconnect_commit`：普通写入被拒绝，原激活续作成功，Session revision 只增加一次。 |
| 同上：必要写入失败、显式重试 | `project_stop_preserves_idle_disconnect_write_failure_for_original_retry`：真实 SQLite 写锁使持久化失败，原错误身份和 owner 保留；解锁后由应用重试原提交，Provider close 只收到一次。 |
| 同一 Requirement / 方案执行由原执行 owner 收尾 | `idle_sweep_leaves_plan_execution_to_its_original_owner`：同一受控 ACP Host 上扫描活动和待收尾方案，正常回收到期聊天，由原方案执行路径确认资源收尾。 |
| 同一 Requirement / 正常回收未完成或失败、新使用与闲置回收同时发生 | `idle_reclamation` 既有测试组。 |
| `application-exit` Current / 当前或退役 ACP 连接尚未退出、关闭后异常结果的显式重试 | `connection_shutdown_tests`、`acp_process::registry::tests` 和 `commands::app_exit` 既有测试组。 |
| `application-lifecycle` Current / 活动项目完成关闭 | `startup_preparation::project_closing::tests` 和 `project_stores::tests::stop_reconciliation` 既有测试组。 |

验证边界：受控 ACP fixture 覆盖该故障；真实 Cursor 已通过空闲连接关闭。真实 Codex 已完成 ACP 握手，但隔离配置未登录，未建立 Session，未验证同一故障。未执行原生桌面界面的退出操作。

实际结果：OpenSpec 严格校验通过（本差量及三个相关 Current Spec）；三个 Proposed 测试均已发现并运行。Desktop Host 闲置回收组 15/15，连接关闭、应用退出、项目关闭、停机保存相邻组 47/47，真实 Cursor 1/1。仓库文件上限和 Host owner 边界检查仍在未改动的既有文件报错。

方案执行回归本轮结果：修复前，实际扫描以 90806 将活动方案执行 ID 报为缺失的聊天 Session。修复后，两次扫描未再报告该错误，回归用例已读到聊天断连及原 Provider 绑定，但随后与九项既有用例在共享 TCP 端口应不可连接的断言处失败（合计 16 通过、10 失败）。Provider 监听由多个 Session 路由共享，关闭其中一个路由后其监听仍可接受 TCP 连接。当前测试未运行到新增用例的原方案收尾断言。 独立执行的方案执行、项目停止和共享监听验证 11/11 通过。真实 Cursor ACP 空闲连接关闭 1/1 通过，未创建 Provider Session 或发送 Prompt；混合场景未在真实 Agent 或原生 App 验证。

删除两处共享 TCP 端口断开的断言后，串行复跑闲置回收、方案执行、项目停止和共享监听共 27 项，全部通过。混合回归确认活动及待收尾方案未进入聊天闲置扫描、到期聊天完成断连，以及原方案执行路径完成收尾。首次并行复跑 26/27，既有方案恢复用例在清理原资源时返回 `WouldBlock`（os error 35）。 对同一测试二进制再次按默认并发运行，27/27 通过。

退出路径审查：应用关闭准入后并发结算项目及应用级资源，项目只在停止结果确认后退役数据句柄；Preview 和原生资源由相应 owner 确认，最后由退出协调器决定是否退出。同项目 Session transport 循环遇到第一个错误后会结束，后续 Session 不在该次项目收尾中继续处理；应用级连接清理独立进行。目前无证据表明这是该事故或另一次退出错误的原因，未在本差量修改。
