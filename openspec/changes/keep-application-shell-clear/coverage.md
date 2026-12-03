| Scenario | 验证入口 |
| --- | --- |
| 后台状态和结果不改变主界面布局 | App 浏览器回归、session-feedback 的所属会话审批和共享回读控件测试。Preview 设置的装配边界另做源码核对。 |
| 更新收束与失败沿同一进度界面呈现 | App 浏览器回归的更新关闭、重建、失败及返回。 |
| Preview 服务集成在所属设置中核对结果 | ActionExecutionDialog 浏览器用例覆盖无 Change 原请求读回；PreviewRuntimePanel 装配经类型检查和审查。 |
| 在 Projects 和会话中找到待审批 | session-feedback 浏览器用例和原生权限验证入口。 |
| An error occurs inside a constrained panel or dialog | global-error-notifications 浏览器用例覆盖顶部位置、页面布局和弹窗交互。 |
| Warning and Error share the notification queue | application-error-boundaries 浏览器用例验证两种级别同在顶部容器，关闭 Warning 后独立的 Error 仍可见。 |

初次清理应用外壳时，定向 Vitest 共 61 项通过，Playwright 审批和底部通知共 4 项通过。首次并行 Vitest 有两项超时，串行复跑均通过。TypeScript 验证覆盖 12 个项目。Current Scenario coverage 可生成，拟议场景映射见上表。原生权限验证入口已改为 Projects 行与父会话行；本次未运行需要隔离 Connector、凭据及 Host CUA 的原生真实 Agent 验证。

2026-11-14 恢复顶部位置。Playwright 定向 4/4 通过，涵盖 390px 明暗主题、HTML 原生模态框开关前后的顶部定位和交互，以及 Warning 与 Error 共用顶部容器。两个 Change 的 OpenSpec strict 校验和 Current Scenario coverage 生成通过。扩展两套 Playwright 用例共 21/23 通过。以 HEAD 的样式和测试断言复跑，Preview 在途列表补读次数和计划提交行内错误两项均仍在同一断言失败。本轮未运行已安装桌面应用。
