# 设计

优先保留会话的模型配置项。缺少该项时，用会话原生 models 列表和当前模型处理选择。查列表不切换旧式模型。切换时通过原连接请求 session/set_model，只有对应会话的有效成功回复才能采用该选择。拒绝、无答或新的矛盾观察均阻止发送。恢复时清除先前观察。

共用 ACP 单层分组解析，按选项原值交付推理级别。自定义入口只使用明确的 thought_level 选择，不猜测布尔开关含义。没有要求覆盖时保留原生设置。模型变化后不能将旧模型的参数当成新声明。

复用 agent-transport 的请求关联、Host 的 AcpSessionConfigurations、目录和现有选项校验。Orca 的 acp-select-choices、acp-option-write-resolution 和 acp-session-option-write 展示了两种原生选择路径。保留 Sdable 的会话核实与原输入保护。无需额外 SDK、进程、持久化或前端分支。
