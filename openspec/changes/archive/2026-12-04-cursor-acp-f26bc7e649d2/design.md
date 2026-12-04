## Decisions

1. Cursor Provider 使用客户配置的 cursor-agent。目录发现和正式连接统一在 initialize 的 clientCapabilities._meta 中声明 parameterizedModelPicker 为 true，保留现有登录与连接流程。用实际响应判断能力。
2. 替换 Cursor 会话目录的 models 文本读取及解析入口。优先以已验证的 Cursor ACP 逐模型目录读取各模型的选项；仅有会话级目录时，按实际 configOptions 投影。预会话读取使用独立发现连接，沿用 30 秒总预算、进程内目录及关闭流程。发现期间不得改写用户的默认模型或正式会话。正式对话仍由首条消息创建。
3. 复用 AgentModelOption、Agent Input 和 Turn 快照。界面展示 name，携带原始 value；Host 依据实际 option.id、category、type 和候选值映射已支持的推理与速度，保留字符串和布尔值的类型。切换模型时更新所属参数菜单；编辑只改变下一次输入。已有路由中的 CLI 标识若失效，保留选择并提示重选。
4. 正式发送复用 ACP 会话配置状态和发送前校验。模型变化先设 model，再用响应中的完整 configOptions 解析并设置档位；后续 config_option_update 刷新当前会话的观察值。相同配置复用有效确认。部分成功或值不符沿用 agentSessionConfigFailed；明确重试时重新核对完整快照。
5. surface-agent-initialization、settle-agent-discovery-on-exit 与 freeze-agent-initialized-capabilities 分别涉及目录状态、发现资源回收和连接能力。沿用其对应边界，逐会话参数由 Cursor 响应确定。

依据：[Cursor 官方握手与确认示例](https://forum.cursor.com/t/cursor-cli-acp-reports-grok-4-6-fast-despite-explicitly-selecting-the-listed-non-fast-model/174835/5)；[ACP 会话配置](https://agentclientprotocol.com/protocol/v1/session-config-options)。