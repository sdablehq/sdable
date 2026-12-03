# Scenario coverage

| Requirement / Scenario | 执行入口和验证事实 |
| --- | --- |
| Proposed `application-lifecycle` / 正常退出收束 Definition 方案材料 | `definition-command-probe -- --plan-material-exit` 走 Host 正常退出流程，确认真实材料 generation 清理、原执行变为 `Stopped`，项目到达 `Inactive` 后才取得退出许可。 |
| Proposed `application-lifecycle` / 方案材料收束失败后重试原关闭 | `definition-command-probe -- --plan-material-exit-retry` 保留真实材料目录内无法安全删除的文件，核对首次退出失败及原项目激活、原 generation、新业务拒绝和持久的停止请求。移除阻碍后通过 `resolve_app_exit` 重试同一请求，校验材料和执行结算及退出许可。 |
| Current `application-lifecycle` / 工作停止后仍有必要结果待保存、部分关闭失败后明确重试 | 上述探针，及 `startup_preparation::project_closing::tests`、`control_plane::project_handle::tests` 的阶段、权限和重试覆盖。 |
| Current `application-exit` / 父流程等待项目完整关闭 | 上述两个探针和 `commands::app_exit::shutdown::tests`。 |

探针使用隔离的真实 Host、SQLite、Git 和材料工作树。真实窗口退出手势和在线 Provider 未纳入这两个探针。

执行结果：OpenSpec strict 校验通过（本差量、`application-lifecycle` 与 `application-exit`），Current Scenario 覆盖检查退出码 0。最终 Host 定向测试 32/32，两个退出探针各退出 0，均观察到项目 `Inactive`、原执行 `Stopped` 和材料移除。关闭后通过独立只读 SQLite 连接检查已提交的结果。源码行数检查和 `git diff --check` 通过。

初次探针分别发现 Git 进程清理准入和 Session 卸载仍使用普通入口，随后在同一关闭链内修复。相邻的项目编排暂停写入仍使用普通入口，其失败由既有代码单独记录，不阻止本次验证的退出结果。
