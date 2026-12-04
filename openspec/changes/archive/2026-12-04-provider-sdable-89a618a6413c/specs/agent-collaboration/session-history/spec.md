## MODIFIED Requirements

### Requirement: Agent-owned input replay is bound to accepted Core facts
Host SHALL 展示原 Provider 返回的内容，凭确切的原生提交关联恢复 Core 来源和类型。普通历史仅作展示投影，读取不触发派发或治理状态变更。

#### Scenario: Framed input survives restart and chunked replay
- **WHEN** Host 重启，Provider 将历史用户内容拆分或合并
- **THEN** Host SHALL 按原生边界显示返回内容；新输入的 Sdable 补充不进入用户气泡。

#### Scenario: User text contains transport-looking content
- **WHEN** 用户输入 JSON、Unicode、首尾空白或形似帧头的文字
- **THEN** Host SHALL 原样发送并展示 Provider 返回的用户文字。

#### Scenario: Multiple Sessions or consecutive inputs are replayed
- **WHEN** 不同 Session 或同一 Session 的同文提交被读取
- **THEN** Host SHALL 只将确切原生提交关联到对应 Core 锚点；无关联时按普通消息读，真实身份冲突沿既有诊断处理。

#### Scenario: Old and framed inputs are adjacent without an assistant reply
- **WHEN** 相邻的旧记录和新消息之间没有助手回复
- **THEN** Host SHALL 按实际协议边界归组并展示两者的返回内容。

#### Scenario: A predefined or image-only input is replayed
- **WHEN** 已关联输入具有预设标题或只有图片
- **THEN** Host SHALL 保留已核对的来源、预设标题及同次实际返回的图片。

#### Scenario: 格式与隐藏上下文变化不阻断阅读
- **WHEN** 显示历史时当前语言、上下文或旧文本序列化形式不同
- **THEN** Host SHALL 展示实际返回内容，既有 Core 提交指纹保持有效。

#### Scenario: 回放 Cursor 附加块与用户同名标签
- **WHEN** Cursor 返回拆块或合并的用户消息，用户正文也可含 `<sdable>` 字样
- **THEN** Cursor Provider SHALL 根据对应提交及正文边界，仅移除 Sdable 自己发送的附加块和块间分隔，保留用户原文、换行和附件。界面只消费还原后的可见消息。