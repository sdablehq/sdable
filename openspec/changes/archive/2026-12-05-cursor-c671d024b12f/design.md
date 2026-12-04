## Decisions

- Cursor Provider 使用配置的 Cursor CLI 的 models 命令按需列模型，保留上游标识。选定模型后在 ACP 初始化声明 parameterizedModelPicker，通过 session/new 和该会话的 configOptions 读取档位。切换模型使用 session/set_config_option 返回的配置更新菜单；发送前核对原生 currentValue。模型与档位使用 Provider 返回值映射。[Cursor CLI](https://forum.cursor.com/t/cursor-cli-jan-8-2026-new-commands-and-performance-improvement/148372) · [Cursor ACP 档位选择](https://forum.cursor.com/t/cursor-cli-acp-reports-grok-4-6-fast-despite-explicitly-selecting-the-listed-non-fast-model/174835/5)
- Composer 由 Host 按草稿归属准备原生会话；收起菜单保留选择，首发接纳时将该连接交给正式对话。Settings 只借用会话读取档位，结束后立即归还，保存偏好使用已返回的值。
- 复用现有发现、任务和 ACP 进程 owner，从启动进程起跟踪。读取取消或归属结束时，按协商能力关闭原生会话并回收连接进程；退出以进程及其受管资源实际结清为准。
- 复用现有草稿首发入队、配置确认与应用退出契约。与 settle-agent-discovery-on-exit、surface-agent-initialization 中涉及 Cursor 的启动触发及收尾约定同步，以 Current 与本次 delta 为实施依据。